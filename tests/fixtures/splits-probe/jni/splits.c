#include <jni.h>

JNIEXPORT jint JNICALL Java_org_example_splits_SplitsActivity_answer(JNIEnv *env, jclass type) {
    (void)env;
    (void)type;
    return 42;
}
