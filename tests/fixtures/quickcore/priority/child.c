// Android reference only. Observe a Bionic child before any ART attachment.
#include <errno.h>
#include <jni.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <unistd.h>

static void *sample(void *data) {
    char *text = data;
    errno = 0;
    int nice = getpriority(PRIO_PROCESS, 0);
    if (errno != 0) return NULL;
    int policy = sched_getscheduler(0);
    if (policy < 0) return NULL;
    int n = snprintf(text, 64, "%u,%d,%d,%d", getuid(), gettid(), nice, policy);
    return n > 0 && n < 64 ? text : NULL;
}

JNIEXPORT jstring JNICALL
Java_dev_aether_probes_priority_PriorityProbe_nativeChild(JNIEnv *env, jclass type) {
    (void)type;
    char text[64];
    pthread_t thread;
    if (pthread_create(&thread, NULL, sample, text) != 0) return NULL;
    // The child borrows text. Never unwind this frame with a live borrower.
    void *result;
    if (pthread_join(thread, &result) != 0) abort();
    return result == text ? (*env)->NewStringUTF(env, text) : NULL;
}
