#include <jni.h>
#include <nativehelper/JNIHelp.h>

#include "Properties.h"

namespace android::uirenderer {
#include "hwui-policy-state.inc"
}

namespace {
using android::uirenderer::Properties;
#include "hwui-policy-setter.inc"
}

bool register_hwui_policy(JNIEnv* env) {
    const JNINativeMethod methods[] = {
        {"nSetIsSystemOrPersistent", "(Z)V", reinterpret_cast<void*>(
                android_view_ThreadedRenderer_setIsSystemOrPersistent)},
    };
    return jniRegisterNativeMethods(env, "android/graphics/HardwareRenderer", methods, 1) == 0 &&
            !env->ExceptionCheck();
}
