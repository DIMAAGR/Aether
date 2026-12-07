#include <binder/Binder.h>
#include <binder/Parcel.h>
#include <binder/RpcServer.h>
#include <binder/RpcSession.h>
#include <condition_variable>
#include <memory>
#include <mutex>
#include <cstdio>
#include <cstdlib>
#include <cstring>

namespace {
constexpr uint32_t kDouble = android::IBinder::FIRST_CALL_TRANSACTION;
constexpr uint32_t kFinish = kDouble + 1;
constexpr uint32_t kCallback = kDouble + 2;

android::status_t doubleValue(const android::sp<android::IBinder>& binder, int32_t value,
                              int32_t* doubled) {
    android::Parcel data, reply;
    data.markForBinder(binder);
    auto status = data.writeInt32(value);
    if (status != android::OK) return status;
    status = binder->transact(kDouble, data, &reply);
    return status == android::OK ? reply.readInt32(doubled) : status;
}

class Callback final : public android::BBinder {
 public:
    explicit Callback(android::sp<android::IBinder> service) : service_(std::move(service)) {}

    android::status_t onTransact(uint32_t code, const android::Parcel& data,
                                 android::Parcel* reply, uint32_t flags) override {
        if (code != kDouble) return BBinder::onTransact(code, data, reply, flags);
        int32_t value;
        auto status = data.readInt32(&value);
        if (status != android::OK) return status;
        int32_t doubled;
        status = doubleValue(service_, value, &doubled);
        return status == android::OK ? reply->writeInt32(doubled + 1) : status;
    }

 private:
    android::sp<android::IBinder> service_;
};
class DeathListener final : public android::IBinder::DeathRecipient {
 public:
    void binderDied(const android::wp<android::IBinder>&) override {
        std::lock_guard lock(mutex_);
        dead_ = true;
        notified_.notify_one();
    }

    void wait() {
        std::unique_lock lock(mutex_);
        notified_.wait(lock, [this] { return dead_; });
    }

 private:
    std::mutex mutex_;
    std::condition_variable notified_;
    bool dead_ = false;
};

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
        if (code == kCallback) {
            android::sp<android::IBinder> callback;
            if (data.readStrongBinder(&callback) != android::OK || !callback) return android::BAD_VALUE;
            int32_t result;
            auto status = doubleValue(callback, 21, &result);
            return status == android::OK ? reply->writeInt32(result) : status;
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
android::sp<android::RpcSession> connect(const char* target, bool connected,
                                        const char* incoming) {
    auto rpc = android::RpcSession::make();
    rpc->setMaxOutgoingConnections(1);
    rpc->setMaxIncomingThreads(incoming != nullptr ? 1 : 0);
    auto callbackFd = std::make_shared<android::binder::unique_fd>(
        connected && incoming != nullptr ? atoi(incoming) : -1);
    auto status = connected
        ? rpc->setupPreconnectedClient(android::binder::unique_fd(atoi(target)),
                                       [callbackFd] { return std::move(*callbackFd); })
        : rpc->setupInetClient("127.0.0.1", atoi(target));
    if (status != android::OK) {
        fprintf(stderr, "client setup=%d\n", status);
        return nullptr;
    }
    return rpc;
}

int client(const char* target, const char* alternate, const char* incoming, bool connected) {
    auto rpc = connect(target, connected, incoming);
    if (!rpc) return 3;
    auto root = rpc->getRootObject();
    if (!root || root->pingBinder() != android::OK) return 4;
    int32_t doubled;
    if (doubleValue(root, 21, &doubled) != android::OK || doubled != 42) return 6;
    {
        android::Parcel data, reply;
        data.markForBinder(root);
        if (data.writeStrongBinder(android::sp<Callback>::make(root)) != android::OK) return 9;
        if (root->transact(kCallback, data, &reply) != android::OK || reply.readInt32() != 43) return 10;
    }
    auto other = connect(alternate, connected, nullptr);
    if (!other) return 11;
    {
        auto otherRoot = other->getRootObject();
        if (!otherRoot || otherRoot->pingBinder() != android::OK) return 12;
        android::Parcel unrelated;
        unrelated.markForBinder(otherRoot);
        if (unrelated.writeStrongBinder(root) != android::INVALID_OPERATION) return 13;
    }
    if (!other->shutdownAndWait(true)) return 14;
    auto death = android::sp<DeathListener>::make();
    if (root->linkToDeath(death) != android::OK) return 15;
    android::Parcel finish;
    finish.markForBinder(root);
    if (root->transact(kFinish, finish, nullptr, android::IBinder::FLAG_ONEWAY) != android::OK) return 7;
    death->wait();
    if (root->pingBinder() != android::DEAD_OBJECT) return 16;
    if (!rpc->shutdownAndWait(true)) return 8;
    puts("binder-rpc: root=found ping=ok result=42 callback=43 cross-session=rejected death=notified shutdown=ok");
    return 0;
}
}
int main(int argc, char** argv) {
    if (argc == 3 && strcmp(argv[1], "server") == 0) return server(argv[2], false);
    if (argc == 3 && strcmp(argv[1], "listener") == 0) return server(argv[2], true);
    if (argc == 3 && strcmp(argv[1], "client") == 0) return client(argv[2], argv[2], argv[2], false);
    if (argc == 5 && strcmp(argv[1], "connected") == 0) return client(argv[2], argv[3], argv[4], true);
    return 1;
}
