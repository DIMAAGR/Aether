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
// Same hosted AndroidRuntime binding as the server. ART already owns the VM.
extern "C" JavaVM* AndroidRuntimeGetJavaVM();
extern JavaVM* runtimeVm asm("_ZN7android14AndroidRuntime7mJavaVME");
extern JNIEnv* runtimeEnv() asm("_ZN7android14AndroidRuntime9getJNIEnvEv");
extern "C" int register_android_graphics_classes(JNIEnv*);
extern int register_android_hardware_SyncFence(JNIEnv*);
extern int register_android_hardware_OverlayProperties(JNIEnv*);
extern void android_os_Process_setCallingThreadPriority(JNIEnv*, jobject, jint);
namespace android {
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
}
#endif
#ifdef AETHER_VISUAL
namespace android {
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
}
#endif
extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void* reserved) {
    jint version = registerBinder(vm, reserved);
    if (version == JNI_ERR) {
        return version;
    }
#ifdef AETHER_ACTIVITY
    JNIEnv* env = android::binderFrameworkEnv();
    JavaVM* previous = AndroidRuntimeGetJavaVM();
    if (previous && previous != vm) return JNI_ERR;
    if (!previous) runtimeVm = vm;
    if (AndroidRuntimeGetJavaVM() != vm || runtimeEnv() != env) return JNI_ERR;
    // HandlerThread.run in SurfaceSyncGroup adjusts only the calling thread.
    const JNINativeMethod priority = {"setThreadPriority", "(I)V",
            reinterpret_cast<void*>(android_os_Process_setCallingThreadPriority)};
    jclass process = env->FindClass("android/os/Process");
    if (!process || env->RegisterNatives(process, &priority, 1) != JNI_OK) return JNI_ERR;
    env->DeleteLocalRef(process);
    // Original bindings used by ActivityThread.handleBindApplication.
    int (*const methods[])(JNIEnv*) = {
        android::register_android_os_SharedMemory,
        android::register_com_android_internal_util_VirtualRefBasePtr,
        android::register_android_util_MemoryIntArray,
        register_android_graphics_classes,
        android::register_android_os_GraphicsEnvironment,
        register_android_hardware_OverlayProperties,
        android::register_android_app_ActivityThread,
        android::register_android_animation_PropertyValuesHolder,
        // ViewRootImpl: transaction, surface, display callbacks and input.
        // The receiver and the queue must share libandroid_runtime's field IDs.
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
    for (auto method : methods) {
        if (method(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    }
#endif
#ifdef AETHER_VISUAL
    // SystemGesturesPointerEventListener and the app run in separate VMs.
    JNIEnv* input = android::binderFrameworkEnv();
    if (android::register_android_view_VelocityTracker(input) != 0 || input->ExceptionCheck()) return JNI_ERR;
#ifdef AETHER_ACTIVITY
    if (android::register_android_view_MotionEvent(input) != 0 || input->ExceptionCheck()
            || android::register_android_view_KeyCharacterMap(input) != 0 || input->ExceptionCheck()
            || android::register_android_view_InputDevice(input) != 0 || input->ExceptionCheck()
            || android::register_android_view_KeyEvent(input) != 0 || input->ExceptionCheck()) return JNI_ERR;
    // An installed app's SQLite and Room, as AndroidRuntime::startReg
    // registers them in every Zygote child (AET-149 build 42).
    int (*const database[])(JNIEnv*) = {
        android::register_android_database_CursorWindow,
        android::register_android_database_SQLiteConnection,
        android::register_android_database_SQLiteGlobal,
        android::register_android_database_SQLiteDebug,
        android::register_android_database_SQLiteRawStatement,
    };
    for (auto method : database) {
        if (method(input) != 0 || input->ExceptionCheck()) return JNI_ERR;
    }
#endif
#endif
    // What AndroidRuntime::startReg and AppRuntime::onZygoteInit do before
    // SystemServer.main runs.
    androidSetCreateThreadFunc(
            reinterpret_cast<android_create_thread_fn>(android::javaCreateThreadEtc));
    android::ProcessState::self()->startThreadPool();
    return version;
}
