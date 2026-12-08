// Keep the upstream decision about IncFS signatures in the pinned Android DSO.
#include <jni.h>
#include <incfs_ndk.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>
#include "incfs-signature.inc"

bool register_incfs_signature(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"nativeIsIncrementalPath", "(Ljava/lang/String;)Z",
         reinterpret_cast<void*>(nativeIsIncrementalPath)},
        {"nativeUnsafeGetFileSignature", "(Ljava/lang/String;)[B",
         reinterpret_cast<void*>(nativeUnsafeGetFileSignature)},
    };
    return jniRegisterNativeMethods(env, "android/os/incremental/IncrementalManager",
                                    methods, sizeof(methods) / sizeof(methods[0])) == 0 && !env->ExceptionCheck();
}
