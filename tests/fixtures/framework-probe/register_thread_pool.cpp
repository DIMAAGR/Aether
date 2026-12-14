// register_binder.cpp for a SystemServer that answers Binder calls on its own
// threads. The original file stays untouched: its build is pinned.
#include <binder/ProcessState.h>
#include <log/log.h>
#include <utils/threads.h>

#define JNI_OnLoad registerBinder
#include "register_binder.cpp"
#undef JNI_OnLoad

namespace android {
namespace {
JavaVM* getJavaVM() {
    return binderVm;
}
// The functions AndroidRuntime gives libutils to make native threads visible
// to the VM.
#include "runtime_threads.inc"
}
}

#ifdef AETHER_ACTIVITY
namespace android { int register_android_os_SharedMemory(JNIEnv*); }
#endif
extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void* reserved) {
    jint version = registerBinder(vm, reserved);
    if (version == JNI_ERR) {
        return version;
    }
#ifdef AETHER_ACTIVITY
    if (android::register_android_os_SharedMemory(android::binderFrameworkEnv()) != 0) return JNI_ERR;
#endif
    // What AndroidRuntime::startReg and AppRuntime::onZygoteInit do before
    // SystemServer.main runs.
    androidSetCreateThreadFunc(
            reinterpret_cast<android_create_thread_fn>(android::javaCreateThreadEtc));
    android::ProcessState::self()->startThreadPool();
    return version;
}
