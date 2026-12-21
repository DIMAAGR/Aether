// Platform inputs for Android's LocalDisplayAdapter, scoped to the authenticated
// compositor port. The compositor owns the Binder token for this display.
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <mutex>
#include <sys/prctl.h>
#include <stdint.h>
#include <errno.h>

#ifdef AETHER_COMPOSITOR_TOKEN
#include <binder/IBinder.h>
extern int register_android_hardware_OverlayProperties(JNIEnv*);

namespace android {
// android-15.0.0_r1 ui/DisplayId.h: PhysicalDisplayId::fromPort(0) is
// one trivial uint64_t with value zero. Bind the exported static libgui
// method by its exact arm64 symbol without redeclaring the client class.
// The returned sp owns the Binder until Java has acquired its reference.
struct PortDisplayId { uint64_t value; };
sp<IBinder> physicalToken(PortDisplayId)
        asm("_ZN7android21SurfaceComposerClient23getPhysicalDisplayTokenENS_17PhysicalDisplayIdE");
jobject javaObjectForIBinder(JNIEnv*, const sp<IBinder>&);
}
#endif

namespace {
struct Descriptor {
    uint8_t identity[16];
    uint32_t logical_id, width, height, density_dpi;
};
static_assert(sizeof(Descriptor) == 32);
constexpr jlong port = 0; // PhysicalDisplayId::fromPort(0) in the guest namespace
std::mutex tokenMutex;
jweak tokenRef;

bool connected(JNIEnv* env, Descriptor& descriptor) {
    if (prctl(0x41454449, &descriptor, sizeof(descriptor), 0UL, 0UL) == 0) return true;
    if (errno != EACCES)
        jniThrowException(env, "java/lang/IllegalStateException", "display authority unavailable");
    return false;
}

jobject construct(JNIEnv* env, jclass type) {
    if (!type) return nullptr;
    jmethodID ctor = env->GetMethodID(type, "<init>", "()V");
    return ctor ? env->NewObject(type, ctor) : nullptr;
}

jlongArray ids(JNIEnv* env, jclass) {
    Descriptor descriptor;
    bool live = connected(env, descriptor);
    if (env->ExceptionCheck()) return nullptr;
    auto result = env->NewLongArray(live ? 1 : 0);
    if (live && result) env->SetLongArrayRegion(result, 0, 1, &port);
    return result;
}

jobject token(JNIEnv* env, jclass, jlong id) {
    Descriptor descriptor;
    if (id != port || !connected(env, descriptor)) return nullptr;
    std::lock_guard guard(tokenMutex);
    if (tokenRef) {
        auto existing = env->NewLocalRef(tokenRef);
        if (existing || env->ExceptionCheck()) return existing;
        env->DeleteWeakGlobalRef(tokenRef);
        tokenRef = nullptr;
    }
#ifdef AETHER_COMPOSITOR_TOKEN
    auto display = android::physicalToken({port});
    if (!display) return nullptr;
    auto object = android::javaObjectForIBinder(env, display);
#else
    auto object = construct(env, env->FindClass("android/os/Binder"));
#endif
    if (!object) return nullptr;
    tokenRef = env->NewWeakGlobalRef(object);
    return tokenRef ? object : nullptr;
}

bool owns(JNIEnv* env, jobject handle) {
    Descriptor descriptor;
    if (!handle || !connected(env, descriptor)) return false;
    std::lock_guard guard(tokenMutex);
    return tokenRef && env->IsSameObject(tokenRef, handle);
}

jobject staticInfo(JNIEnv* env, jclass, jlong id) {
    Descriptor d;
    if (id != port || !connected(env, d)) return nullptr;
    auto type = env->FindClass("android/view/SurfaceControl$StaticDisplayInfo");
    auto info = construct(env, type);
    if (!info) return nullptr;
    auto density = env->GetFieldID(type, "density", "F");
    if (!density) return nullptr;
    env->SetFloatField(info, density, d.density_dpi / 160.0f);
    auto internal = env->GetFieldID(type, "isInternal", "Z");
    if (!internal) return nullptr;
    env->SetBooleanField(info, internal, JNI_TRUE);
    return info; // secure=false, no product or protected buffer claims
}

bool intField(JNIEnv* env, jclass type, jobject object, const char* name, jint value) {
    auto field = env->GetFieldID(type, name, "I");
    if (field) env->SetIntField(object, field, value);
    return field && !env->ExceptionCheck();
}

bool floatField(JNIEnv* env, jclass type, jobject object, const char* name, jfloat value) {
    auto field = env->GetFieldID(type, name, "F");
    if (field) env->SetFloatField(object, field, value);
    return field && !env->ExceptionCheck();
}

bool objectField(JNIEnv* env, jclass type, jobject object, const char* name, const char* signature,
                 jobject value) {
    if (env->ExceptionCheck()) return false;
    auto field = env->GetFieldID(type, name, signature);
    if (field) env->SetObjectField(object, field, value);
    return field && !env->ExceptionCheck();
}

jobject dynamicInfo(JNIEnv* env, jclass, jlong id) {
    Descriptor d;
    if (id != port || !connected(env, d)) return nullptr;
#ifdef AETHER_HEADLESS_VSYNC
    const int hz = prctl(0x41454452, 0UL, 0UL, 0UL, 0UL);
    if (hz <= 0) {
        jniThrowRuntimeException(env, "private display refresh rate unavailable");
        return nullptr;
    }
#endif
    auto modeClass = env->FindClass("android/view/SurfaceControl$DisplayMode");
    auto mode = construct(env, modeClass);
    if (!mode || !intField(env, modeClass, mode, "width", d.width) ||
        !intField(env, modeClass, mode, "height", d.height) ||
        !floatField(env, modeClass, mode, "xDpi", d.density_dpi) ||
        !floatField(env, modeClass, mode, "yDpi", d.density_dpi) ||
#ifdef AETHER_HEADLESS_VSYNC
        !floatField(env, modeClass, mode, "peakRefreshRate", hz) ||
        !floatField(env, modeClass, mode, "vsyncRate", hz) ||
#endif
        !objectField(env, modeClass, mode, "supportedHdrTypes", "[I", env->NewIntArray(0)))
        return nullptr;
    // The logical rate drives the session clock. The mode has no panel or
    // presentation capability.
    auto modes = env->NewObjectArray(1, modeClass, mode);
    if (!modes) return nullptr;
    auto type = env->FindClass("android/view/SurfaceControl$DynamicDisplayInfo");
    auto info = construct(env, type);
    if (!info || !objectField(env, type, info, "supportedDisplayModes",
                              "[Landroid/view/SurfaceControl$DisplayMode;", modes)) return nullptr;
    auto nativeColor = env->NewIntArray(1); // Android COLOR_MODE_DEFAULT (0)
    if (!nativeColor || !objectField(env, type, info, "supportedColorModes", "[I", nativeColor) ||
        !intField(env, type, info, "preferredBootDisplayMode", -1)) return nullptr;
    return info;
}

jobject desired(JNIEnv* env, jclass, jobject handle) {
    if (!owns(env, handle)) return nullptr;
    return construct(env, env->FindClass("android/view/SurfaceControl$DesiredDisplayModeSpecs"));
}

jboolean brightness(JNIEnv* env, jclass, jobject handle) {
    owns(env, handle);
    return JNI_FALSE; // no backlight
}
}

