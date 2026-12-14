// Android 15 r1, pinned libandroid_runtime.so. The hosted process creates
// its single ART VM before this bootstrap instead of using AndroidRuntime::startVm.
#include <jni.h>
#include <android/log.h>
#include <nativehelper/JNIHelp.h>
#include <algorithm>
#include <array>
#include <vector>
#include "sysmeminfo.h"
#include "process-memory.inc"

// Process.getTotalMemory reads just totalram * mem_unit. Use the same
// process-visible MemTotal as Debug, without claiming a full Linux sysinfo.
static jlong totalMemory(JNIEnv*, jclass) {
    android::meminfo::SysMemInfo info;
    const std::string_view tag = android::meminfo::SysMemInfo::kMemTotal;
    uint64_t kib = 0;
    if (!info.ReadMemInfo(1, &tag, &kib) || !kib || kib > INT64_MAX / 1024) return -1;
    return static_cast<jlong>(kib * 1024);
}

extern "C" int register_android_graphics_classes(JNIEnv*);
extern "C" int register_android_graphics_GraphicsStatsService(JNIEnv*);
extern "C" JavaVM* AndroidRuntimeGetJavaVM();
extern JavaVM* runtimeVm asm("_ZN7android14AndroidRuntime7mJavaVME");
extern JNIEnv* runtimeEnv() asm("_ZN7android14AndroidRuntime9getJNIEnvEv");
namespace android {
int register_android_os_HidlSupport(JNIEnv*);
int register_android_os_SharedMemory(JNIEnv*);
int register_android_media_MediaMetrics(JNIEnv*);
}
int register_android_media_AudioEffectDescriptor(JNIEnv*);
int register_android_media_AudioSystem(JNIEnv*);
int register_android_media_AudioDeviceAttributes(JNIEnv*);
int register_android_media_AudioAttributes(JNIEnv*);
int register_android_media_AudioProductStrategies(JNIEnv*);
int register_android_media_AudioVolumeGroups(JNIEnv*);

bool register_audio_capabilities(JNIEnv* env) {
    // Single bootstrap owner before registration of callbacks. The VM and
    // runtime library outlive all callbacks, including on startup failure.
    // Never replace another VM or cache a thread-local JNIEnv.
    JavaVM* vm = nullptr;
    if (env->GetJavaVM(&vm) != JNI_OK || !vm) return false;
    JavaVM* previous = AndroidRuntimeGetJavaVM();
    if (previous && previous != vm) return false;
    if (!previous) runtimeVm = vm;
    if (AndroidRuntimeGetJavaVM() != vm || runtimeEnv() != env) return false;

    const JNINativeMethod memory[] = {
        {"getFreeMemory", "()J", reinterpret_cast<void*>(android_os_Process_getFreeMemory)},
        {"getTotalMemory", "()J", reinterpret_cast<void*>(totalMemory)},
    };
    if (jniRegisterNativeMethods(env, "android/os/Process", memory, NELEM(memory)) != 0 ||
        env->ExceptionCheck()) return false;

    using Register = int (*)(JNIEnv*);
    const Register methods[] = {
        android::register_android_os_HidlSupport,
        android::register_android_os_SharedMemory,
        android::register_android_media_MediaMetrics,
        register_android_media_AudioEffectDescriptor,
        register_android_media_AudioSystem,
        register_android_media_AudioDeviceAttributes,
        register_android_media_AudioAttributes,
        register_android_media_AudioProductStrategies,
        register_android_media_AudioVolumeGroups,
        register_android_graphics_classes,
        register_android_graphics_GraphicsStatsService,
    };
    for (auto method : methods) {
        if (method(env) != 0 || env->ExceptionCheck()) return false;
    }
    __android_log_print(ANDROID_LOG_INFO, "AetherAudio", "original AudioSystem registered on hosted VM");
    return true;
}
