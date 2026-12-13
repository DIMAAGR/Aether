#include <initializer_list>
#include <jni.h>

namespace android {
int register_com_android_server_ServiceManagerWrapper(JNIEnv*);
int register_android_server_net_NetworkStatsFactory(JNIEnv*);
int register_android_server_net_NetworkStatsService(JNIEnv*);
}

// This module has no CLAT or TestNetworkService implementation. Do not
// advertise either capability or call any of their privileged entry points.
extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    for (auto bind : {android::register_com_android_server_ServiceManagerWrapper,
                      android::register_android_server_net_NetworkStatsFactory,
                      android::register_android_server_net_NetworkStatsService}) {
        if (bind(env) != 0 || env->ExceptionCheck()) return JNI_ERR;
    }
    return JNI_VERSION_1_6;
}
