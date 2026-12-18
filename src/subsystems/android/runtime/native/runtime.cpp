// The canonical framework JNI of a hosted process (ADR 080, AET-156). The
// pinned libandroid_runtime.so is the only implementation and the only owner
// of the Binder, Parcel and framework JNI state in the process. This library
// holds no copy of frameworks/base: it binds the one VM to AndroidRuntime,
// calls the original registrations in the order the hosted process used so
// far, installs AndroidRuntime's own thread hook and starts libbinder's pool,
// as AndroidRuntime::startReg and AppRuntime::onZygoteInit do in Android.
#include <iterator>

#include <binder/ProcessState.h>
#include <utils/AndroidThreads.h>

#include "vm.h"

// Exported by the pinned libandroid_runtime.so (92d438da…), as Zygote installs it.
extern int runtimeCreateThread(android_thread_func_t, void*, const char*, int32_t, size_t,
                               android_thread_id_t*)
        asm("_ZN7android14AndroidRuntime19javaCreateThreadEtcEPFiPvES1_PKcimPS1_");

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
int register_android_view_VelocityTracker(JNIEnv*);
int register_android_view_MotionEvent(JNIEnv*);
int register_android_view_KeyCharacterMap(JNIEnv*);
int register_android_view_InputDevice(JNIEnv*);
int register_android_view_KeyEvent(JNIEnv*);
int register_android_database_CursorWindow(JNIEnv*);
int register_android_database_SQLiteConnection(JNIEnv*);
int register_android_database_SQLiteGlobal(JNIEnv*);
int register_android_database_SQLiteDebug(JNIEnv*);
int register_android_database_SQLiteRawStatement(JNIEnv*);
#endif
} // namespace android

#ifdef AETHER_ACTIVITY
extern "C" int register_android_graphics_classes(JNIEnv*);
extern int register_android_hardware_SyncFence(JNIEnv*);
extern int register_android_hardware_OverlayProperties(JNIEnv*);
extern void android_os_Process_setCallingThreadPriority(JNIEnv*, jobject, jint);
#endif

namespace android {
// Transitional ABI, removed by AET-156 I2b. The pinned libandroid_servers*.so
// variants were compiled with AndroidRuntime::getJNIEnv() renamed to this
// symbol, which the earlier framework copies defined. It forwards to the
// original owner and holds no VM of its own, so there is still one authority.
JNIEXPORT JNIEnv* binderFrameworkEnv() { return aetherRuntimeEnv(); }
} // namespace android

using aether::Register;
using aether::registerAll;

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = aether::bindProcessVm(vm);
    if (!env) return JNI_ERR;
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
#ifdef AETHER_ACTIVITY
    // HandlerThread.run in SurfaceSyncGroup adjusts only the calling thread.
    const JNINativeMethod priority = {"setThreadPriority", "(I)V",
            reinterpret_cast<void*>(android_os_Process_setCallingThreadPriority)};
    jclass process = env->FindClass("android/os/Process");
    if (!process || env->RegisterNatives(process, &priority, 1) != JNI_OK) return JNI_ERR;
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
        android::register_android_view_MotionEvent,
        android::register_android_view_KeyCharacterMap,
        android::register_android_view_InputDevice,
        android::register_android_view_KeyEvent,
        android::register_android_database_CursorWindow,
        android::register_android_database_SQLiteConnection,
        android::register_android_database_SQLiteGlobal,
        android::register_android_database_SQLiteDebug,
        android::register_android_database_SQLiteRawStatement,
    };
    if (!registerAll(env, std::begin(visual), std::end(visual))) return JNI_ERR;
#endif
#endif
#ifdef AETHER_THREAD_POOL
    // What AndroidRuntime::startReg and AppRuntime::onZygoteInit do before
    // SystemServer.main or ActivityThread.main runs.
    androidSetCreateThreadFunc(reinterpret_cast<android_create_thread_fn>(runtimeCreateThread));
    android::ProcessState::self()->startThreadPool();
#endif
    return JNI_VERSION_1_6;
}
