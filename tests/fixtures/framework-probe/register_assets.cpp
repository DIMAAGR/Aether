#include "register_assets.h"

#include <cstdlib>

namespace android {
int register_android_content_res_ApkAssets(JNIEnv* env);
int register_android_content_StringBlock(JNIEnv* env);

static JavaVM* frameworkVm = nullptr;

JNIEnv* frameworkEnv() {
    JNIEnv* env = nullptr;
    if (frameworkVm == nullptr ||
        frameworkVm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
        std::abort();
    }
    return env;
}
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    if (android::frameworkVm != nullptr && android::frameworkVm != vm) {
        return JNI_ERR;
    }
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
        return JNI_ERR;
    }
    android::frameworkVm = vm;
    if (android::register_android_content_StringBlock(env) != 0 || env->ExceptionCheck() ||
        android::register_android_content_res_ApkAssets(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
    return JNI_VERSION_1_6;
}
