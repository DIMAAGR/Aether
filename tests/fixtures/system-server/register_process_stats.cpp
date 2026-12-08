#include <jni.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <string>
#include <string.h>
#include <meminfo/androidprocheaps.h>
#include <memtrack/memtrack.h>

namespace android {
static jboolean android_os_Debug_getDirtyPagesPid(JNIEnv*, jobject, jint, jobject);
static const JNINativeMethod gMethods[] = {
    {"getMemoryInfo", "(ILandroid/os/Debug$MemoryInfo;)Z",
     reinterpret_cast<void*>(android_os_Debug_getDirtyPagesPid)},
};
#include "debug-process.inc"
}
