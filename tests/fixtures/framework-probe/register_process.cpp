#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <string>
#include <utils/Unicode.h>

#include "jni_wrappers.h"

namespace {
char* arguments = nullptr;
size_t argumentsSize = 0;

// Adapted from app_process's computeArgBlockSize. The Aether initial stack
// places the arguments contiguously ahead of the environment. Check that
// contract before the process-name JNI can rewrite the argument block.
bool initializeArguments(int argc, char* const argv[]) {
    if (argc < 1 || argv == nullptr || argv[0] == nullptr) {
        return false;
    }
    uintptr_t start = reinterpret_cast<uintptr_t>(argv[0]);
    uintptr_t end = start;
    for (int i = 0; i < argc; ++i) {
        if (reinterpret_cast<uintptr_t>(argv[i]) != end) {
            return false;
        }
        end += strlen(argv[i]) + 1;
    }
    arguments = argv[0];
    argumentsSize = end - start;
    return true;
}

// AndroidRuntime::setArgv0 over the argument block owned by this launcher.
void setArgv0(const char* name) {
    size_t length = strlen(name);
    pthread_setname_np(pthread_self(), length < 15 ? name : name + length - 15);
    memset(arguments, 0, argumentsSize);
    strlcpy(arguments, name, argumentsSize);
    setprogname(arguments);
}

// android_util_Process.cpp preserves null rejection and the UTF-16 conversion.
void setArgV0Native(JNIEnv* env, jclass, jstring name) {
    if (name == nullptr) {
        jniThrowNullPointerException(env, nullptr);
        return;
    }
    const jchar* text = env->GetStringCritical(name, nullptr);
    if (text == nullptr) {
        return;
    }
    const auto* utf16 = reinterpret_cast<const char16_t*>(text);
    const size_t count = env->GetStringLength(name);
    const ssize_t bytes = utf16_to_utf8_length(utf16, count);
    std::string utf8;
    if (bytes > 0) {
        utf8.resize(bytes + 1);
        utf16_to_utf8(utf16, count, utf8.data(), utf8.size());
    }
    env->ReleaseStringCritical(name, text);
    if (!utf8.empty() && utf8.front() != '\0') {
        setArgv0(utf8.data());
    }
}
}

extern "C" __attribute__((visibility("default"))) bool aether_capture_launch_arguments(
        int argc, char* const argv[]) {
    return initializeArguments(argc, argv);
}

extern "C" __attribute__((visibility("default"))) bool aether_register_process(JNIEnv* env) {
    if (arguments == nullptr || env == nullptr) {
        return false;
    }
    static const JNINativeMethod methods[] = {
        {"setArgV0Native", "(Ljava/lang/String;)V", reinterpret_cast<void*>(setArgV0Native)},
    };
    return android::RegisterMethodsOrDie(env, "android/os/Process", methods, 1) == 0
            && !env->ExceptionCheck();
}
