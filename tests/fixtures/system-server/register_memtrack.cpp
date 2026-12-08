// Selectively register the upstream SystemServer Memtrack entry.
#include <android/binder_stability.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <utils/Log.h>

#include "include/memtrackproxy/MemtrackProxy.h"

extern "C" binder_exception_t AServiceManager_addService(AIBinder*, const char*);

#include "memtrack.inc"

bool register_memtrack(JNIEnv* env) {
    const JNINativeMethod method = {
        "startMemtrackProxyService", "()V",
        reinterpret_cast<void*>(android_server_SystemServer_startMemtrackProxyService),
    };
    return jniRegisterNativeMethods(env, "com/android/server/SystemServer", &method, 1) == 0 &&
           !env->ExceptionCheck();
}
