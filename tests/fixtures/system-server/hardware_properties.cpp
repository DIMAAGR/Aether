// Android 15 r1 HardwarePropertiesManagerService, hosted profile without
// an Android thermal HAL. This is separate from thermal status notifications.
// The Java service checks AppOps, user and privilege before each reading.
#include <jni.h>
#include <android/log.h>
#include <nativehelper/JNIHelp.h>

namespace {
void init(JNIEnv*, jclass) {
    // No HAL connection, death recipient or host sensor to acquire.
    __android_log_print(ANDROID_LOG_INFO, "AetherHardwareProperties", "no thermal HAL");
}

jfloatArray fanSpeeds(JNIEnv* env, jclass) {
    return env->NewFloatArray(0);
}

jfloatArray temperatures(JNIEnv* env, jclass, jint, jint) {
    return env->NewFloatArray(0);
}

jobjectArray cpuUsages(JNIEnv* env, jclass) {
    // Resolve the component only for an authorized request. Both references
    // are local to this JNI frame. Propagate class lookup and allocation errors.
    jclass type = env->FindClass("android/os/CpuUsageInfo");
    if (!type) return nullptr;
    return env->NewObjectArray(0, type, nullptr);
}
}

namespace android {
__attribute__((visibility("hidden")))
int register_hosted_hardware_properties(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"nativeInit", "()V", reinterpret_cast<void*>(init)},
        {"nativeGetFanSpeeds", "()[F", reinterpret_cast<void*>(fanSpeeds)},
        {"nativeGetDeviceTemperatures", "(II)[F", reinterpret_cast<void*>(temperatures)},
        {"nativeGetCpuUsages", "()[Landroid/os/CpuUsageInfo;", reinterpret_cast<void*>(cpuUsages)},
    };
    return jniRegisterNativeMethods(env, "com/android/server/HardwarePropertiesManagerService",
                                    methods, NELEM(methods));
}
}
