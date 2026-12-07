#include <jni.h>
#include <pthread.h>
#include <string.h>
#include <sys/system_properties.h>
#include <time.h>
#include <unistd.h>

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

struct publication {
    const char *expected;
    uint32_t serial;
    int matches;
};

static void read_publication(void *cookie, const char *name, const char *value, uint32_t serial) {
    struct publication *observed = cookie;
    observed->matches = strcmp(name, "debug.aether.publication") == 0 &&
                        strcmp(value, observed->expected) == 0;
    observed->serial = serial;
}

struct global_wait {
    uint32_t serial;
    int changed;
};

static void *wait_for_global_serial(void *cookie) {
    struct global_wait *observed = cookie;
    const struct timespec timeout = {5, 0};
    uint32_t after;
    observed->changed = __system_property_wait(NULL, observed->serial, &after, &timeout) &&
                        after != observed->serial;
    return NULL;
}

JNIEXPORT jint JNICALL Java_PropertiesProbe_observePublication(JNIEnv *env, jclass owner) {
    (void)env;
    (void)owner;
    const prop_info *property = __system_property_find("debug.aether.publication");
    if (!property) return 1;
    struct publication before = {.expected = "before"};
    __system_property_read_callback(property, read_publication, &before);
    if (!before.matches) return 2;
    struct global_wait global = {.serial = __system_property_area_serial()};
    pthread_t listener;
    if (pthread_create(&listener, NULL, wait_for_global_serial, &global) != 0) return 3;
    const char ready[] = "properties: ready-for-publication\n";
    int announced = write(STDOUT_FILENO, ready, sizeof(ready) - 1) == sizeof(ready) - 1;
    const struct timespec timeout = {5, 0};
    uint32_t serial;
    int changed = announced && __system_property_wait(property, before.serial, &serial, &timeout) &&
                  serial != before.serial;
    if (pthread_join(listener, NULL) != 0 || !global.changed) return 4;
    if (!changed) return 5;
    struct publication after = {.expected = "after"};
    __system_property_read_callback(property, read_publication, &after);
    if (!after.matches || after.serial != serial) return 6;
    return 0;
}
