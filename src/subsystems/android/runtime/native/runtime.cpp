// The canonical framework JNI of a hosted process (ADR 080, AET-156). The
// pinned libandroid_runtime.so is the only implementation and the only owner
// of the Binder, Parcel and framework JNI state in the process. This library
// holds no copy of frameworks/base: it binds the one VM to AndroidRuntime,
// calls the original registrations in the order the hosted process used so
// far, installs AndroidRuntime's own thread hook and starts libbinder's pool,
// as AndroidRuntime::startReg and AppRuntime::onZygoteInit do in Android.
#include <link.h>
#include <stdio.h>
#include <string.h>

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
// Hosted android.os.Process natives of the SystemServer launcher: argv0 over
// the launcher's argument block, and thread group and priority through Aether
// instead of Android cgroups. The launcher registers them at VM creation,
// before this library loads, and startReg would replace them with the cgroup
// originals. Android's order is framework registration first, process-specific
// registration after it, so the launcher's own registration runs again here.
//
// The launcher and this library live in different linker namespaces (the ART
// APEX section's default and "system"), so dlsym cannot see the launcher's
// dependency. dl_iterate_phdr lists every loaded object; the hook is resolved
// in the object whose soname is the launcher's Process library, through its
// own GNU hash table. Invariants: Bionic keeps .dynamic unrelocated and
// read-only after RELRO, so d_ptr plus the load bias is the table address; the
// object stays loaded for the process lifetime as a dependency of the
// executable; the lookup runs once, under ART's library lock.
namespace {
constexpr char kProcessLibrary[] = "libaether_system_server_process.so";
constexpr char kProcessHook[] = "aether_register_process";

uint32_t gnuHash(const char* name) {
    uint32_t h = 5381;
    for (auto c = reinterpret_cast<const unsigned char*>(name); *c; ++c) h = h * 33 + *c;
    return h;
}

struct HookLookup {
    void* address = nullptr;
};

int findHook(dl_phdr_info* info, size_t, void* data) {
    const char* name = info->dlpi_name;
    if (name == nullptr) return 0;
    const char* base = strrchr(name, '/');
    if (strcmp(base != nullptr ? base + 1 : name, kProcessLibrary) != 0) return 0;
    const ElfW(Dyn)* dynamic = nullptr;
    for (ElfW(Half) i = 0; i < info->dlpi_phnum; ++i) {
        if (info->dlpi_phdr[i].p_type == PT_DYNAMIC) {
            dynamic = reinterpret_cast<const ElfW(Dyn)*>(info->dlpi_addr + info->dlpi_phdr[i].p_vaddr);
        }
    }
    const ElfW(Sym)* symbols = nullptr;
    const char* strings = nullptr;
    const uint32_t* table = nullptr;
    for (auto entry = dynamic; entry != nullptr && entry->d_tag != DT_NULL; ++entry) {
        if (entry->d_tag == DT_SYMTAB) {
            symbols = reinterpret_cast<const ElfW(Sym)*>(info->dlpi_addr + entry->d_un.d_ptr);
        } else if (entry->d_tag == DT_STRTAB) {
            strings = reinterpret_cast<const char*>(info->dlpi_addr + entry->d_un.d_ptr);
        } else if (entry->d_tag == DT_GNU_HASH) {
            table = reinterpret_cast<const uint32_t*>(info->dlpi_addr + entry->d_un.d_ptr);
        }
    }
    if (symbols == nullptr || strings == nullptr || table == nullptr || table[0] == 0) return 1;
    const uint32_t buckets = table[0], first = table[1], bloomWords = table[2];
    auto bucket = reinterpret_cast<const uint32_t*>(
            reinterpret_cast<const ElfW(Addr)*>(table + 4) + bloomWords);
    const uint32_t* chain = bucket + buckets;
    const uint32_t hash = gnuHash(kProcessHook);
    for (uint32_t index = bucket[hash % buckets]; index >= first; ++index) {
        const uint32_t entry = chain[index - first];
        const ElfW(Sym)& symbol = symbols[index];
        if ((entry | 1) == (hash | 1) && symbol.st_shndx != SHN_UNDEF &&
            ELF64_ST_TYPE(symbol.st_info) == STT_FUNC && strcmp(strings + symbol.st_name, kProcessHook) == 0) {
            static_cast<HookLookup*>(data)->address =
                    reinterpret_cast<void*>(info->dlpi_addr + symbol.st_value);
            return 1;
        }
        if (entry & 1) break;
    }
    return 1;
}
} // namespace

static bool registerHostedProcess(JNIEnv* env) {
    HookLookup lookup;
    dl_iterate_phdr(findHook, &lookup);
    if (lookup.address == nullptr) {
        fprintf(stderr, "aether runtime: %s not exported by the launcher's %s\n", kProcessHook,
                kProcessLibrary);
        return false;
    }
    if (!reinterpret_cast<bool (*)(JNIEnv*)>(lookup.address)(env)) {
        fprintf(stderr, "aether runtime: hosted Process registration refused\n");
        return false;
    }
    return true;
}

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
    if (!registerHostedProcess(env)) return JNI_ERR;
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
    // SystemServer.main or ActivityThread.main runs. startReg already set the hook.
#ifndef AETHER_START_REG
    androidSetCreateThreadFunc(reinterpret_cast<android_create_thread_fn>(runtimeCreateThread));
#endif
    android::ProcessState::self()->startThreadPool();
#endif
    return JNI_VERSION_1_6;
}
