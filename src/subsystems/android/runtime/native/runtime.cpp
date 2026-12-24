// The canonical framework JNI of a hosted process (ADR 080, AET-156). The
// pinned libandroid_runtime.so is the only implementation and the only owner
// of the Binder, Parcel and framework JNI state in the process. This library
// holds no copy of frameworks/base: it binds the one VM to AndroidRuntime,
// calls the original registrations in the order the hosted process used so
// far, installs AndroidRuntime's own thread hook and starts libbinder's pool,
// as AndroidRuntime::startReg and AppRuntime::onZygoteInit do in Android.
#include <stdio.h>
#include <time.h>

#include <iterator>

#include <binder/ProcessState.h>
#include <utils/AndroidThreads.h>

#include "vm.h"

// Exported by the pinned libandroid_runtime.so (92d438da…), as Zygote installs it.
extern int runtimeCreateThread(android_thread_func_t, void*, const char*, int32_t, size_t,
                               android_thread_id_t*)
        asm("_ZN7android14AndroidRuntime19javaCreateThreadEtcEPFiPvES1_PKcimPS1_");

#ifdef AETHER_START_REG
// Exported by the pinned libandroid_runtime.so: the registration Zygote runs
// before SystemServer.main, gRegJNI in the order of AndroidRuntime.cpp.
extern int runtimeStartReg(JNIEnv*) asm("_ZN7android14AndroidRuntime8startRegEP7_JNIEnv");
// The canonical launcher loads this integration through the boot class
// before invoking main, then registers its own hosted Process natives. No
// library lookup across linker namespaces is required here.

// android.os.Debug.getGpuTotalUsageKb reads the gpuMem BPF map that bpfloader
// pins on every Android device. The guest kernel has no BPF (bpf() answers
// ENOSYS), and BpfMapRO aborts in its constructor before ReadProcessGpuUsageKb
// reaches its own "map not valid" branch, which returns false and makes the
// original JNI answer -1. This hosted native gives that same -1 without
// constructing the map. ActivityManager calls it when it reports memory after
// an app dies.
static jlong hostedGpuTotalUsageKb(JNIEnv*, jclass) {
    return -1;
}

static bool registerHostedDebug(JNIEnv* env) {
    static const JNINativeMethod methods[] = {
            {"getGpuTotalUsageKb", "()J", reinterpret_cast<void*>(hostedGpuTotalUsageKb)},
    };
    jclass debug = env->FindClass("android/os/Debug");
    if (debug == nullptr) return false;
    const bool registered =
            env->RegisterNatives(debug, methods, std::size(methods)) == JNI_OK;
    env->DeleteLocalRef(debug);
    if (!registered || env->ExceptionCheck()) {
        fprintf(stderr, "aether runtime: hosted Debug registration refused\n");
        return false;
    }
    return true;
}
#endif

int register_android_os_Binder(JNIEnv*);

