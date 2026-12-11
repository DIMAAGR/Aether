#include <jni.h>
#include <nativehelper/JNIHelp.h>

// The constants of AudioSystem that need no audio server: r1's own functions.
#include "audio-capabilities.inc"

bool register_audio_capabilities(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"native_getMaxChannelCount", "()I",
         reinterpret_cast<void*>(android_media_AudioSystem_getMaxChannelCount)},
        {"native_getMaxSampleRate", "()I",
         reinterpret_cast<void*>(android_media_AudioSystem_getMaxSampleRate)},
        {"native_getMinSampleRate", "()I",
         reinterpret_cast<void*>(android_media_AudioSystem_getMinSampleRate)},
    };
    return jniRegisterNativeMethods(env, "android/media/AudioSystem", methods, NELEM(methods)) == 0;
}
