// android.os.MessageQueue natives from the pinned libandroid_runtime.so
// (ADR 080). The receiver and the queue share its field IDs.
#include <iterator>

#include "vm.h"

namespace android {
int register_android_os_MessageQueue(JNIEnv*);
}

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
    JNIEnv* env = aether::bindProcessVm(vm);
    const aether::Register registrations[] = {android::register_android_os_MessageQueue};
    return env && aether::registerAll(env, std::begin(registrations), std::end(registrations))
            ? JNI_VERSION_1_6
            : JNI_ERR;
}
