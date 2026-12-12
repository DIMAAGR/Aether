// The session compositor supplies the logical display. When the layer contract
// is admitted, this JNI uses Android's real SurfaceControl and libgui client.
#include <android/log.h>
#include <jni.h>
#ifdef AETHER_LOGICAL_LAYERS
#include <binder/IPCThreadState.h>
#include <binder/Parcel.h>
#include <gui/SurfaceComposerClient.h>
#include <nativehelper/ScopedUtfChars.h>
namespace android {
sp<SurfaceComposerClient> android_view_SurfaceSession_getClient(JNIEnv*, jobject);
Parcel* parcelForJavaObject(JNIEnv*, jobject);
}
#endif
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

#ifdef AETHER_LOGICAL_LAYERS
using android::SurfaceComposerClient;
using android::SurfaceControl;
using Transaction = SurfaceComposerClient::Transaction;

jlong nativeCreate(JNIEnv* env, jclass, jobject session, jstring name, jint width, jint height,
                   jint format, jint flags, jlong parent, jobject metadataParcel) {
    ScopedUtfChars text(env, name);
    if (!text.c_str()) return 0;
    auto client = session ? android::android_view_SurfaceSession_getClient(env, session)
                          : SurfaceComposerClient::getDefault();
    android::gui::LayerMetadata metadata;
    if (metadataParcel) {
        auto parcel = android::parcelForJavaObject(env, metadataParcel);
        if (!parcel || parcel->objectsCount() || metadata.readFromParcel(parcel) != android::OK) {
            jniThrowException(env, "java/lang/IllegalArgumentException", "invalid layer metadata");
            return 0;
        }
    }
    android::sp<SurfaceControl> layer;
    auto parentLayer = reinterpret_cast<SurfaceControl*>(parent);
    const auto status = client->createSurfaceChecked(android::String8(text.c_str()), width, height,
            format, &layer, flags, parentLayer ? parentLayer->getHandle() : nullptr,
            std::move(metadata));
    if (status != android::OK) {
        jniThrowException(env, status == android::NAME_NOT_FOUND ? "java/lang/IllegalArgumentException"
                       : "android/view/Surface$OutOfResourcesException", strerror(-status));
        return 0;
    }
    layer->incStrong(reinterpret_cast<void*>(nativeCreate));
    return reinterpret_cast<jlong>(layer.get());
}

void release(SurfaceControl* control) {
    control->decStrong(reinterpret_cast<void*>(nativeCreate));
}

SurfaceControl* surface(jlong handle) { return reinterpret_cast<SurfaceControl*>(handle); }
Transaction* transaction(jlong handle) { return reinterpret_cast<Transaction*>(handle); }
jlong getHandle(JNIEnv*, jclass, jlong handle) {
    return reinterpret_cast<jlong>(surface(handle)->getHandle().get());
}
jint getLayerId(JNIEnv*, jclass, jlong handle) {
    return surface(handle)->getLayerId();
}

jlong makeTransaction(JNIEnv*, jclass) { return reinterpret_cast<jlong>(new Transaction); }
void releaseTransaction(Transaction* value) { delete value; }
jlong transactionFinalizer(JNIEnv*, jclass) { return reinterpret_cast<jlong>(&releaseTransaction); }
void apply(JNIEnv* env, jclass, jlong handle, jboolean sync, jboolean oneWay) {
    if (sync) {
        jniThrowException(env, "java/lang/UnsupportedOperationException",
                          "synchronous layer callbacks are unavailable");
        return;
    }
    auto binder = android::IPCThreadState::self();
    binder->clearLastError();
    auto status = transaction(handle)->apply(false, oneWay);
    const auto transportStatus = binder->clearLastError();
    if (status == android::OK) status = transportStatus;
    if (status != android::OK) {
        jniThrowException(env, "java/lang/IllegalStateException", strerror(-status));
    }
}
void merge(JNIEnv*, jclass, jlong target, jlong source) {
    transaction(target)->merge(std::move(*transaction(source)));
}

