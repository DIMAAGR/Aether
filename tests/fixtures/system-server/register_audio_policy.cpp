// Android 15 r1, pinned libandroid_runtime.so. The hosted process creates
// its single ART VM before this bootstrap instead of using AndroidRuntime::startVm.
#include <jni.h>
#include <android/log.h>
#include <nativehelper/JNIHelp.h>
#include <string>
#include <algorithm>
#include <array>
#include <vector>
#include "sysmeminfo.h"
#include "process-memory.inc"
#include <sys/auxv.h>
#include <sys/prctl.h>
#include <asm/hwcap.h>

namespace {
#include "zygote-memory.inc"
}

// Android 15 r1 stats_pull_atom_callback.h and atoms.proto:1303-1304.
// libstatspull owns the registration queue and statsd lifetime. No graphics
// work is requested until a real pull. The service and VM share process life.
// Static method, platform libc++ ABI from the pinned libgui.so.
extern int32_t onPullAtom(int32_t, std::string*, bool*)
    asm("_ZN7android21SurfaceComposerClient10onPullAtomEiPNSt3__112basic_stringIcNS1_11char_traitsIcEENS1_9allocatorIcEEEEPb");
struct AStatsEventList;
struct AStatsManager_PullAtomMetadata;
extern "C" void AStatsManager_setPullAtomCallback(
        int32_t, AStatsManager_PullAtomMetadata*,
        int32_t (*)(int32_t, AStatsEventList*, void*), void*);

namespace {
constexpr int32_t GLOBAL_INFO = 10062;
constexpr int32_t LAYER_INFO = 10063;
constexpr int32_t PULL_SKIP = 1;

int32_t pullSurfaceStats(int32_t tag, AStatsEventList*, void*) {
    if (tag != GLOBAL_INFO && tag != LAYER_INFO) return PULL_SKIP;
    std::string proto;
    bool success = false;
    auto status = onPullAtom(tag, &proto, &success);
    if (status != 0 || !success) return PULL_SKIP;
    // A successful zero-length protobuf wrapper has zero repeated atoms.
    // Never discard real samples as an empty report. The renderer must add
    // the r1 TimeStatsAtoms decoder before serving non-empty payloads.
    if (!proto.empty()) {
        __android_log_print(ANDROID_LOG_ERROR, "AetherStats", "unsupported TimeStats atom %d", tag);
        return PULL_SKIP;
    }
    return 0; // AStatsManager_PULL_SUCCESS
}

void initializeNativePullers(JNIEnv*, jobject) {
    for (int32_t tag : {GLOBAL_INFO, LAYER_INFO}) {
        AStatsManager_setPullAtomCallback(tag, nullptr, pullSurfaceStats, nullptr);
    }
}

int registerPullers(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"initializeNativePullers", "()V", reinterpret_cast<void*>(initializeNativePullers)},
    };
    return jniRegisterNativeMethods(env, "com/android/server/stats/pull/StatsPullAtomService",
                                    methods, NELEM(methods));
}
} // namespace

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
int register_android_app_admin_SecurityLog(JNIEnv*);
int register_android_util_jar_StrictJarFile(JNIEnv*);
int register_android_os_HidlSupport(JNIEnv*);
int register_com_android_internal_os_KernelCpuBpfTracking(JNIEnv*);
int register_android_os_SharedMemory(JNIEnv*);
int register_android_view_SurfaceControlHdrLayerInfoListener(JNIEnv*);
int register_android_media_MediaMetrics(JNIEnv*);
}
int register_android_hardware_location_ActivityRecognitionHardware(JNIEnv*);
int register_android_media_AudioEffectDescriptor(JNIEnv*);
int register_android_media_AudioSystem(JNIEnv*);
int register_android_media_AudioDeviceAttributes(JNIEnv*);
int register_android_media_AudioAttributes(JNIEnv*);
int register_android_media_AudioProductStrategies(JNIEnv*);
int register_android_media_AudioVolumeGroups(JNIEnv*);

