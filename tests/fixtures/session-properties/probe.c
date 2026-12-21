#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/system_properties.h>
#include <sys/un.h>
#include <unistd.h>

static const char key[] = "debug.aether.session_property_probe";

static int request(const char *name, const char *value) {
    const struct sockaddr_un address = {.sun_family = AF_UNIX, .sun_path = "/dev/socket/property_service"};
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (fd < 0) return -1;
    uint32_t command = 0x00020001, name_len = (uint32_t)strlen(name);
    uint32_t value_len = (uint32_t)strlen(value), status;
    struct iovec iov[] = {
        {&command, sizeof(command)}, {&name_len, sizeof(name_len)}, {(void *)name, name_len},
        {&value_len, sizeof(value_len)}, {(void *)value, value_len}
    };
    struct msghdr frame = {.msg_iov = iov, .msg_iovlen = sizeof(iov) / sizeof(iov[0])};
    int result = -1;
    if (connect(fd, (const struct sockaddr *)&address, sizeof(address)) == 0 &&
        sendmsg(fd, &frame, MSG_NOSIGNAL) == (ssize_t)(12 + name_len + value_len) &&
        recv(fd, &status, sizeof(status), MSG_WAITALL) == sizeof(status)) {
        result = (int)status;
    } else {
        perror("property request");
    }
    close(fd);
    return result;
}

static int observe(void) {
    const struct timespec timeout = {.tv_sec = 2};
    char value[PROP_VALUE_MAX];
    uint32_t serial = __system_property_area_serial(), changed;
    if (__system_property_get(key, value) != 0) return 1;
    puts("property observe: waiting for creation");
    fflush(stdout);
    const prop_info *property = NULL;
    for (int attempt = 0; attempt < 6; ++attempt) {
        property = __system_property_find(key);
        if (property != NULL && __system_property_get(key, value) != 0) break;
        if (__system_property_wait(NULL, serial, &changed, &timeout)) serial = changed;
    }
    if (property == NULL || strcmp(value, "first") != 0) return 2;
    serial = __system_property_serial(property);
    puts("property observe: global serial published first");
    fflush(stdout);
    if (!__system_property_wait(property, serial, &changed, &timeout) || changed == serial ||
        __system_property_get(key, value) != 6 || strcmp(value, "second") != 0) return 3;
    puts("property observe: record serial published second");
    return 0;
}

#ifdef AETHER_POWER_DENIAL_CONTROL
/* This control is only launched in an Aether-owned isolated property domain. */
static int power_denial(void) {
    const char name[] = "sys.powerctl";
    char value[PROP_VALUE_MAX];
    if (__system_property_get(name, value) != 0) return 5;
    int status = request(name, "shutdown,aether-session");
    int after = __system_property_get(name, value);
    printf("property power denial: status=%#x after=%d\n", status, after);
    return status == 0x24 && after == 0 ? 0 : 6;
}
#endif

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    if (strcmp(argv[1], "observe") == 0) return observe();
#ifdef AETHER_POWER_DENIAL_CONTROL
    if (strcmp(argv[1], "power-denied") == 0) return power_denial();
#endif
    if (strcmp(argv[1], "first") == 0) {
        char value[PROP_VALUE_MAX + 1];
        memset(value, 'x', sizeof(value) - 1);
        value[sizeof(value) - 1] = 0;
        int denied = request("sys.system_server.start_count", "999");
        int invalid_name = request("debug..aether", "invalid");
        int invalid_value = request(key, value);
        int allowed = __system_property_set(key, "first");
        printf("property write: denied=%#x invalid_name=%#x invalid_value=%#x allowed=%d\n",
               denied, invalid_name, invalid_value, allowed);
        return denied == 0x18 && invalid_name == 0x10 && invalid_value == 0x14 && allowed == 0 ? 0 : 4;
    }
    if (strcmp(argv[1], "second") == 0) return __system_property_set(key, "second") != 0;
    if (strcmp(argv[1], "clear") == 0) return __system_property_set(key, "") != 0;
    return 2;
}