namespace android {
int register_android_os_Parcel(JNIEnv*);
int register_android_os_SystemClock(JNIEnv*);
int register_android_os_SystemProperties(JNIEnv*);
int register_android_util_EventLog(JNIEnv*);
int register_android_util_Log(JNIEnv*);
int register_android_os_ServiceManager(JNIEnv*);
#ifdef AETHER_ACTIVITY
int register_android_util_MemoryIntArray(JNIEnv*);
int register_com_android_internal_util_VirtualRefBasePtr(JNIEnv*);
int register_android_os_SharedMemory(JNIEnv*);
int register_android_view_DisplayEventReceiver(JNIEnv*);
int register_android_view_Surface(JNIEnv*);
int register_android_view_SurfaceControl(JNIEnv*);
int register_android_view_SurfaceSession(JNIEnv*);
int register_android_graphics_BLASTBufferQueue(JNIEnv*);
int register_android_os_MessageQueue(JNIEnv*);
int register_android_view_InputChannel(JNIEnv*);
int register_android_view_InputEventReceiver(JNIEnv*);
int register_android_view_WindowManagerGlobal(JNIEnv*);
int register_android_animation_PropertyValuesHolder(JNIEnv*);
int register_android_app_ActivityThread(JNIEnv*);
int register_android_os_GraphicsEnvironment(JNIEnv*);
#endif
#ifdef AETHER_VISUAL
int register_android_app_Activity(JNIEnv*);
int register_android_view_VelocityTracker(JNIEnv*);
int register_android_opengl_classes(JNIEnv*);
int register_android_view_MotionEvent(JNIEnv*);
int register_android_view_KeyCharacterMap(JNIEnv*);
int register_android_view_InputDevice(JNIEnv*);
int register_android_view_KeyEvent(JNIEnv*);
int register_android_database_CursorWindow(JNIEnv*);
int register_android_database_SQLiteConnection(JNIEnv*);
int register_android_database_SQLiteGlobal(JNIEnv*);
int register_android_database_SQLiteDebug(JNIEnv*);
int register_android_database_SQLiteRawStatement(JNIEnv*);
int register_android_os_FileObserver(JNIEnv*);
int register_android_os_MemoryFile(JNIEnv*);
int register_android_os_Debug(JNIEnv*);
int register_android_os_storage_StorageManager(JNIEnv*);
int register_android_net_LocalSocketImpl(JNIEnv*);
int register_android_text_AndroidCharacter(JNIEnv*);
int register_android_util_CharsetUtils(JNIEnv*);
int register_android_graphics_SurfaceTexture(JNIEnv*);
int register_android_view_TextureView(JNIEnv*);
int register_android_view_InputQueue(JNIEnv*);
int register_android_app_NativeActivity(JNIEnv*);
#endif
} // namespace android

#ifdef AETHER_ACTIVITY
extern "C" int register_android_graphics_classes(JNIEnv*);
extern int register_android_hardware_SyncFence(JNIEnv*);
extern int register_android_hardware_OverlayProperties(JNIEnv*);
#ifdef AETHER_VISUAL
extern int register_android_hardware_HardwareBuffer(JNIEnv*);
extern int register_android_hardware_SensorManager(JNIEnv*);
extern int register_com_google_android_gles_jni_EGLImpl(JNIEnv*);
extern int register_com_google_android_gles_jni_GLImpl(JNIEnv*);
extern int register_android_opengl_jni_EGL14(JNIEnv*);
extern int register_android_opengl_jni_EGL15(JNIEnv*);
extern int register_android_opengl_jni_EGLExt(JNIEnv*);
extern int register_android_opengl_jni_GLES10(JNIEnv*);
extern int register_android_opengl_jni_GLES10Ext(JNIEnv*);
extern int register_android_opengl_jni_GLES11(JNIEnv*);
extern int register_android_opengl_jni_GLES11Ext(JNIEnv*);
extern int register_android_opengl_jni_GLES20(JNIEnv*);
extern int register_android_opengl_jni_GLES30(JNIEnv*);
extern int register_android_opengl_jni_GLES31(JNIEnv*);
extern int register_android_opengl_jni_GLES31Ext(JNIEnv*);
extern int register_android_opengl_jni_GLES32(JNIEnv*);
extern int register_android_media_audio_common_AidlConversion(JNIEnv*);
extern int register_android_media_AudioAttributes(JNIEnv*);
extern int register_android_media_AudioDeviceAttributes(JNIEnv*);
extern int register_android_media_AudioEffectDescriptor(JNIEnv*);
extern int register_android_media_AudioProductStrategies(JNIEnv*);
extern int register_android_media_AudioRecord(JNIEnv*);
extern int register_android_media_AudioSystem(JNIEnv*);
extern int register_android_media_AudioTrack(JNIEnv*);
extern int register_android_media_AudioVolumeGroups(JNIEnv*);
extern int register_android_media_AudioVolumeGroupChangeHandler(JNIEnv*);
extern int register_android_media_MicrophoneInfo(JNIEnv*);
extern int register_android_media_ToneGenerator(JNIEnv*);
#endif
extern void android_os_Process_setCallingThreadPriority(JNIEnv*, jobject, jint);
#ifdef AETHER_VISUAL
extern void android_os_Process_setThreadPriority(JNIEnv*, jobject, jint, jint);
extern jint android_os_Process_getThreadPriority(JNIEnv*, jobject, jint);
extern jint android_os_Process_getUidForName(JNIEnv*, jobject, jstring);
extern jint android_os_Process_getGidForName(JNIEnv*, jobject, jstring);

