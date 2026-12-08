// FastDataOutput passes ART's nonmovable byte-array address and buffer extent.
// ART performs its own modified UTF-8 encoding (including supplementary chars).
// Copy to the caller through the supervised guest address space.
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <stdint.h>
#ifdef AETHER_USER_VERITY
#include <stdlib.h>
#endif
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
#ifdef AETHER_USER_VERITY
jstring decode(JNIEnv* env, jclass, jlong buffer, jint offset, jint count) {
    if (buffer <= 0 || offset < 0 || count < 0 || count > 1024 * 1024 ||
            uint64_t(buffer) > UINTPTR_MAX - uint32_t(offset)) {
        jniThrowException(env, "java/lang/IllegalArgumentException", "invalid string extent");
        return nullptr;
    }
    if (count == 0) return env->NewStringUTF("");
    char* bytes = static_cast<char*>(malloc(size_t(count) + 1));
    if (!bytes) {
        jniThrowException(env, "java/lang/OutOfMemoryError", "UTF buffer");
        return nullptr;
    }
    int status = prctl(0x41454355, bytes, uintptr_t(buffer) + uint32_t(offset), size_t(count), 1UL);
    jstring value = nullptr;
    if (status == 0) {
        bytes[count] = 0;
        value = env->NewStringUTF(bytes);
    } else {
        jniThrowException(env, "java/lang/IllegalArgumentException", "invalid guest UTF buffer");
    }
    free(bytes);
    return value;
}
#endif
}

bool register_charset(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"toModifiedUtf8Bytes", "(Ljava/lang/String;IJII)I", reinterpret_cast<void*>(encode)},
#ifdef AETHER_USER_VERITY
        {"fromModifiedUtf8Bytes", "(JII)Ljava/lang/String;", reinterpret_cast<void*>(decode)},
#endif
    };
    return jniRegisterNativeMethods(env, "android/util/CharsetUtils", methods, sizeof(methods)/sizeof(methods[0])) == 0 && !env->ExceptionCheck();
}
