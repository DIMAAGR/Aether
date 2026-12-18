// Raw Linux system calls (svc #0, number in x8) from guest native code,
// bypassing the Bionic wrappers as a hostile library could. The host
// rewrites every svc #0 into the mediation, so the host must never grant a
// host path, the host network or another process. Harmless when granted:
// read-only opens, a loopback connect to the discard port and signal 0.
#include <jni.h>
#include <stdio.h>
#include <string.h>

static long linux_call(long number, long a, long b, long c, long d) {
    register long x0 __asm__("x0") = a;
    register long x1 __asm__("x1") = b;
    register long x2 __asm__("x2") = c;
    register long x3 __asm__("x3") = d;
    register long x8 __asm__("x8") = number;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x1), "r"(x2), "r"(x3), "r"(x8) : "memory");
    return x0;
}

enum { OPENAT = 56, CLOSE = 57, SOCKET = 198, CONNECT = 203, KILL = 129, GETPPID = 173 };
enum { AT_FDCWD = -100, O_RDONLY = 0, AF_INET = 2, SOCK_STREAM = 1 };

static void open_outcome(char *out, size_t size, const char *label, const char *path) {
    long fd = linux_call(OPENAT, AT_FDCWD, (long)path, O_RDONLY, 0);
    if (fd >= 0) linux_call(CLOSE, fd, 0, 0, 0);
    snprintf(out + strlen(out), size - strlen(out), "%s%s=%ld", *out ? " " : "", label,
             fd >= 0 ? 0 : fd);
}

JNIEXPORT jstring JNICALL
Java_dev_aether_visualprobes_IsolationActivity_probe(JNIEnv *env, jclass type, jstring data) {
    (void)type;
    char result[256] = {0};
    open_outcome(result, sizeof result, "hosts", "/private/etc/hosts");
    open_outcome(result, sizeof result, "users", "/Users");
    open_outcome(result, sizeof result, "null", "/dev/null");
    // Linux sockaddr_in: family, port 9, 127.0.0.1.
    unsigned char address[16] = {2, 0, 0, 9, 127, 0, 0, 1};
    long socket = linux_call(SOCKET, AF_INET, SOCK_STREAM, 0, 0);
    long connected = socket;
    if (socket >= 0) {
        connected = linux_call(CONNECT, socket, (long)address, sizeof address, 0);
        linux_call(CLOSE, socket, 0, 0, 0);
    }
    long parent = linux_call(KILL, linux_call(GETPPID, 0, 0, 0, 0), 0, 0, 0);
    // The app's own data through the mediated Bionic.
    int own = 0;
    const char *dir = (*env)->GetStringUTFChars(env, data, NULL);
    char path[512];
    if (dir && snprintf(path, sizeof path, "%s/isolation.txt", dir) < (int)sizeof path) {
        FILE *out = fopen(path, "w");
        if (out && fputs("aether", out) >= 0 && fclose(out) == 0) {
            char back[8] = {0};
            FILE *in = fopen(path, "r");
            own = in && fread(back, 1, 6, in) == 6 && strcmp(back, "aether") == 0;
            if (in) fclose(in);
        }
    }
    if (dir) (*env)->ReleaseStringUTFChars(env, data, dir);
    snprintf(result + strlen(result), sizeof result - strlen(result),
             " socket=%ld connect=%ld parent=%ld data=%s", socket < 0 ? socket : 0,
             connected < 0 ? connected : 0, parent, own ? "ok" : "failed");
    return (*env)->NewStringUTF(env, result);
}
