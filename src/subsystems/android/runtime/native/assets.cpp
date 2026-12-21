// AssetManager, ApkAssets, StringBlock, XmlBlock, Trace and OverlayConfig
// natives from the pinned libandroid_runtime.so (ADR 080), in the order the
// hosted processes registered them before AET-156.
#include <iterator>

#include "vm.h"

namespace android {
int register_android_content_AssetManager(JNIEnv*);
int register_android_content_StringBlock(JNIEnv*);
int register_android_content_XmlBlock(JNIEnv*);
int register_android_content_res_ApkAssets(JNIEnv*);
int register_android_os_Trace(JNIEnv*);
int register_com_android_internal_content_om_OverlayConfig(JNIEnv*);
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = aether::bindProcessVm(vm);
    const aether::Register registrations[] = {
        android::register_android_content_AssetManager,
        android::register_android_content_StringBlock,
        android::register_android_content_XmlBlock,
        android::register_android_content_res_ApkAssets,
        android::register_android_os_Trace,
        android::register_com_android_internal_content_om_OverlayConfig,
    };
    return env && aether::registerAll(env, std::begin(registrations), std::end(registrations))
            ? JNI_VERSION_1_6
            : JNI_ERR;
}
