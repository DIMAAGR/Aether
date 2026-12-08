// The session compositor supplies the logical display. No layer or pixel buffer
// is allocated in this profile. Layer creation reports its actual availability.
#include <android/log.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <sys/prctl.h>
#include <utils/RefBase.h>
#include <stdint.h>
#include <errno.h>

namespace {
struct Descriptor {
    uint8_t identity[16];
    uint32_t logical_id, width, height, density_dpi;
};
static_assert(sizeof(Descriptor) == 32);

bool display(JNIEnv* env, Descriptor* descriptor) {
    if (prctl(0x41454449, descriptor, sizeof(*descriptor), 0UL, 0UL) == 0) return true;
    jniThrowException(env, errno == EACCES ? "java/lang/SecurityException" :
                      "java/lang/IllegalStateException", "private display unavailable");
    return false;
}

jlong nativeCreate(JNIEnv* env, jclass, jobject, jstring, jint, jint, jint, jint, jlong, jobject) {
    jniThrowException(env, "android/view/Surface$OutOfResourcesException",
                      "session has no layer backend");
    return 0;
}

// SurfaceControl derives directly from RefBase. This JNI module owns the
// strong-reference cookie used by create/copy/read for Java handles. None of
// these entry points can publish a layer until a backend can allocate one.
using android::RefBase;
void release(RefBase* control) {
    control->decStrong(reinterpret_cast<void*>(nativeCreate));
}

jlong finalizer(JNIEnv*, jclass) {
    return reinterpret_cast<jlong>(&release);
}

jintArray compositionDataspaces(JNIEnv* env, jclass) {
    Descriptor current;
    if (!display(env, &current)) return nullptr;
    __android_log_print(ANDROID_LOG_INFO, "AetherDisplay",
                        "logical display %u %ux%u density=%u, no layer backend",
                        current.logical_id, current.width, current.height, current.density_dpi);
    // No compositor data spaces are advertised. Framework uses its own sRGB
    // fallback for color configuration; this does not allocate a surface.
    return env->NewIntArray(0);
}

#ifdef AETHER_COLOR_SPACE
jboolean bootModeSupport(JNIEnv* env, jclass) {
    Descriptor current;
    display(env, &current);
    return JNI_FALSE; // session configuration cannot select a persistent boot mode
}
#endif

jobject overlaySupport(JNIEnv* env, jclass) {
    Descriptor current;
    display(env, &current);
    return nullptr; // no overlay processor is attached
}
}

bool register_private_display(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"nativeGetNativeSurfaceControlFinalizer", "()J", reinterpret_cast<void*>(finalizer)},
        {"nativeCreate", "(Landroid/view/SurfaceSession;Ljava/lang/String;IIIIJLandroid/os/Parcel;)J",
         reinterpret_cast<void*>(nativeCreate)},
        {"nativeGetCompositionDataspaces", "()[I", reinterpret_cast<void*>(compositionDataspaces)},
#ifdef AETHER_COLOR_SPACE
        {"nativeGetBootDisplayModeSupport", "()Z", reinterpret_cast<void*>(bootModeSupport)},
#endif
        {"nativeGetOverlaySupport", "()Landroid/hardware/OverlayProperties;", reinterpret_cast<void*>(overlaySupport)},
    };
    return jniRegisterNativeMethods(env, "android/view/SurfaceControl", methods,
                                    sizeof(methods) / sizeof(methods[0])) == 0 && !env->ExceptionCheck();
}
