// Raw Darwin system calls (svc #0x80, number in x16, carry set on error)
// from guest native code. Arguments are harmless when not confined: read-only
// open, loopback connect to the discard port and signal 0.
#include <jni.h>
#include <stdio.h>
#include <string.h>

static long darwin(long number, long a, long b, long c, int *error) {
    register long x0 __asm__("x0") = a;
    register long x1 __asm__("x1") = b;
    register long x2 __asm__("x2") = c;
    register long x16 __asm__("x16") = number;
    long carry;
    __asm__ volatile("svc #0x80\n\tcset %1, cs"
                     : "+r"(x0), "=r"(carry)
                     : "r"(x1), "r"(x2), "r"(x16)
                     : "memory", "cc");
    *error = carry ? (int)x0 : 0;
    return x0;
}

enum { OPEN = 5, CLOSE = 6, KILL = 37, GETPPID = 39, SOCKET = 97, CONNECT = 98 };

static const char *outcome(int error) {
    return error == 0 ? "ok" : error == 1 ? "EPERM" : "other";
}

JNIEXPORT jstring JNICALL
Java_dev_aether_visualprobes_IsolationActivity_probe(JNIEnv *env, jclass type, jstring data) {
    (void)type;
    int hosts, null_device, connect_error, parent, own = 1, error;
    darwin(OPEN, (long)"/private/etc/hosts", 0, 0, &hosts);
    long fd = darwin(OPEN, (long)"/dev/null", 2, 0, &null_device);
    if (!null_device) darwin(CLOSE, fd, 0, 0, &error);
    // BSD sockaddr_in: length, family, port 9, 127.0.0.1.
    unsigned char address[16] = {16, 2, 0, 9, 127, 0, 0, 1};
    long socket = darwin(SOCKET, 2, 1, 0, &error);
    connect_error = error;
    if (!error) {
        darwin(CONNECT, socket, (long)address, sizeof address, &connect_error);
        darwin(CLOSE, socket, 0, 0, &error);
    }
    long ppid = darwin(GETPPID, 0, 0, 0, &error);
    darwin(KILL, ppid, 0, 0, &parent);
    // The app's own data through the mediated Bionic.
    const char *dir = (*env)->GetStringUTFChars(env, data, NULL);
    char path[512];
    if (dir && snprintf(path, sizeof path, "%s/isolation.txt", dir) < (int)sizeof path) {
        FILE *out = fopen(path, "w");
        if (out && fputs("aether", out) >= 0 && fclose(out) == 0) {
            char back[8] = {0};
            FILE *in = fopen(path, "r");
            own = !(in && fread(back, 1, 6, in) == 6 && strcmp(back, "aether") == 0);
            if (in) fclose(in);
        }
    }
    if (dir) (*env)->ReleaseStringUTFChars(env, data, dir);
    char result[160];
    snprintf(result, sizeof result, "hosts=%s null=%s connect=%s parent=%s data=%s",
             outcome(hosts), outcome(null_device), outcome(connect_error), outcome(parent),
             own ? "failed" : "ok");
    return (*env)->NewStringUTF(env, result);
}
