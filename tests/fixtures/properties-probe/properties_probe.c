#include <jni.h>
#include <string.h>
#include <sys/system_properties.h>
#include <time.h>

struct observation {
    unsigned calls;
    int matches;
    uint32_t serial;
};

static void read_sdk(void *cookie, const char *name, const char *value, uint32_t serial) {
    struct observation *observed = cookie;
    ++observed->calls;
    observed->matches = strcmp(name, "ro.build.version.sdk") == 0 && strcmp(value, "35") == 0;
    observed->serial = serial;
}

JNIEXPORT jint JNICALL Java_PropertiesProbe_readProperties(JNIEnv *env, jclass owner) {
    (void)env;
    (void)owner;
    const prop_info *sdk = __system_property_find("ro.build.version.sdk");
    if (!sdk) return 1;
    struct observation observed = {0};
    __system_property_read_callback(sdk, read_sdk, &observed);
    if (observed.calls != 1 || !observed.matches) return 2;
    if (__system_property_find("dev.aether.fixture.no-such-property")) return 3;
    const struct timespec timeout = {0, 10000000};
    uint32_t new_serial;
    return __system_property_wait(sdk, observed.serial, &new_serial, &timeout) ? 4 : 0;
}
