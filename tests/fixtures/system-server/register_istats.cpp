// Selectively register the upstream SystemServer IStats entry.
#include <android/binder_ibinder.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <utils/Log.h>

#include "include/stats/StatsAidl.h"
#include "include/stats/StatsHal.h"

extern "C" binder_exception_t AServiceManager_addService(AIBinder*, const char*);

#include "istats.inc"

bool register_istats(JNIEnv* env) {
    const JNINativeMethod method = {
        "startIStatsService", "()V",
        reinterpret_cast<void*>(android_server_SystemServer_startIStatsService),
    };
    return jniRegisterNativeMethods(env, "com/android/server/SystemServer", &method, 1) == 0 &&
           !env->ExceptionCheck();
}
