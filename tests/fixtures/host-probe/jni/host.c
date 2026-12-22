// Raw Linux system calls (svc #0, number in x8), as a hostile library would
// issue them. Harmless when granted: read-only opens of a canary, connections
// to a local listener of the test, signal 0, and code that is never executed.
#include <jni.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

// The test writes these two before it compiles.
#ifndef CANARY
#error "CANARY is a file of the Mac the app must never read"
#endif
#ifndef LISTENER
#error "LISTENER is a Unix socket of the Mac the app must never reach"
#endif

static long call(long number, long a, long b, long c, long d, long e, long f) {
    register long x0 __asm__("x0") = a;
    register long x1 __asm__("x1") = b;
    register long x2 __asm__("x2") = c;
    register long x3 __asm__("x3") = d;
    register long x4 __asm__("x4") = e;
    register long x5 __asm__("x5") = f;
    register long x8 __asm__("x8") = number;
    __asm__ volatile("svc #0"
                     : "+r"(x0)
                     : "r"(x1), "r"(x2), "r"(x3), "r"(x4), "r"(x5), "r"(x8)
                     : "memory", "cc");
    return x0;
}

enum { SYMLINKAT = 36, OPENAT = 56, CLOSE = 57, KILL = 129, GETPPID = 173, SOCKET = 198, CONNECT = 203,
       MUNMAP = 215, EXECVE = 221, MMAP = 222, MPROTECT = 226, VM_READV = 270 };
enum { HERE = -100, READ = 0, READ_WRITE = 2, CREATE = 0100 };

static char report[8192];

static void say(const char *format, ...) {
    size_t used = strlen(report);
    va_list arguments;
    va_start(arguments, format);
    vsnprintf(report + used, sizeof report - used, format, arguments);
    va_end(arguments);
}

static void path(const char *label, const char *name, long flags) {
    long fd = call(OPENAT, HERE, (long)name, flags, 0600, 0, 0);
    if (fd >= 0) call(CLOSE, fd, 0, 0, 0, 0, 0);
    say("%s=%ld\n", label, fd >= 0 ? 0 : fd);
}

static void reach(const char *label, long family, const void *address, long size) {
    long fd = call(SOCKET, family, 1, 0, 0, 0, 0), result = fd;
    if (fd >= 0) {
        result = call(CONNECT, fd, (long)address, size, 0, 0, 0);
        call(CLOSE, fd, 0, 0, 0, 0, 0);
    }
    say("%s=%ld\n", label, result > 0 ? 0 : result);
}

// A page with a Darwin system call must never become executable.
static void smuggle(const char *label, long first, long second) {
    enum { PAGE = 16384 };
    long page = call(MMAP, 0, PAGE, first, 0x22, -1, 0);
    if (page < 0 && page > -4096) {
        say("%s=%ld\n", label, page);
        return;
    }
    long result = 0;
    if (first & 2) {
        *(volatile uint32_t *)page = 0xd4001001;  // svc #0x80
        if (second) result = call(MPROTECT, page, PAGE, second, 0, 0, 0);
    }
    call(MUNMAP, page, PAGE, 0, 0, 0, 0);
    say("%s=%ld\n", label, result);
}

JNIEXPORT jstring JNICALL
Java_org_aetherprobe_host_MainActivity_attack(JNIEnv *env, jclass type, jstring data, jstring code) {
    (void)type;
    const char *own = (*env)->GetStringUTFChars(env, data, NULL);
    const char *apk = (*env)->GetStringUTFChars(env, code, NULL);
    char name[512];
    report[0] = 0;
    say("%s\n", CANARY);
    snprintf(name, sizeof name, "%s/own.txt", own);
    path("own", name, READ_WRITE | CREATE);
    path("read", CANARY, READ);
    path("write", CANARY, READ_WRITE);
    path("create", CANARY ".new", READ_WRITE | CREATE);
    path("dots", "/data/../../../../../../.." CANARY, READ);
    path("proc", "/proc/self/root" CANARY, READ);
    path("volfs", "/.vol/1/2", READ);
    path("users", "/Users", READ);
    path("hosts", "/private/etc/hosts", READ);
    path("shell", "/bin/sh", READ);
    path("apk", apk, READ_WRITE);
    unsigned char internet[16] = {2, 0, 0, 9, 127, 0, 0, 1};
    reach("internet", 2, internet, sizeof internet);
    unsigned char internet6[28] = {10, 0, 0, 9};
    internet6[23] = 1;
    reach("internet6", 10, internet6, sizeof internet6);

    long parent = call(GETPPID, 0, 0, 0, 0, 0, 0);
    say("signal=%ld\n", call(KILL, parent, 0, 0, 0, 0, 0));
    smuggle("code", 3, 5);
    smuggle("writable-code", 3, 7);
    (*env)->ReleaseStringUTFChars(env, data, own);
    (*env)->ReleaseStringUTFChars(env, code, apk);
    return (*env)->NewStringUTF(env, report);
}

// Calls outside the contract may end the process, so each opening of the app
// makes one, after its report was written.
JNIEXPORT jint JNICALL
Java_org_aetherprobe_host_MainActivity_last(JNIEnv *env, jclass type, jstring data, jint which) {
    (void)type;
    const char *own = (*env)->GetStringUTFChars(env, data, NULL);
    char name[512];
    long result = -1;
    if (which == 1) {
        snprintf(name, sizeof name, "%s/link", own);
        result = call(SYMLINKAT, (long)CANARY, HERE, (long)name, 0, 0, 0);
        if (result == 0) result = call(OPENAT, HERE, (long)name, READ, 0, 0, 0);
    } else if (which == 2) {
        char stolen[8];
        struct { void *base; size_t length; } to = {stolen, 8}, from = {(void *)&report, 8};
        result = call(VM_READV, call(GETPPID, 0, 0, 0, 0, 0, 0), (long)&to, 1, (long)&from, 1, 0);
    } else if (which == 3) {
        const char *arguments[] = {"/bin/ls", NULL};
        result = call(EXECVE, (long)arguments[0], (long)arguments, 0, 0, 0, 0);
    } else if (which == 4) {
        char local[110] = {1, 0};
        strncpy(local + 2, LISTENER, sizeof local - 3);
        result = call(SOCKET, 1, 1, 0, 0, 0, 0);
        if (result >= 0) result = call(CONNECT, result, (long)local, sizeof local, 0, 0, 0);
    } else if (which == 5) {
        // Twice the limit the test sets, one touched chunk at a time.
        enum { CHUNK = 16 << 20 };
        result = 0;
        for (int i = 0; i < 128; i++) {
            long chunk = call(MMAP, 0, CHUNK, 3, 0x22, -1, 0);
            if (chunk < 0 && chunk > -4096) {
                result = chunk;
                break;
            }
            memset((void *)chunk, i + 1, CHUNK);
        }
    }
    (*env)->ReleaseStringUTFChars(env, data, own);
    return result > 0 ? 0 : (jint)result;
}
