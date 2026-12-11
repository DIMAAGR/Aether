#include <jni.h>
#include <bionic/malloc.h>
#include <nativehelper/JNIHelp.h>

#include "heap-init.inc"

#ifdef AETHER_INCREMENTAL
extern "C" jlong Incremental_IncrementalService_Start(JNIEnv*);
#include "incremental-start.inc"
#endif

#ifdef AETHER_HWUI_POLICY
bool register_hwui_policy(JNIEnv* env);
#endif
#ifdef AETHER_POWER_STATS
namespace android {
int register_android_server_PowerStatsService(JNIEnv* env);
}
#endif
#ifdef AETHER_ISTATS
bool register_istats(JNIEnv* env);
#endif
#ifdef AETHER_MEMTRACK
bool register_memtrack(JNIEnv* env);
#endif

#ifdef AETHER_MEMINFO
bool register_meminfo(JNIEnv* env);
#endif

#ifdef AETHER_MEMORY_PRESSURE
namespace android {
int register_android_server_am_LowMemDetector(JNIEnv* env);
int register_android_server_am_OomConnection(JNIEnv* env);
int register_android_os_Debug(JNIEnv* env);
int register_android_os_FileObserver(JNIEnv* env);
int register_android_server_BatteryStatsService(JNIEnv* env);
}
#endif

#ifdef AETHER_POWER_INIT
bool register_power_init(JNIEnv*);
#endif

#ifdef AETHER_SUSPEND_BLOCKERS
bool register_suspend_blockers(JNIEnv*);
#endif

#ifdef AETHER_PRIVATE_DISPLAY
bool register_private_display(JNIEnv*);
#endif

#ifdef AETHER_DISPLAY_XML
bool register_charset(JNIEnv*);
#ifdef AETHER_USER_VERITY
bool register_verity(JNIEnv*);
#ifdef AETHER_PACKAGE_SIGNATURE
bool register_incfs_signature(JNIEnv*);
#ifdef AETHER_PACKAGE_ABI
bool register_package_abi(JNIEnv*);
#ifdef AETHER_PACKAGE_SETTINGS
bool register_audio_capabilities(JNIEnv*);
namespace android {
int register_android_os_SELinux(JNIEnv*);
int register_android_net_LocalSocketImpl(JNIEnv*);
int register_android_content_res_ResourceTimer(JNIEnv*);
int register_com_android_internal_os_ClassLoaderFactory(JNIEnv*);
int register_android_database_CursorWindow(JNIEnv*);
int register_android_database_SQLiteConnection(JNIEnv*);
int register_android_database_SQLiteGlobal(JNIEnv*);
int register_android_database_SQLiteDebug(JNIEnv*);
int register_android_database_SQLiteRawStatement(JNIEnv*);
int register_android_util_MemoryIntArray(JNIEnv*);
int register_android_server_am_CachedAppOptimizer(JNIEnv*);
int register_android_server_LightsService(JNIEnv*);
#ifdef AETHER_HINT_MANAGER
int register_android_server_HintManagerService(JNIEnv*);
#ifdef AETHER_VIBRATOR_MANAGER
int register_android_server_vibrator_VibratorManagerService(JavaVM*, JNIEnv*);
int register_android_server_vibrator_VibratorController(JavaVM*, JNIEnv*);
#ifdef AETHER_SYSTEM_CLOCK
int register_com_android_server_SystemClockTime(JNIEnv*);
#endif
#endif
#endif
int register_android_os_HwBinder(JNIEnv*);
int register_android_os_HwBlob(JNIEnv*);
int register_android_os_HwParcel(JNIEnv*);
int register_android_os_HwRemoteBinder(JNIEnv*);
int register_android_os_NativeHandle(JNIEnv*);
int register_android_os_HidlMemory(JNIEnv*);
}
#endif
#endif
#endif
#endif
#endif
#ifdef AETHER_DISPLAY_DEVICE
bool register_display_device(JNIEnv*);
#endif
#ifdef AETHER_DISPLAY_EVENTS
bool register_display_events(JNIEnv*);
#endif
#ifdef AETHER_COLOR_SPACE
bool register_color_space(JNIEnv*);
#endif

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_4) != JNI_OK || env == nullptr) {
        return JNI_ERR;
    }
    const JNINativeMethod methods[] = {
#ifdef AETHER_INCREMENTAL
        {"startIncrementalService", "()J", reinterpret_cast<void*>(android_server_SystemServer_startIncrementalService)},
#endif
        {"initZygoteChildHeapProfiling", "()V", reinterpret_cast<void*>(
                android_server_SystemServer_initZygoteChildHeapProfiling)},
    };
    if (jniRegisterNativeMethods(env, "com/android/server/SystemServer", methods, sizeof(methods) / sizeof(methods[0])) != 0 ||
            env->ExceptionCheck()) {
        return JNI_ERR;
    }
