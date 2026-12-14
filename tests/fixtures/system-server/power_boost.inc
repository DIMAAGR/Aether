// Included inside the power_init_input.cpp anonymous namespace.
// Android 15 r1 libgui, static android::SurfaceComposerClient::notifyPowerBoost(int).
// The method takes a scalar by value and returns status_t, with no ownership transfer.
extern "C" int32_t notifyPowerBoost(int32_t) asm("_ZN7android21SurfaceComposerClient16notifyPowerBoostEi");

void nativeSetPowerBoost(JNIEnv* env, jclass, jint boost, jint durationMs) {
    {
        std::lock_guard<std::mutex> guard(manager_mutex);
        if (!manager) {
            jniThrowException(env, "java/lang/IllegalStateException", "PowerManager not initialized");
            return;
        }
    }
    // nativeInit admits only the no-AIDL, no-HIDL case. EmptyHalWrapper::setBoost
    // is unsupported there. The void JNI still sends the independent composer hint.
    // Never hold manager_mutex across Binder.
    const int32_t status = notifyPowerBoost(boost);
    __android_log_print(status ? ANDROID_LOG_WARN : ANDROID_LOG_VERBOSE, "AetherPower",
                        "boost=%d duration=%d HAL unsupported composer transport=%d",
                        boost, durationMs, status);
}
