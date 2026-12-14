#include <jni.h>

namespace android {
int register_android_server_alarm_AlarmManagerService(JNIEnv* env);
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
        return JNI_ERR;
    }
    const int status = android::register_android_server_alarm_AlarmManagerService(env);
    return status == 0 && !env->ExceptionCheck() ? JNI_VERSION_1_6 : JNI_ERR;
}
