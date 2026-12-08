// FastDataOutput passes ART's nonmovable byte-array address and buffer extent.
// ART performs its own modified UTF-8 encoding (including supplementary chars).
// Copy to the caller through the supervised guest address space.
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <stdint.h>
#include <sys/prctl.h>

namespace {
jint encode(JNIEnv* env, jclass, jstring text, jint chars, jlong buffer, jint offset, jint capacity) {
    if (!text) {
        jniThrowNullPointerException(env, "text");
        return 0;
    }
    if (chars != env->GetStringLength(text)) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "invalid string length");
        return 0;
    }
    jint bytes = env->GetStringUTFLength(text);
    if (bytes < 0) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "encoded length overflow");
        return 0;
    }
    if (offset < 0 || offset >= capacity || bytes >= capacity - offset) return -bytes;
    if (buffer <= 0 || uint64_t(buffer) > UINTPTR_MAX - uint32_t(offset)) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "invalid array address");
        return 0;
    }
    const char* encoded = env->GetStringUTFChars(text, nullptr);
    if (!encoded) return 0;
    const int result = prctl(0x41454355, uintptr_t(buffer) + uint32_t(offset),
                             encoded, size_t(bytes) + 1, 0UL);
    env->ReleaseStringUTFChars(text, encoded);
    if (result != 0) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "invalid guest UTF buffer");
        return 0;
    }
    return bytes;
}
}

bool register_charset(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"toModifiedUtf8Bytes", "(Ljava/lang/String;IJII)I", reinterpret_cast<void*>(encode)},
    };
    return jniRegisterNativeMethods(env, "android/util/CharsetUtils", methods, 1) == 0 && !env->ExceptionCheck();
}
