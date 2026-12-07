#include <android/binder_ibinder.h>
#include <jni.h>

// Platform API on the pinned Android 15 reference, outside the public NDK
// service-manager headers. The weak import lets an unavailable API fail visibly.
extern AIBinder *AServiceManager_checkService(const char *instance) __attribute__((weak));

JNIEXPORT jint JNICALL Java_BinderProbe_checkServices(JNIEnv *env, jclass owner) {
    (void)env;
    (void)owner;
    if (!AServiceManager_checkService) return 1;
    AIBinder *activity = AServiceManager_checkService("activity");
    if (!activity) return 2;
    binder_status_t status = AIBinder_ping(activity);
    AIBinder_decStrong(activity);
    if (status != STATUS_OK) return 3;
    AIBinder *absent = AServiceManager_checkService("dev.aether.fixture.no-such-service");
    if (absent) {
        AIBinder_decStrong(absent);
        return 4;
    }
    return 0;
}