#ifdef AETHER_COMPOSITOR_TOKEN
// Android 15 gui.OverlayProperties: size, empty combinations, no mixed
// color spaces. Let the platform CREATOR and native allocation registry
// own the object and its destruction, including parcel round trips.
static jobject overlays(JNIEnv* env, jclass) {
    Descriptor descriptor;
    if (!connected(env, descriptor)) return nullptr;
    jclass parcel = env->FindClass("android/os/Parcel");
    if (!parcel) return nullptr;
    auto obtain = env->GetStaticMethodID(parcel, "obtain", "()Landroid/os/Parcel;");
    if (!obtain) return nullptr;
    auto write = env->GetMethodID(parcel, "writeInt", "(I)V");
    if (!write) return nullptr;
    auto seek = env->GetMethodID(parcel, "setDataPosition", "(I)V");
    if (!seek) return nullptr;
    auto recycle = env->GetMethodID(parcel, "recycle", "()V");
    if (!recycle) return nullptr;
    jclass type = env->FindClass("android/hardware/OverlayProperties");
    if (!type) return nullptr;
    auto field = env->GetStaticFieldID(type, "CREATOR", "Landroid/os/Parcelable$Creator;");
    if (!field) return nullptr;
    jobject creator = env->GetStaticObjectField(type, field);
    if (!creator) return nullptr;
    jclass cls = env->GetObjectClass(creator);
    if (!cls) return nullptr;
    auto read = env->GetMethodID(cls, "createFromParcel", "(Landroid/os/Parcel;)Ljava/lang/Object;");
    if (!read) return nullptr;
    jobject data = env->CallStaticObjectMethod(parcel, obtain);
    if (!data || env->ExceptionCheck()) return nullptr;
    const jint words[] = {1, 12, 0, 0};
    for (auto word : words) {
        env->CallVoidMethod(data, write, word);
        if (env->ExceptionCheck()) return nullptr;
    }
    env->CallVoidMethod(data, seek, 0);
    if (env->ExceptionCheck()) return nullptr;
    jobject result = env->CallObjectMethod(creator, read, data);
    if (env->ExceptionCheck()) return nullptr;
    env->CallVoidMethod(data, recycle);
    return result;
}
#endif