// The original of this public call is static in its library. It is this clock.
static jlong elapsedCpuTime(JNIEnv*, jobject) {
    timespec now{};
    clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &now);
    return jlong(now.tv_sec) * 1000 + now.tv_nsec / 1000000;
}
#endif
extern void android_os_Process_sendSignal(JNIEnv*, jobject, jint, jint);
extern void android_os_Process_sendSignalQuiet(JNIEnv*, jobject, jint, jint);
extern void android_os_Process_sendSignalThrows(JNIEnv*, jobject, jint, jint);
#endif

#ifdef AETHER_LEGACY_SERVERS_JNI
namespace android {
// Laboratory only (build-queue.sh). The older pinned libandroid_servers*.so
// variants were compiled with AndroidRuntime::getJNIEnv() renamed to this
// symbol. It forwards to the original owner and holds no VM of its own. The
// production SystemServer JNI (AET-156 I2b) calls the original directly.
JNIEXPORT JNIEnv* binderFrameworkEnv() { return aetherRuntimeEnv(); }
} // namespace android
#endif

using aether::Register;
using aether::registerAll;

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = aether::bindProcessVm(vm);
    if (!env) return JNI_ERR;
#ifdef AETHER_START_REG
    // SystemServer: every framework binding comes from the original, as in a
    // Zygote child. Libraries loaded later only add or replace hosted natives.
    if (runtimeStartReg(env) < 0 || env->ExceptionCheck()) return JNI_ERR;
    if (!registerHostedDebug(env)) return JNI_ERR;
#else
    const Register core[] = {
        android::register_android_os_SystemClock,
        android::register_android_util_EventLog,
        android::register_android_util_Log,
        android::register_android_os_SystemProperties,
        register_android_os_Binder,
        android::register_android_os_Parcel,
        android::register_android_os_ServiceManager,
    };
    if (!registerAll(env, std::begin(core), std::end(core))) return JNI_ERR;
#endif
#ifdef AETHER_ACTIVITY
    // HandlerThread.run in SurfaceSyncGroup adjusts only the calling thread.
    // Process.killProcess sends a signal to the app itself.
    const JNINativeMethod own[] = {
        {"setThreadPriority", "(I)V",
            reinterpret_cast<void*>(android_os_Process_setCallingThreadPriority)},
        {"sendSignal", "(II)V", reinterpret_cast<void*>(android_os_Process_sendSignal)},
        {"sendSignalQuiet", "(II)V", reinterpret_cast<void*>(android_os_Process_sendSignalQuiet)},
        {"sendSignalThrows", "(II)V", reinterpret_cast<void*>(android_os_Process_sendSignalThrows)},
#ifdef AETHER_VISUAL
        // The rest of the public API that needs no authority over others.
        {"setThreadPriority", "(II)V", reinterpret_cast<void*>(android_os_Process_setThreadPriority)},
        {"getThreadPriority", "(I)I", reinterpret_cast<void*>(android_os_Process_getThreadPriority)},
        {"getUidForName", "(Ljava/lang/String;)I", reinterpret_cast<void*>(android_os_Process_getUidForName)},
        {"getGidForName", "(Ljava/lang/String;)I", reinterpret_cast<void*>(android_os_Process_getGidForName)},
        {"getElapsedCpuTime", "()J", reinterpret_cast<void*>(elapsedCpuTime)},
#endif
    };
    jclass process = env->FindClass("android/os/Process");
    if (!process || env->RegisterNatives(process, own, std::size(own)) != JNI_OK) return JNI_ERR;
    env->DeleteLocalRef(process);
    // Original bindings used by ActivityThread.handleBindApplication and by
    // ViewRootImpl: transaction, surface, display callbacks and input.
    const Register activity[] = {
        android::register_android_os_SharedMemory,
        android::register_com_android_internal_util_VirtualRefBasePtr,
        android::register_android_util_MemoryIntArray,
        register_android_graphics_classes,
        android::register_android_os_GraphicsEnvironment,
        register_android_hardware_OverlayProperties,
        android::register_android_app_ActivityThread,
        android::register_android_animation_PropertyValuesHolder,
        android::register_android_view_DisplayEventReceiver,
        android::register_android_view_Surface,
        register_android_hardware_SyncFence,
        android::register_android_view_SurfaceControl,
        android::register_android_view_SurfaceSession,
        android::register_android_graphics_BLASTBufferQueue,
        android::register_android_os_MessageQueue,
        android::register_android_view_InputChannel,
        android::register_android_view_InputEventReceiver,
        android::register_android_view_WindowManagerGlobal,
    };
    if (!registerAll(env, std::begin(activity), std::end(activity))) return JNI_ERR;
