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
static const JNINativeMethod method_table[] = {
    {"getRailEnergyPowerStats", "(Lcom/android/internal/os/RailStats;)V",
     reinterpret_cast<void*>(getRailEnergyPowerStats)},
};
#include "battery-rails.inc"
}
