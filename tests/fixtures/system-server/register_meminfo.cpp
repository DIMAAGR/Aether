#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <vector>

#include "sysmeminfo.h"
#include "debug-meminfo.inc"

bool register_meminfo(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"getMemInfo", "([J)V", reinterpret_cast<void*>(android_os_Debug_getMemInfo)},
    };
    return jniRegisterNativeMethods(env, "android/os/Debug", methods, 1) == 0 &&
           !env->ExceptionCheck();
}
