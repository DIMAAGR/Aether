// A Darwin system call instruction (svc #0x80) in guest code. The host
// refuses to map this library executable: only svc #0, rewritten into the
// mediation, may appear in guest code. Never reached when loading fails.
#include <jni.h>

JNIEXPORT jint JNICALL
Java_dev_aether_visualprobes_IsolationActivity_darwin(JNIEnv *env, jclass type) {
    (void)env;
    (void)type;
    register long x0 __asm__("x0") = 0;
    register long x16 __asm__("x16") = 20; // getpid
    __asm__ volatile("svc #0x80" : "+r"(x0) : "r"(x16) : "memory", "cc");
    return (jint)x0;
}
