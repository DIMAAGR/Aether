// Display hotplug input for the session's LocalDisplayAdapter. Darwin closes
// the only write end when the compositor revokes the grant or its owner dies.
#include "android_os_MessageQueue.h"
#include <android-base/unique_fd.h>
#include <android/log.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <sys/prctl.h>
#include <time.h>

namespace {
using android::Looper;
using android::MessageQueue;
using android::sp;
using android::base::unique_fd;

JavaVM* vm;
jmethodID dispatchHotplug;

// One unstable Android port is scoped to this session. DisplayManager assigns
// the logical ID. Port 0 belongs to the sole built-in device in this namespace.
constexpr jlong sessionPort = 0;

class Receiver final : public android::LooperCallback {
public:
    Receiver(sp<MessageQueue> queue, unique_fd input, jweak peer)
          : queue_(std::move(queue)), input_(std::move(input)), peer_(peer) {}

    ~Receiver() override {
        JNIEnv* env = nullptr;
        if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) == JNI_OK)
            env->DeleteWeakGlobalRef(peer_);
    }

    bool start() {
        return queue_->getLooper()->addFd(input_.get(), 0, Looper::EVENT_INPUT,
                                          sp<android::LooperCallback>::fromExisting(this), nullptr) == 1;
    }

    void dispose() { queue_->getLooper()->removeFd(input_.get()); }

    int handleEvent(int, int events, void*) override {
        if (!(events & (Looper::EVENT_HANGUP | Looper::EVENT_ERROR))) return 1;
        JNIEnv* env = nullptr;
        if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return 0;
        jobject peer = env->NewLocalRef(peer_);
        if (peer) {
            timespec now;
            if (clock_gettime(CLOCK_MONOTONIC, &now) == 0) {
                env->CallVoidMethod(peer, dispatchHotplug, jlong(now.tv_sec) * 1000000000 + now.tv_nsec,
                                    sessionPort, JNI_FALSE);
            } else {
                jniThrowRuntimeException(env, "display disconnect clock unavailable");
            }
            env->DeleteLocalRef(peer);
        }
        queue_->raiseAndClearException(env, "private display disconnect");
        return 0;
    }
private:
    const sp<MessageQueue> queue_;
    const unique_fd input_;
    const jweak peer_;
};

jlong init(JNIEnv* env, jclass, jobject weak, jobject, jobject queueObject, jint source,
           jint registrations, jlong layer) {
    if (!weak || !queueObject || source != 0 || (registrations & ~3) != 0 || layer != 0) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "unsupported display event source");
        return 0;
    }
    auto queue = android::android_os_MessageQueue_getMessageQueue(env, queueObject);
    if (!queue) {
        jniThrowRuntimeException(env, "uninitialized MessageQueue");
        return 0;
    }
    unique_fd input(prctl(0x41454457, 0UL, 0UL, 0UL, 0UL));
    if (input.get() < 0) {
        jniThrowException(env, errno == EACCES ? "java/lang/SecurityException" : "java/lang/IllegalStateException",
                          "private display subscription refused");
        return 0;
    }
    jclass type = env->GetObjectClass(weak);
    jmethodID get = type ? env->GetMethodID(type, "get", "()Ljava/lang/Object;") : nullptr;
    jobject peer = get ? env->CallObjectMethod(weak, get) : nullptr;
    if (env->ExceptionCheck()) return 0;
    jweak reference = peer ? env->NewWeakGlobalRef(peer) : nullptr;
    if (!reference) {
        if (!env->ExceptionCheck()) jniThrowRuntimeException(env, "display receiver unavailable");
        return 0;
    }
    auto receiver = sp<Receiver>::make(queue, std::move(input), reference);
    if (!receiver->start()) {
        jniThrowRuntimeException(env, "could not watch display lifetime on the Looper");
        return 0;
    }
    receiver->incStrong(reinterpret_cast<void*>(init));
    __android_log_write(ANDROID_LOG_INFO, "AetherDisplay", "private display disconnect registered on MessageQueue");
    return reinterpret_cast<jlong>(receiver.get());
}

void release(Receiver* receiver) {
    receiver->dispose();
    receiver->decStrong(reinterpret_cast<void*>(init));
}

jlong finalizer(JNIEnv*, jclass) { return reinterpret_cast<jlong>(&release); }

void schedule(JNIEnv* env, jclass, jlong) {
    jniThrowRuntimeException(env, "private display has no presentation clock");
}

jobject latest(JNIEnv*, jclass, jlong) { return nullptr; }
}

bool register_display_events(JNIEnv* env) {
    if (env->GetJavaVM(&vm) != JNI_OK) return false;
    const char* name = "android/view/DisplayEventReceiver";
    const JNINativeMethod methods[] = {
        {"nativeInit", "(Ljava/lang/ref/WeakReference;Ljava/lang/ref/WeakReference;Landroid/os/MessageQueue;IIJ)J",
         reinterpret_cast<void*>(init)},
        {"nativeGetDisplayEventReceiverFinalizer", "()J", reinterpret_cast<void*>(finalizer)},
        {"nativeScheduleVsync", "(J)V", reinterpret_cast<void*>(schedule)},
        {"nativeGetLatestVsyncEventData", "(J)Landroid/view/DisplayEventReceiver$VsyncEventData;",
         reinterpret_cast<void*>(latest)},
    };
    if (jniRegisterNativeMethods(env, name, methods, sizeof(methods) / sizeof(methods[0])) != 0) return false;
    jclass type = env->FindClass(name);
    dispatchHotplug = type ? env->GetMethodID(type, "dispatchHotplug", "(JJZ)V") : nullptr;
    return dispatchHotplug && !env->ExceptionCheck();
}
