#define LOG_TAG "BatteryStatsService"
#include <android-base/thread_annotations.h>
#include <android/hardware/power/stats/1.0/IPowerStats.h>
#include <climits>
#include <functional>
#include <log/log.h>
#include <mutex>
#include <nativehelper/JNIHelp.h>
#include <unordered_map>

namespace android {
using hardware::Return;
using hardware::power::stats::V1_0::IPowerStats;
static void getRailEnergyPowerStats(JNIEnv*, jobject, jobject);
#ifdef AETHER_NO_SUSPEND_EVENTS
// WakeupReasonThread treats a negative read as end of input. Zero would
// report an "unknown" wakeup and immediately request another one.
static jint nativeWaitWakeup(JNIEnv* env, jclass, jobject buffer) {
    if (buffer == nullptr) {
        jniThrowException(env, "java/lang/NullPointerException", "null argument");
        return -1;
    }
    ALOGI("Ending wakeup reason collection: no Android suspend source");
    return -1;
}
#endif

static const JNINativeMethod method_table[] = {
#ifdef AETHER_NO_SUSPEND_EVENTS
    {"nativeWaitWakeup", "(Ljava/nio/ByteBuffer;)I", reinterpret_cast<void*>(nativeWaitWakeup)},
#endif
    {"getRailEnergyPowerStats", "(Lcom/android/internal/os/RailStats;)V",
     reinterpret_cast<void*>(getRailEnergyPowerStats)},
};
#include "battery-rails.inc"
}
