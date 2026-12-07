#include <jni.h>
#include <bionic/malloc.h>
#include <nativehelper/JNIHelp.h>

#include "heap-init.inc"

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_4) != JNI_OK || env == nullptr) {
        return JNI_ERR;
    }
    const JNINativeMethod methods[] = {
        {"initZygoteChildHeapProfiling", "()V", reinterpret_cast<void*>(
                android_server_SystemServer_initZygoteChildHeapProfiling)},
    };
    if (jniRegisterNativeMethods(env, "com/android/server/SystemServer", methods, 1) != 0 ||
            env->ExceptionCheck()) {
        return JNI_ERR;
    }
    return JNI_VERSION_1_4;
}
