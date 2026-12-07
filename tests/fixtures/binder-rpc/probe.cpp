#include <binder/Binder.h>
#include <binder/Parcel.h>
#include <binder/RpcServer.h>
#include <binder/RpcSession.h>
#include <condition_variable>
#include <mutex>
#include <cstdio>
#include <cstdlib>
#include <cstring>

namespace {
constexpr uint32_t kDouble = android::IBinder::FIRST_CALL_TRANSACTION;
constexpr uint32_t kFinish = kDouble + 1;
class Arithmetic final : public android::BBinder {
 public:
    void waitForFinish() {
        std::unique_lock lock(mutex_);
        finished_.wait(lock, [this] { return done_; });
    }

    android::status_t onTransact(uint32_t code, const android::Parcel& data,
                                 android::Parcel* reply, uint32_t flags) override {
        if (code == kFinish && (flags & android::IBinder::FLAG_ONEWAY) != 0) {
            std::lock_guard lock(mutex_);
            done_ = true;
            finished_.notify_one();
            return android::OK;
        }
        if (code != kDouble) return BBinder::onTransact(code, data, reply, flags);
        int32_t value = 0;
        if (data.readInt32(&value) != android::OK || value > 10000 || value < -10000) {
            return android::BAD_VALUE;
        }
        return reply->writeInt32(value * 2);
    }

 private:
    std::mutex mutex_;
    std::condition_variable finished_;
    bool done_ = false;
};
int server(const char* target, bool inherited) {
    auto rpc = android::RpcServer::make();
    auto service = android::sp<Arithmetic>::make();
    rpc->setRootObject(service);
    unsigned int port = 0;
    const auto status = inherited
        ? rpc->setupExternalServer(android::binder::unique_fd(atoi(target)))
        : rpc->setupInetServer("127.0.0.1", atoi(target), &port);
    if (status != android::OK) { fprintf(stderr, "server setup=%d\n", status); return 2; }
    printf("binder-rpc: server ready %u\n", port);
    fflush(stdout);
    rpc->start();
    service->waitForFinish();
    if (!rpc->shutdown()) return 8;
    puts("binder-rpc: server stopped");
    return 0;
}
int client(const char* target, bool connected) {
    auto rpc = android::RpcSession::make();
    rpc->setMaxOutgoingConnections(1);
    android::status_t status;
    if (connected) {
        status = rpc->setupPreconnectedClient(android::binder::unique_fd(atoi(target)),
                                               [] { return android::binder::unique_fd(); });
    } else {
        status = rpc->setupInetClient("127.0.0.1", atoi(target));
    }
    if (status != android::OK) { fprintf(stderr, "client setup=%d\n", status); return 3; }
    auto root = rpc->getRootObject();
    if (!root || root->pingBinder() != android::OK) return 4;
    android::Parcel data, reply;
    data.markForBinder(root);
    if (data.writeInt32(21) != android::OK) return 5;
    status = root->transact(kDouble, data, &reply);
    if (status != android::OK || reply.readInt32() != 42) return 6;
    android::Parcel finish;
    finish.markForBinder(root);
    if (root->transact(kFinish, finish, nullptr, android::IBinder::FLAG_ONEWAY) != android::OK) return 7;
    if (!rpc->shutdownAndWait(true)) return 8;
    puts("binder-rpc: root=found ping=ok result=42 shutdown=ok");
    return 0;
}
}
int main(int argc, char** argv) {
    if (argc != 3) return 1;
    if (strcmp(argv[1], "server") == 0) return server(argv[2], false);
    if (strcmp(argv[1], "listener") == 0) return server(argv[2], true);
    return client(argv[2], strcmp(argv[1], "connected") == 0);
}
