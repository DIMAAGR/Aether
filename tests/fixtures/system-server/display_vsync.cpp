// Deliver timing pulses and removal from the session-owned logical display.
#include "android_os_MessageQueue.h"
#include <android-base/unique_fd.h>
#include <android/log.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <atomic>
#include <cerrno>
#include <cstdint>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <time.h>

namespace {
using android::Looper;
using android::MessageQueue;
using android::sp;
using android::base::unique_fd;

JavaVM* vm;
jmethodID dispatchHotplug, dispatchVsync, eventDataInit;
jfieldID frameInterval, timelines, timelineLength, timelineId, presentationTime, deadline;

constexpr int kConnectVsync = 0x41454456;
constexpr int kRefreshHz = 0x41454452;
constexpr uint64_t kSecondNs = 1000000000;
constexpr uint8_t kRequestNext = 1;

struct Pulse {
    uint64_t timestamp, index, next;
};
static_assert(sizeof(Pulse) == 24);

jlong monotonic() {
    timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) return -1;
    return jlong(now.tv_sec) * kSecondNs + now.tv_nsec;
}

void updateTimeline(JNIEnv* env, jobject data, const Pulse& pulse) {
    jobjectArray entries = static_cast<jobjectArray>(env->GetObjectField(data, timelines));
    if (!entries) return;
    jobject timeline = env->GetObjectArrayElement(entries, 0);
    if (timeline) {
        const jlong interval = pulse.next - pulse.timestamp;
        env->SetLongField(data, frameInterval, interval);
        env->SetIntField(data, timelineLength, 1);
        env->SetLongField(timeline, timelineId, pulse.index);
        env->SetLongField(timeline, deadline, pulse.next);
        // This is a scheduling prediction. No frame is submitted or presented.
        env->SetLongField(timeline, presentationTime, pulse.next + interval);
        env->DeleteLocalRef(timeline);
    }
    env->DeleteLocalRef(entries);
}

// One unstable Android port is scoped to this session. DisplayManager assigns
// the logical ID. Port 0 belongs to the sole built-in device in this namespace.
constexpr jlong sessionPort = 0;

class Receiver final : public android::LooperCallback {
public:
    Receiver(sp<MessageQueue> queue, unique_fd input, jweak peer, jweak data, uint32_t hz)
          : queue_(std::move(queue)), input_(std::move(input)), peer_(peer), data_(data), hz_(hz) {}

    ~Receiver() override {
        JNIEnv* env = nullptr;
        if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) == JNI_OK) {
            env->DeleteWeakGlobalRef(peer_);
            env->DeleteWeakGlobalRef(data_);
        }
    }

    bool start() {
        return queue_->getLooper()->addFd(input_.get(), 0, Looper::EVENT_INPUT,
                                          sp<android::LooperCallback>::fromExisting(this), nullptr) == 1;
    }

    void dispose() {
        queue_->getLooper()->removeFd(input_.get());
        shutdown(input_.get(), SHUT_RDWR);
    }

    void schedule(JNIEnv* env) {
        if (pending_.exchange(true)) return;
        uint8_t request = kRequestNext;
        iovec bytes{&request, 1};
        msghdr message{};
        message.msg_iov = &bytes;
        message.msg_iovlen = 1;
        ssize_t count;
        do {
            count = sendmsg(input_.get(), &message, MSG_DONTWAIT | MSG_NOSIGNAL);
        } while (count < 0 && errno == EINTR);
        if (count == 1) return;
        pending_ = false;
        jniThrowException(env, "java/lang/IllegalStateException", "VSync subscription unavailable");
    }

    jobject latest(JNIEnv* env, jclass dataType) const {
        if (prctl(kRefreshHz, 0UL, 0UL, 0UL, 0UL) != static_cast<int>(hz_)) {
            jniThrowException(env, "java/lang/IllegalStateException", "VSync subscription unavailable");
            return nullptr;
        }
        jlong now = monotonic();
        if (now < 0) {
            jniThrowRuntimeException(env, "monotonic display clock unavailable");
            return nullptr;
        }
        const uint64_t index = (now / kSecondNs) * hz_ + (now % kSecondNs) * hz_ / kSecondNs;
        const auto timestamp = [this](uint64_t i) {
            return (i / hz_) * kSecondNs + ((i % hz_) * kSecondNs + hz_ - 1) / hz_;
        };
        jobject data = env->NewObject(dataType, eventDataInit);
        if (data) updateTimeline(env, data, Pulse{timestamp(index), index, timestamp(index + 1)});
        return data;
    }

    int handleEvent(int, int events, void*) override {
        JNIEnv* env = nullptr;
        if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return 0;
        jobject peer = env->NewLocalRef(peer_);
        if (!peer) return 0;
        int keep = 0;
        if (!(events & (Looper::EVENT_HANGUP | Looper::EVENT_ERROR))) {
            keep = receive(env, peer) ? 1 : 0;
        }
        if (!keep) {
            const jlong now = monotonic();
            if (now >= 0) env->CallVoidMethod(peer, dispatchHotplug, now, sessionPort, JNI_FALSE);
        }
        env->DeleteLocalRef(peer);
        queue_->raiseAndClearException(env, "private display event");
        return keep;
    }