// Exported by the pinned runtime. Reads stay inside the guest filesystem.
// Android handles missing proc entries using its own false/null result.
// ProcessList catches RuntimeException from SetUserProfiles when the
// requested Android cgroup profile is unavailable in this environment.
extern void android_os_Process_freezeCgroupUID(JNIEnv*, jobject, jint, jboolean);
extern void android_os_Process_readProcLines(JNIEnv*, jobject, jstring, jobjectArray, jlongArray);
extern jboolean android_os_Process_readProcFile(JNIEnv*, jobject, jstring, jintArray,
                                                jobjectArray, jlongArray, jfloatArray);
extern jintArray android_os_Process_getPids(JNIEnv*, jobject, jstring, jintArray);
extern jintArray android_os_Process_getPidsForCommands(JNIEnv*, jobject, jobjectArray);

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

    const JNINativeMethod process[] = {
#ifndef AETHER_CANONICAL_RUNTIME
        {"readProcLines", "(Ljava/lang/String;[Ljava/lang/String;[J)V",
         reinterpret_cast<void*>(android_os_Process_readProcLines)},
        {"readProcFile", "(Ljava/lang/String;[I[Ljava/lang/String;[J[F)Z",
         reinterpret_cast<void*>(android_os_Process_readProcFile)},
        {"freezeCgroupUid", "(IZ)V", reinterpret_cast<void*>(android_os_Process_freezeCgroupUID)},
        {"getPids", "(Ljava/lang/String;[I)[I", reinterpret_cast<void*>(android_os_Process_getPids)},
        {"getPidsForCommands", "([Ljava/lang/String;)[I",
         reinterpret_cast<void*>(android_os_Process_getPidsForCommands)},
#endif
        {"getFreeMemory", "()J", reinterpret_cast<void*>(android_os_Process_getFreeMemory)},
        {"getTotalMemory", "()J", reinterpret_cast<void*>(totalMemory)},
    };
    if (jniRegisterNativeMethods(env, "android/os/Process", process, NELEM(process)) != 0 ||
        env->ExceptionCheck()) return false;

    const JNINativeMethod tagging[] = {
        {"nativeSupportsMemoryTagging", "()Z",
         reinterpret_cast<void*>(com_android_internal_os_Zygote_nativeSupportsMemoryTagging)},
        {"nativeSupportsTaggedPointers", "()Z",
         reinterpret_cast<void*>(com_android_internal_os_Zygote_nativeSupportsTaggedPointers)},
    };
    if (jniRegisterNativeMethods(env, "com/android/internal/os/Zygote", tagging, NELEM(tagging)) != 0 ||
        env->ExceptionCheck()) return false;

    using Register = int (*)(JNIEnv*);
    const Register methods[] = {
#ifndef AETHER_CANONICAL_RUNTIME
        android::register_com_android_internal_os_KernelCpuBpfTracking,
#endif
        registerPullers,
#ifndef AETHER_CANONICAL_RUNTIME
        android::register_android_app_admin_SecurityLog,
        android::register_android_util_jar_StrictJarFile,
        android::register_android_os_HidlSupport,
        android::register_android_os_SharedMemory,
        android::register_android_view_SurfaceControlHdrLayerInfoListener,
        android::register_android_media_MediaMetrics,
        register_android_hardware_location_ActivityRecognitionHardware,
        register_android_media_AudioEffectDescriptor,
        register_android_media_AudioSystem,
        register_android_media_AudioDeviceAttributes,
        register_android_media_AudioAttributes,
        register_android_media_AudioProductStrategies,
        register_android_media_AudioVolumeGroups,
        register_android_graphics_classes,
        register_android_graphics_GraphicsStatsService,
#endif
    };
    for (auto method : methods) {
        if (method(env) != 0 || env->ExceptionCheck()) return false;
    }
    __android_log_print(ANDROID_LOG_INFO, "AetherAudio", "original AudioSystem registered on hosted VM");
    return true;
}
