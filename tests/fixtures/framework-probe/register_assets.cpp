#include "register_assets.h"

#include <cstdlib>

namespace android {
#ifdef AETHER_FRAMEWORK_ASSET_MANAGER
int register_android_content_AssetManager(JNIEnv* env);
int register_android_content_XmlBlock(JNIEnv* env);
int register_android_os_Trace(JNIEnv* env);
int register_com_android_internal_content_om_OverlayConfig(JNIEnv* env);
#endif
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
#ifdef AETHER_FRAMEWORK_ASSET_MANAGER
    if (android::register_android_content_AssetManager(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
    if (android::register_android_content_StringBlock(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_FRAMEWORK_ASSET_MANAGER
    if (android::register_android_content_XmlBlock(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
    if (android::register_android_content_res_ApkAssets(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_FRAMEWORK_ASSET_MANAGER
    if (android::register_android_os_Trace(env) != 0 || env->ExceptionCheck() ||
        android::register_com_android_internal_content_om_OverlayConfig(env) != 0 ||
        env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
    return JNI_VERSION_1_6;
}