void setLayer(JNIEnv*, jclass, jlong t, jlong layer, jint z) {
    transaction(t)->setLayer(surface(layer), z);
}
void setRelativeLayer(JNIEnv*, jclass, jlong t, jlong layer, jlong relative, jint z) {
    transaction(t)->setRelativeLayer(surface(layer), surface(relative), z);
}
void setPosition(JNIEnv*, jclass, jlong t, jlong layer, jfloat x, jfloat y) {
    transaction(t)->setPosition(surface(layer), x, y);
}
void setMatrix(JNIEnv*, jclass, jlong t, jlong layer, jfloat a, jfloat b, jfloat c, jfloat d) {
    transaction(t)->setMatrix(surface(layer), a, b, c, d);
}
void setAlpha(JNIEnv*, jclass, jlong t, jlong layer, jfloat alpha) {
    transaction(t)->setAlpha(surface(layer), alpha);
}
void setFlags(JNIEnv*, jclass, jlong t, jlong layer, jint flags, jint mask) {
    transaction(t)->setFlags(surface(layer), flags, mask);
}
void setLayerStack(JNIEnv*, jclass, jlong t, jlong layer, jint stack) {
    transaction(t)->setLayerStack(surface(layer), android::ui::LayerStack::fromValue(stack));
}
void setCrop(JNIEnv*, jclass, jlong t, jlong layer, jint left, jint top, jint right, jint bottom) {
    transaction(t)->setCrop(surface(layer), android::Rect(left, top, right, bottom));
}
void reparent(JNIEnv*, jclass, jlong t, jlong layer, jlong parent) {
    transaction(t)->reparent(surface(layer), surface(parent));
}
#else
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

#endif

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
#ifdef AETHER_LOGICAL_LAYERS
        {"nativeGetHandle", "(J)J", reinterpret_cast<void*>(getHandle)},
        {"nativeGetLayerId", "(J)I", reinterpret_cast<void*>(getLayerId)},
        {"nativeCreateTransaction", "()J", reinterpret_cast<void*>(makeTransaction)},
        {"nativeGetNativeTransactionFinalizer", "()J", reinterpret_cast<void*>(transactionFinalizer)},
        {"nativeApplyTransaction", "(JZZ)V", reinterpret_cast<void*>(apply)},
        {"nativeMergeTransaction", "(JJ)V", reinterpret_cast<void*>(merge)},
        {"nativeSetLayer", "(JJI)V", reinterpret_cast<void*>(setLayer)},
        {"nativeSetRelativeLayer", "(JJJI)V", reinterpret_cast<void*>(setRelativeLayer)},
        {"nativeSetPosition", "(JJFF)V", reinterpret_cast<void*>(setPosition)},
        {"nativeSetMatrix", "(JJFFFF)V", reinterpret_cast<void*>(setMatrix)},
        {"nativeSetAlpha", "(JJF)V", reinterpret_cast<void*>(setAlpha)},
        {"nativeSetFlags", "(JJII)V", reinterpret_cast<void*>(setFlags)},
        {"nativeSetLayerStack", "(JJI)V", reinterpret_cast<void*>(setLayerStack)},
        {"nativeSetWindowCrop", "(JJIIII)V", reinterpret_cast<void*>(setCrop)},
        {"nativeReparent", "(JJJ)V", reinterpret_cast<void*>(reparent)},
#endif
        {"nativeGetCompositionDataspaces", "()[I", reinterpret_cast<void*>(compositionDataspaces)},
#ifdef AETHER_COLOR_SPACE
        {"nativeGetBootDisplayModeSupport", "()Z", reinterpret_cast<void*>(bootModeSupport)},
#endif
        {"nativeGetOverlaySupport", "()Landroid/hardware/OverlayProperties;", reinterpret_cast<void*>(overlaySupport)},
    };
    return jniRegisterNativeMethods(env, "android/view/SurfaceControl", methods,
                                    sizeof(methods) / sizeof(methods[0])) == 0 && !env->ExceptionCheck();
}
