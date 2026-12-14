// This translation unit extends the pinned SettingsProvider registration.
#define register_audio_capabilities register_audio_limits
#include "register_audio_capabilities.cpp"
#undef register_audio_capabilities

#ifdef AETHER_AUDIO_PARAMETERS
#include <algorithm>
#include <binder/Parcelable.h>
#include <memory>
#include <string>
struct audio_attributes_t;
using audio_devices_t = uint32_t;
constexpr audio_devices_t AUDIO_DEVICE_NONE = 0;
#include <vector>
#include <log/log.h>
#include <utils/String8.h>
#endif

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
#ifdef AETHER_AUDIO_PARAMETERS
        {"getDevicesForAttributes", "(Landroid/media/AudioAttributes;[Landroid/media/AudioDeviceAttributes;Z)I",
         reinterpret_cast<void*>(android_media_AudioSystem_getDevicesForAttributes)},
        {"getMaxVolumeIndexForAttributes", "(Landroid/media/AudioAttributes;)I",
         reinterpret_cast<void*>(android_media_AudioSystem_getMaxVolumeIndexForAttributes)},
        {"getMinVolumeIndexForAttributes", "(Landroid/media/AudioAttributes;)I",
         reinterpret_cast<void*>(android_media_AudioSystem_getMinVolumeIndexForAttributes)},
        {"setParameters", "(Ljava/lang/String;)I",
         reinterpret_cast<void*>(android_media_AudioSystem_setParameters)},
#endif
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
int register_android_media_AudioDeviceAttributes(JNIEnv*);
int register_android_media_AudioAttributes(JNIEnv*);
int register_android_media_AudioProductStrategies(JNIEnv*);

bool register_audio_capabilities(JNIEnv* env) {
#ifdef AETHER_AUDIO_PARAMETERS
    if (register_android_media_AudioDeviceAttributes(env) != 0 || env->ExceptionCheck()) return false;
#endif
    return register_audio_limits(env) && android::register_audio_client(env)
            && register_android_media_AudioAttributes(env) == 0 && !env->ExceptionCheck()
            && register_android_media_AudioProductStrategies(env) == 0 && !env->ExceptionCheck();
}
