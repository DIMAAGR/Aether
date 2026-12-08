// The method body is extracted unchanged from the pinned Android framework.
#include <errno.h>
#include <jni.h>
#include <linux/fsverity.h>
#include <nativehelper/JNIHelp.h>
#include <sys/ioctl.h>
#include "enable-verity.inc"

bool register_verity(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"enableFsverityForFdNative", "(I)I", reinterpret_cast<void*>(enableFsverityForFd)},
    };
    return jniRegisterNativeMethods(env, "com/android/internal/security/VerityUtils",
                                    methods, 1) == 0 && !env->ExceptionCheck();
}
