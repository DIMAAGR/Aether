#include <jni.h>

#include <cassert>

int register_android_os_Binder(JNIEnv* env);

namespace android {
int register_android_os_Parcel(JNIEnv* env);
int register_android_os_SystemClock(JNIEnv* env);
int register_android_os_SystemProperties(JNIEnv* env);
int register_android_util_EventLog(JNIEnv* env);
int register_android_util_Log(JNIEnv* env);
#ifdef AETHER_SYSTEM_SERVER_SERVICE_MANAGER
int register_android_os_ServiceManager(JNIEnv* env);
#endif

static JavaVM* binderVm = nullptr;

JNIEnv* binderFrameworkEnv() {
    assert(binderVm != nullptr);
    JNIEnv* env = nullptr;
    return binderVm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_4) == JNI_OK ? env : nullptr;
}
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    if (android::binderVm != nullptr && android::binderVm != vm) {
        return JNI_ERR;
    }
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
        return JNI_ERR;
    }
    android::binderVm = vm;
    if (android::register_android_os_SystemClock(env) != 0 || env->ExceptionCheck() ||
        android::register_android_util_EventLog(env) != 0 || env->ExceptionCheck() ||
        android::register_android_util_Log(env) != 0 || env->ExceptionCheck() ||
        android::register_android_os_SystemProperties(env) != 0 || env->ExceptionCheck() ||
        register_android_os_Binder(env) != 0 || env->ExceptionCheck() ||
        android::register_android_os_Parcel(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_SYSTEM_SERVER_SERVICE_MANAGER
    if (android::register_android_os_ServiceManager(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
    return JNI_VERSION_1_6;
}