#endif
#ifdef AETHER_VISUAL
    // SystemGesturesPointerEventListener and the app run in separate VMs.
    if (android::register_android_view_VelocityTracker(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_ACTIVITY
    // Input events, and an installed app's SQLite and Room, as
    // AndroidRuntime::startReg registers them in every Zygote child.
    const Register visual[] = {
        // Activity.getDlWarning, which r1 calls in every debuggable app.
        android::register_android_app_Activity,
        android::register_android_view_MotionEvent,
        android::register_android_view_KeyCharacterMap,
        android::register_android_view_InputDevice,
        android::register_android_view_KeyEvent,
        android::register_android_database_CursorWindow,
        android::register_android_database_SQLiteConnection,
        android::register_android_database_SQLiteGlobal,
        android::register_android_database_SQLiteDebug,
        android::register_android_database_SQLiteRawStatement,
        // Public API that any app may call and that costs little to register.
        // The original startReg takes 130 ms, so it does not run here.
        android::register_android_os_FileObserver,
        android::register_android_os_MemoryFile,
        android::register_android_os_Debug,
        android::register_android_os_storage_StorageManager,
        android::register_android_net_LocalSocketImpl,
        android::register_android_text_AndroidCharacter,
        android::register_android_util_CharsetUtils,
        android::register_android_graphics_SurfaceTexture,
        android::register_android_view_TextureView,
        android::register_android_view_InputQueue,
        android::register_android_app_NativeActivity,
        register_android_hardware_SensorManager,
        // EGL and OpenGL ES from Java, as GLSurfaceView uses them.
        register_com_google_android_gles_jni_EGLImpl,
        register_com_google_android_gles_jni_GLImpl,
        register_android_opengl_jni_EGL14,
        register_android_opengl_jni_EGL15,
        register_android_opengl_jni_EGLExt,
        register_android_opengl_jni_GLES10,
        register_android_opengl_jni_GLES10Ext,
        register_android_opengl_jni_GLES11,
        register_android_opengl_jni_GLES11Ext,
        register_android_opengl_jni_GLES20,
        register_android_opengl_jni_GLES30,
        register_android_opengl_jni_GLES31,
        register_android_opengl_jni_GLES31Ext,
        register_android_opengl_jni_GLES32,
        android::register_android_opengl_classes,
        // A player asks for these before it plays anything.
        register_android_hardware_HardwareBuffer,
        register_android_media_audio_common_AidlConversion,
        register_android_media_AudioAttributes,
        register_android_media_AudioDeviceAttributes,
        register_android_media_AudioEffectDescriptor,
        register_android_media_AudioProductStrategies,
        register_android_media_AudioRecord,
        register_android_media_AudioSystem,
        register_android_media_AudioTrack,
        register_android_media_AudioVolumeGroups,
        register_android_media_AudioVolumeGroupChangeHandler,
        register_android_media_MicrophoneInfo,
        register_android_media_ToneGenerator,
    };
    if (!registerAll(env, std::begin(visual), std::end(visual))) return JNI_ERR;
#endif
#endif
#ifdef AETHER_THREAD_POOL
    // What AndroidRuntime::startReg and AppRuntime::onZygoteInit do before
    // SystemServer.main or ActivityThread.main runs. startReg already set the hook.
#ifndef AETHER_START_REG
    androidSetCreateThreadFunc(reinterpret_cast<android_create_thread_fn>(runtimeCreateThread));
#endif
    android::ProcessState::self()->startThreadPool();
#endif
    return JNI_VERSION_1_6;
}
