// This translation unit extends the pinned SettingsProvider registration.
#define register_audio_capabilities register_audio_limits
#include "register_audio_capabilities.cpp"
#undef register_audio_capabilities


namespace android {
JNIEnv* binderFrameworkEnv();
namespace {
constexpr const char* kClassPathName = "android/media/AudioSystem";
struct {
    jmethodID postRoutingUpdatedFromNative;
    jmethodID postVolRangeInitReqFromNative;
} gAudioPolicyEventHandlerMethods;
}

// Pinned r1 declarations, callback bodies and native entry points.
#include "audio-client.inc"

bool register_audio_client(JNIEnv* env) {
    // Looking up static methods may initialize AudioSystem, which needs the limits.
    jclass clazz = env->FindClass(kClassPathName);
    if (!clazz) return false;
    auto& events = gAudioPolicyEventHandlerMethods;
    events.postRoutingUpdatedFromNative = env->GetStaticMethodID(
            clazz, "routingCallbackFromNative", "()V");
    if (events.postRoutingUpdatedFromNative) {
        events.postVolRangeInitReqFromNative = env->GetStaticMethodID(
                clazz, "volRangeInitReqCallbackFromNative", "()V");
    }
    env->DeleteLocalRef(clazz);
    if (!events.postRoutingUpdatedFromNative || !events.postVolRangeInitReqFromNative) return false;
    const JNINativeMethod methods[] = {
        {"native_register_routing_callback", "()V",
         reinterpret_cast<void*>(android_media_AudioSystem_registerRoutingCallback)},
        {"native_register_vol_range_init_req_callback", "()V",
         reinterpret_cast<void*>(android_media_AudioSystem_registerVolRangeInitReqCallback)},
    };
    return jniRegisterNativeMethods(env, kClassPathName, methods, NELEM(methods)) == 0;
}
}

// These two original registrations live in the already loaded libandroid_runtime.
// The strategy converter uses the AudioAttributes class and field caches.
int register_android_media_AudioAttributes(JNIEnv*);
int register_android_media_AudioProductStrategies(JNIEnv*);

bool register_audio_capabilities(JNIEnv* env) {
    return register_audio_limits(env) && android::register_audio_client(env)
            && register_android_media_AudioAttributes(env) == 0 && !env->ExceptionCheck()
            && register_android_media_AudioProductStrategies(env) == 0 && !env->ExceptionCheck();
}
