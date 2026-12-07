#include <jni.h>
#include <string.h>
#include <sys/system_properties.h>

struct observation {
    unsigned calls;
    int matches;
};

static void read_sdk(void *cookie, const char *name, const char *value, uint32_t serial) {
    struct observation *observed = cookie;
    ++observed->calls;
    observed->matches = strcmp(name, "ro.build.version.sdk") == 0 && strcmp(value, "35") == 0;
    (void)serial;
}

JNIEXPORT jint JNICALL Java_PropertiesProbe_readProperties(JNIEnv *env, jclass owner) {
    (void)env;
    (void)owner;
    const prop_info *sdk = __system_property_find("ro.build.version.sdk");
    if (!sdk) return 1;
    struct observation observed = {0, 0};
    __system_property_read_callback(sdk, read_sdk, &observed);
    if (observed.calls != 1 || !observed.matches) return 2;
    return __system_property_find("dev.aether.fixture.no-such-property") ? 3 : 0;
}
