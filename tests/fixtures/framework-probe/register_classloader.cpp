#include <jni.h>

namespace android {
int register_com_android_internal_os_ClassLoaderFactory(JNIEnv*);
}

// ClassLoaderFactory is required before SystemServer loads android_servers.
extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK ||
        android::register_com_android_internal_os_ClassLoaderFactory(env) != 0 ||
        env->ExceptionCheck()) {
        return JNI_ERR;
    }
    return JNI_VERSION_1_6;
}
