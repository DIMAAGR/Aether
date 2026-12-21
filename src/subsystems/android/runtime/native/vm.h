// The single JavaVM of a hosted process (ADR 039, ADR 080). ART creates the VM
// in the launcher, not AndroidRuntime::startVm, so the first integration
// library loaded binds it to AndroidRuntime::mJavaVM in the pinned
// libandroid_runtime.so. Every later library checks it is the same VM.
// Thread-safety: JNI_OnLoad runs under ART's library lock, one at a time.
#pragma once

#include <jni.h>

extern "C" JavaVM* AndroidRuntimeGetJavaVM();
extern JavaVM* aetherRuntimeVm asm("_ZN7android14AndroidRuntime7mJavaVME");
extern JNIEnv* aetherRuntimeEnv() asm("_ZN7android14AndroidRuntime9getJNIEnvEv");

namespace aether {
using Register = int (*)(JNIEnv*);

// Returns the calling thread's JNIEnv once the VM is the process VM.
inline JNIEnv* bindProcessVm(JavaVM* vm) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK || !env) {
        return nullptr;
    }
    JavaVM* previous = AndroidRuntimeGetJavaVM();
    if (previous && previous != vm) return nullptr;
    if (!previous) aetherRuntimeVm = vm;
    return AndroidRuntimeGetJavaVM() == vm && aetherRuntimeEnv() == env ? env : nullptr;
}

inline bool registerAll(JNIEnv* env, const Register* begin, const Register* end) {
    for (const Register* method = begin; method != end; ++method) {
        if ((*method)(env) != 0 || env->ExceptionCheck()) return false;
    }
    return true;
}
} // namespace aether
