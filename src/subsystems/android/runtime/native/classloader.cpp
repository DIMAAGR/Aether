// com.android.internal.os.ClassLoaderFactory natives from the pinned
// libandroid_runtime.so (ADR 080). Needed before SystemServer or the app
// loads its own JNI libraries.
#include <iterator>

#include "vm.h"

namespace android {
int register_com_android_internal_os_ClassLoaderFactory(JNIEnv*);
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = aether::bindProcessVm(vm);
    const aether::Register registrations[] = {
        android::register_com_android_internal_os_ClassLoaderFactory,
    };
    return env && aether::registerAll(env, std::begin(registrations), std::end(registrations))
            ? JNI_VERSION_1_6
            : JNI_ERR;
}