#ifdef AETHER_SDR_OUTPUT
// DisplayControl asks about the output pipeline, without a display token.
// This compositor presents SDR only and has no HDR conversion engine.
static jboolean hdrOutputConversionSupport(JNIEnv*, jclass) {
    return JNI_FALSE;
}
#endif

bool register_display_device(JNIEnv* env) {
#if defined(AETHER_COMPOSITOR_TOKEN) && !defined(AETHER_CANONICAL_RUNTIME)
    if (register_android_hardware_OverlayProperties(env) != 0 || env->ExceptionCheck()) return false;
#endif
    const JNINativeMethod control[] = {
#ifdef AETHER_SDR_OUTPUT
        {"nativeGetHdrOutputConversionSupport", "()Z", reinterpret_cast<void*>(hdrOutputConversionSupport)},
#endif
        {"nativeGetPhysicalDisplayIds", "()[J", reinterpret_cast<void*>(ids)},
        {"nativeGetPhysicalDisplayToken", "(J)Landroid/os/IBinder;", reinterpret_cast<void*>(token)},
    };
    const JNINativeMethod surface[] = {
#ifdef AETHER_COMPOSITOR_TOKEN
        {"nativeGetOverlaySupport", "()Landroid/hardware/OverlayProperties;", reinterpret_cast<void*>(overlays)},
#endif
        {"nativeGetStaticDisplayInfo", "(J)Landroid/view/SurfaceControl$StaticDisplayInfo;", reinterpret_cast<void*>(staticInfo)},
        {"nativeGetDynamicDisplayInfo", "(J)Landroid/view/SurfaceControl$DynamicDisplayInfo;", reinterpret_cast<void*>(dynamicInfo)},
        {"nativeGetDesiredDisplayModeSpecs", "(Landroid/os/IBinder;)Landroid/view/SurfaceControl$DesiredDisplayModeSpecs;", reinterpret_cast<void*>(desired)},
        {"nativeGetDisplayBrightnessSupport", "(Landroid/os/IBinder;)Z", reinterpret_cast<void*>(brightness)},
    };
    return jniRegisterNativeMethods(env, "com/android/server/display/DisplayControl", control, sizeof(control) / sizeof(control[0])) == 0 &&
           jniRegisterNativeMethods(env, "android/view/SurfaceControl", surface, sizeof(surface) / sizeof(surface[0])) == 0 && !env->ExceptionCheck();
}