private:
    bool receive(JNIEnv* env, jobject peer) {
        auto bytes = reinterpret_cast<uint8_t*>(&pulse_);
        while (read_ < sizeof(pulse_)) {
            ssize_t count = recv(input_.get(), bytes + read_, sizeof(pulse_) - read_, MSG_DONTWAIT);
            if (count < 0 && errno == EINTR) continue;
            if (count < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) return true;
            if (count <= 0) return false;
            read_ += count;
        }
        read_ = 0;
        pending_ = false;
        jobject data = env->NewLocalRef(data_);
        if (!data) return false;
        updateTimeline(env, data, pulse_);
        env->DeleteLocalRef(data);
        if (!env->ExceptionCheck()) {
            env->CallVoidMethod(peer, dispatchVsync, jlong(pulse_.timestamp),
                                sessionPort, jint(pulse_.index));
        }
        return true;
    }

    const sp<MessageQueue> queue_;
    const unique_fd input_;
    const jweak peer_, data_;
    const uint32_t hz_;
    std::atomic<bool> pending_{false};
    Pulse pulse_{};
    size_t read_ = 0;
};

jclass eventDataClass;

jlong init(JNIEnv* env, jclass, jobject weak, jobject weakData, jobject queueObject, jint source,
           jint registrations, jlong layer) {
    if (!weak || !weakData || !queueObject || (source != 0 && source != 1) ||
        (registrations & ~3) != 0 || layer != 0) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "unsupported display event source");
        return 0;
    }
    auto queue = android::android_os_MessageQueue_getMessageQueue(env, queueObject);
    if (!queue) {
        jniThrowRuntimeException(env, "uninitialized MessageQueue");
        return 0;
    }
    unique_fd input(prctl(kConnectVsync, 0UL, 0UL, 0UL, 0UL));
    if (input.get() < 0) {
        jniThrowException(env, errno == EACCES ? "java/lang/SecurityException" : "java/lang/IllegalStateException",
                          "private display subscription refused");
        return 0;
    }
    const int hz = prctl(kRefreshHz, 0UL, 0UL, 0UL, 0UL);
    if (hz <= 0) {
        jniThrowRuntimeException(env, "private display refresh rate unavailable");
        return 0;
    }
    jclass type = env->GetObjectClass(weak);
    jmethodID get = type ? env->GetMethodID(type, "get", "()Ljava/lang/Object;") : nullptr;
    jobject peer = get ? env->CallObjectMethod(weak, get) : nullptr;
    if (env->ExceptionCheck()) return 0;
    jobject data = get ? env->CallObjectMethod(weakData, get) : nullptr;
    if (env->ExceptionCheck()) return 0;
    jweak reference = peer ? env->NewWeakGlobalRef(peer) : nullptr;
    jweak dataReference = reference && data ? env->NewWeakGlobalRef(data) : nullptr;
    if (!dataReference) {
        if (reference) env->DeleteWeakGlobalRef(reference);
        if (!env->ExceptionCheck()) jniThrowRuntimeException(env, "display receiver unavailable");
        return 0;
    }
    auto receiver = sp<Receiver>::make(queue, std::move(input), reference, dataReference, hz);
    if (!receiver->start()) {
        jniThrowRuntimeException(env, "could not watch display lifetime on the Looper");
        return 0;
    }
    receiver->incStrong(reinterpret_cast<void*>(init));
    __android_log_print(ANDROID_LOG_INFO, "AetherDisplay", "private display event receiver source %d", source);
    return reinterpret_cast<jlong>(receiver.get());
}

void release(Receiver* receiver) {
    receiver->dispose();
    receiver->decStrong(reinterpret_cast<void*>(init));
}

jlong finalizer(JNIEnv*, jclass) { return reinterpret_cast<jlong>(&release); }

void schedule(JNIEnv* env, jclass, jlong receiver) {
    reinterpret_cast<Receiver*>(receiver)->schedule(env);
}

jobject latest(JNIEnv* env, jclass, jlong receiver) {
    return reinterpret_cast<Receiver*>(receiver)->latest(env, eventDataClass);
}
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
    dispatchVsync = dispatchHotplug ? env->GetMethodID(type, "dispatchVsync", "(JJI)V") : nullptr;
    jclass data = dispatchVsync ?
            env->FindClass("android/view/DisplayEventReceiver$VsyncEventData") : nullptr;
    if (!data) return false;
    eventDataClass = reinterpret_cast<jclass>(env->NewGlobalRef(data));
    if (!eventDataClass) return false;
    eventDataInit = env->GetMethodID(data, "<init>", "()V");
    frameInterval = eventDataInit ? env->GetFieldID(data, "frameInterval", "J") : nullptr;
    timelineLength = frameInterval ? env->GetFieldID(data, "frameTimelinesLength", "I") : nullptr;
    timelines = timelineLength ? env->GetFieldID(data, "frameTimelines",
            "[Landroid/view/DisplayEventReceiver$VsyncEventData$FrameTimeline;") : nullptr;
    jclass timeline = timelines ?
            env->FindClass("android/view/DisplayEventReceiver$VsyncEventData$FrameTimeline") : nullptr;
    timelineId = timeline ? env->GetFieldID(timeline, "vsyncId", "J") : nullptr;
    presentationTime = timelineId ? env->GetFieldID(timeline, "expectedPresentationTime", "J") : nullptr;
    deadline = presentationTime ? env->GetFieldID(timeline, "deadline", "J") : nullptr;
    if (deadline && !env->ExceptionCheck()) return true;
    env->DeleteGlobalRef(eventDataClass);
    eventDataClass = nullptr;
    return false;
}
