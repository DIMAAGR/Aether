#pragma once
#include <jni.h>
#include <stdio.h>
#include <string.h>

// Only the pinned canonical SystemServer launcher calls this before its
// ordinary aether_register_process. The Java boot caller stays in the same
// class loader used by the original System.load, and no library path is
// taken from the command line.
static bool aetherLoadCanonicalRuntime(JNIEnv* env, int argc, char** argv) {
    if ((argc != 4 && argc != 5) ||
        (strcmp(argv[0], "FrameworkProbe") != 0 && strcmp(argv[0], "HeadlessServer") != 0) ||
        (strcmp(argv[1], "server-bootstrap-canonical") != 0 &&
         strcmp(argv[1], "server-rule-updates-canonical") != 0) ||
        strcmp(argv[2], "/system/lib64/libaether_framework_binder.so") != 0) {
        fprintf(stderr, "aether: invalid canonical SystemServer launch\n");
        return false;
    }
    jclass boot = env->FindClass("FrameworkProbe");
    if (boot == nullptr) return false;
    jmethodID load = env->GetStaticMethodID(boot, "loadCanonicalRuntime", "()V");
    if (load != nullptr) env->CallStaticVoidMethod(boot, load);
    env->DeleteLocalRef(boot);
    if (load == nullptr || env->ExceptionCheck()) {
        fprintf(stderr, "aether: canonical runtime preflight failed\n");
        return false;
    }
    return true;
}
