// Read-only methods from the Android 15 NativeLibraryHelper and libandroidfw.
#include <jni.h>
#include <limits.h>
#include <memory>
#include <vector>
#include <androidfw/ApkParsing.h>
#include <androidfw/ZipFileRO.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>

#define RS_BITCODE_SUFFIX ".bc"

namespace android {
#include "package-abi.inc"

static const JNINativeMethod methods[] = {
    {"nativeOpenApk", "(Ljava/lang/String;)J", (void*)com_android_internal_content_NativeLibraryHelper_openApk},
    {"nativeClose", "(J)V", (void*)com_android_internal_content_NativeLibraryHelper_close},
    {"nativeFindSupportedAbi", "(J[Ljava/lang/String;Z)I", (void*)com_android_internal_content_NativeLibraryHelper_findSupportedAbi},
    {"hasRenderscriptBitcode", "(J)I", (void*)com_android_internal_content_NativeLibraryHelper_hasRenderscriptBitcode},
};
}

bool register_package_abi(JNIEnv* env) {
    return jniRegisterNativeMethods(env, "com/android/internal/content/NativeLibraryHelper",
                                    android::methods, sizeof(android::methods) / sizeof(android::methods[0])) == 0 &&
           !env->ExceptionCheck();
}
