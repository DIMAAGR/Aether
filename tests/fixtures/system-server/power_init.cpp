// Headless PowerManager profile. Query the admitted service managers before
// entering the no-controller branch of the Android 15 bootstrap.
extern "C" bool AServiceManager_isDeclared(const char*);
#include <android/hardware/power/1.0/IPower.h>
#include <android/log.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <mutex>
#ifdef AETHER_POWER_BOOTSTRAP
#include <errno.h>
#include <sys/prctl.h>
#endif

namespace {
std::mutex manager_mutex;
jobject manager;

void nativeInit(JNIEnv* env, jobject service) {
    std::lock_guard<std::mutex> guard(manager_mutex);
    if (manager != nullptr) {
        jniThrowException(env, "java/lang/IllegalStateException", "PowerManager already initialized");
        return;
    }
    // PowerHalLoader tests the AIDL declaration before falling back to HIDL 1.0.
    if (AServiceManager_isDeclared("android.hardware.power.IPower/default") ||
        android::hardware::power::V1_0::IPower::getService() != nullptr) {
        jniThrowException(env, "java/lang/UnsupportedOperationException",
                          "hardware power controller outside the headless profile");
        return;
    }
    manager = env->NewGlobalRef(service);
    if (manager) {
        __android_log_print(ANDROID_LOG_INFO, "AetherPower", "Power HAL absent in session");
    }
}
#ifdef AETHER_POWER_BOOTSTRAP
void nativeSetAutoSuspend(JNIEnv* env, jclass, jboolean enable) {
    // disableAutoSuspend holds a separate PARTIAL PowerManager.SuspendLockout.
    // Clearing it restores the host's existing idle policy.
    if (prctl(0x41455457, enable ? 2UL : 3UL, 0UL, 0UL, 0UL) != 0) {
        jniThrowException(env, errno == EACCES ? "java/lang/SecurityException"
                                              : "java/lang/IllegalStateException",
                          "failed to change session autosuspend lockout");
    }
}

jboolean nativeSetPowerMode(JNIEnv* env, jclass, jint, jboolean) {
    std::lock_guard<std::mutex> guard(manager_mutex);
    if (!manager) {
        jniThrowException(env, "java/lang/IllegalStateException", "PowerManager not initialized");
    }
    // The admitted profile only initializes when both HAL lookups are negative.
    // EmptyHalWrapper::setMode returns unsupported and JNI forwards isOk().
    return JNI_FALSE;
}
#endif
}

bool register_power_init(JNIEnv* env) {
    const JNINativeMethod methods[] = {
#ifdef AETHER_POWER_BOOTSTRAP
        {"nativeSetAutoSuspend", "(Z)V", reinterpret_cast<void*>(nativeSetAutoSuspend)},
        {"nativeSetPowerMode", "(IZ)Z", reinterpret_cast<void*>(nativeSetPowerMode)},
#endif
        {"nativeInit", "()V", reinterpret_cast<void*>(nativeInit)},
    };
    return jniRegisterNativeMethods(env, "com/android/server/power/PowerManagerService",
                                    methods, sizeof(methods) / sizeof(methods[0])) == 0 &&
           !env->ExceptionCheck();
}