#ifdef AETHER_HWUI_POLICY
    if (!register_hwui_policy(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_POWER_STATS
    if (android::register_android_server_PowerStatsService(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_ISTATS
    if (!register_istats(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_MEMTRACK
    if (!register_memtrack(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_MEMINFO
    if (!register_meminfo(env)) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_MEMORY_PRESSURE
    if (android::register_android_os_Debug(env) != 0 || env->ExceptionCheck() ||
        android::register_android_os_FileObserver(env) != 0 || env->ExceptionCheck() ||
        android::register_android_server_BatteryStatsService(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
    if (android::register_android_server_am_LowMemDetector(env) != 0 || env->ExceptionCheck() ||
        android::register_android_server_am_OomConnection(env) != 0 || env->ExceptionCheck()) {
        return JNI_ERR;
    }
#endif
#ifdef AETHER_SUSPEND_BLOCKERS
    if (!register_suspend_blockers(env)) return JNI_ERR;
#endif
#ifdef AETHER_POWER_INIT
    if (!register_power_init(env)) return JNI_ERR;
#endif
#ifdef AETHER_PRIVATE_DISPLAY
    if (!register_private_display(env)) return JNI_ERR;
#endif
#ifdef AETHER_COLOR_SPACE
    if (!register_color_space(env)) return JNI_ERR;
#endif
#ifdef AETHER_DISPLAY_EVENTS
    if (!register_display_events(env)) return JNI_ERR;
#endif
#ifdef AETHER_DISPLAY_DEVICE
    if (!register_display_device(env)) return JNI_ERR;
#endif
#ifdef AETHER_DISPLAY_XML
    if (!register_charset(env)) return JNI_ERR;
#ifdef AETHER_USER_VERITY
    if (!register_verity(env)) return JNI_ERR;
#ifdef AETHER_PACKAGE_SIGNATURE
    if (!register_incfs_signature(env)) return JNI_ERR;
#ifdef AETHER_PACKAGE_ABI
    if (!register_package_abi(env)) return JNI_ERR;
#ifdef AETHER_PACKAGE_SETTINGS
    if (android::register_android_os_SELinux(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_net_LocalSocketImpl(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_content_res_ResourceTimer(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_com_android_internal_os_ClassLoaderFactory(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_database_CursorWindow(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_database_SQLiteConnection(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_database_SQLiteGlobal(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_database_SQLiteDebug(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_database_SQLiteRawStatement(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (!register_audio_capabilities(env)) return JNI_ERR;
    if (android::register_android_util_MemoryIntArray(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_server_am_CachedAppOptimizer(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_server_LightsService(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
#ifdef AETHER_HINT_MANAGER
    if (android::register_android_server_HintManagerService(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
#ifdef AETHER_VIBRATOR_MANAGER
    if (android::register_android_server_vibrator_VibratorManagerService(vm, env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_server_vibrator_VibratorController(vm, env) != 0 || env->ExceptionCheck()) return JNI_ERR;
#ifdef AETHER_SYSTEM_CLOCK
    if (android::register_com_android_server_SystemClockTime(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
#endif
#endif
#endif
    if (android::register_android_os_HwBinder(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_os_HwBlob(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_os_HwParcel(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_os_HwRemoteBinder(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_os_NativeHandle(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    if (android::register_android_os_HidlMemory(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
#endif
#endif
#endif
#endif
#endif
    return JNI_VERSION_1_4;
}
