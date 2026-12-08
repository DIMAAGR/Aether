#include <jni.h>
#include <bionic/malloc.h>
#include <nativehelper/JNIHelp.h>

#include "heap-init.inc"

#ifdef AETHER_HWUI_POLICY
bool register_hwui_policy(JNIEnv* env);
#endif
#ifdef AETHER_POWER_STATS
namespace android {
int register_android_server_PowerStatsService(JNIEnv* env);
}
#endif
#ifdef AETHER_ISTATS
bool register_istats(JNIEnv* env);
#endif
#ifdef AETHER_MEMTRACK
bool register_memtrack(JNIEnv* env);
#endif

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_4) != JNI_OK || env == nullptr) {
        return JNI_ERR;
    }
    const JNINativeMethod methods[] = {
        {"initZygoteChildHeapProfiling", "()V", reinterpret_cast<void*>(
                android_server_SystemServer_initZygoteChildHeapProfiling)},
    };
    if (jniRegisterNativeMethods(env, "com/android/server/SystemServer", methods, 1) != 0 ||
            env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_HWUI_POLICY
    if (!register_hwui_policy(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_POWER_STATS
    if (android::register_android_server_PowerStatsService(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_ISTATS
    if (!register_istats(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_MEMTRACK
    if (!register_memtrack(env)) {
        return JNI_ERR;
    }
#endif
    return JNI_VERSION_1_4;
}
