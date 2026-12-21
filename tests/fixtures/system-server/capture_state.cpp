// Managed Android 15 r1 only. libaudioclient owns the singleton, delivery
// and death notifications. No host audio device is acquired here.
#define LOG_TAG "ExternalCaptureStateTracker"
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <utils/Errors.h>
#include <utils/RefBase.h>

namespace android {
class AudioSystem {
public:
#include "capture-abi.inc"
};

// AndroidRuntime owns the VM. Each callback obtains its own thread's env.
extern JNIEnv* runtimeEnv() asm("_ZN7android14AndroidRuntime9getJNIEnvEv");

namespace {
jmethodID gSetCaptureStateMethodId;
jmethodID gBinderDiedMethodId;
#include "capture-listener.inc"
}

__attribute__((visibility("hidden")))
int register_hosted_capture_state(JNIEnv* env) {
    // The boot class stays loaded for the lifetime of this VM. Only the
    // connected r1 Listener holds a global reference to an instance.
    jclass type = env->FindClass("com/android/server/soundtrigger_middleware/ExternalCaptureStateTracker");
    if (!type) return JNI_ERR;
    gSetCaptureStateMethodId = env->GetMethodID(type, "setCaptureState", "(Z)V");
    if (!gSetCaptureStateMethodId) return JNI_ERR;
    gBinderDiedMethodId = env->GetMethodID(type, "binderDied", "()V");
    if (!gBinderDiedMethodId) return JNI_ERR;
    return env->RegisterNatives(type, gMethods, NELEM(gMethods));
}
}
