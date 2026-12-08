// SystemServer's private JNI contract from android-15.0.0_r1. The upstream
// caller discards libhardware_legacy errors; surface them across JNI here.
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>
#include <errno.h>
#include <sys/prctl.h>

static void change(JNIEnv* env, jstring value, bool acquire) {
    ScopedUtfChars name(env, value);
    if (!name.c_str()) return; // a JNI exception is pending
    if (prctl(0x41455457, static_cast<unsigned long>(acquire), name.c_str(),
              static_cast<unsigned long>(name.size()), 0UL) != 0) {
        int error = errno;
        jniThrowException(env, error == EACCES ? "java/lang/SecurityException"
                                              : "java/lang/IllegalStateException",
                          acquire ? "partial suspend blocker acquisition failed"
                                  : "partial suspend blocker release failed");
    }
}

static void nativeAcquireSuspendBlocker(JNIEnv* env, jclass, jstring name) {
    change(env, name, true);
}

static void nativeReleaseSuspendBlocker(JNIEnv* env, jclass, jstring name) {
    change(env, name, false);
}

bool register_suspend_blockers(JNIEnv* env) {
    const JNINativeMethod methods[] = {
#include "suspend-blocker-methods.inc"
    };
    return jniRegisterNativeMethods(env, "com/android/server/power/PowerManagerService",
                                    methods, sizeof(methods) / sizeof(methods[0])) == 0 &&
           !env->ExceptionCheck();
}
