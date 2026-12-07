#include <jni.h>
#include <stdio.h>

#include "MemoryPolicy.h"
#include "Properties.h"

namespace android::uirenderer {
#include "hwui-policy-state.inc"
}

namespace {
using android::uirenderer::Properties;
#include "hwui-policy-setter.inc"
}

int main() {
    using namespace android::uirenderer;
    const auto& original = loadMemoryPolicy();
    android_view_ThreadedRenderer_setIsSystemOrPersistent(nullptr, nullptr, JNI_TRUE);
    const auto& persistent = loadMemoryPolicy();
    if (&original == &persistent || persistent.contextTimeout != 10_s ||
        persistent.minimumResourceRetention != 1_s ||
        persistent.maximumResourceRetention != 10_s || persistent.purgeScratchOnly ||
        !persistent.useAlternativeUiHidden) {
        return 1;
    }
    android_view_ThreadedRenderer_setIsSystemOrPersistent(nullptr, nullptr, JNI_FALSE);
    if (&loadMemoryPolicy() != &original) {
        return 2;
    }
    puts("hwui-policy: persistent retention and reversible process policy");
    return 0;
}
