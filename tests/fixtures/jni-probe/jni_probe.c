#include <jni.h>
#include <stddef.h>

// The fixture runs these methods on its sole Java thread.
static jobject retained;

JNIEXPORT jint JNICALL Java_JniProbe_roundTrip(JNIEnv *env, jclass owner,
                                               jint value, jobject token) {
    jobject local = (*env)->NewLocalRef(env, token);
    if (!local) return 0;
    jboolean same = (*env)->IsSameObject(env, local, token);
    retained = same ? (*env)->NewGlobalRef(env, local) : NULL;
    (*env)->DeleteLocalRef(env, local);
    if (!retained) return 0;

    jmethodID callback = (*env)->GetStaticMethodID(env, owner, "callback", "(I)I");
    if (!callback) return 0;
    jvalue args[] = {{.i = value}};
    return (*env)->CallStaticIntMethodA(env, owner, callback, args);
}

JNIEXPORT jboolean JNICALL Java_JniProbe_release(JNIEnv *env, jclass owner, jobject token) {
    (void)owner;
    if (!retained || !(*env)->IsSameObject(env, retained, token)) return JNI_FALSE;
    (*env)->DeleteGlobalRef(env, retained);
    retained = NULL;
    return JNI_TRUE;
}
