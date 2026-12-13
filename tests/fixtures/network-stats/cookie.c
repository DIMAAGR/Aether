// Android API 35 reference only. Observe the exact live socket via dumpsys.
#include <android/multinetwork.h>
#include <arpa/inet.h>
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static uint64_t cookie(int fd) {
    uint64_t id = 0;
    socklen_t size = sizeof(id);
    assert(getsockopt(fd, SOL_SOCKET, SO_COOKIE, &id, &size) == 0);
    assert(size == sizeof(id) && id);
    return id;
}

static void check(uint64_t id, unsigned expected) {
    FILE *dump = popen("dumpsys connectivity trafficcontroller", "r");
    assert(dump);
    char line[512];
    int header = 0, seen = 0;
    while (fgets(line, sizeof(line), dump)) {
        uint64_t current;
        unsigned tag, uid;
        sscanf(line, " sCookieTagMap:%n", &header);
        if (header) {
            if (sscanf(line, " cookie=%" SCNu64 " tag=0x%x uid=%u", &current, &tag, &uid) == 3
                    && current == id) {
                assert(uid == getuid() && tag == expected);
                seen++;
            }
        }
    }
    assert(pclose(dump) == 0 && header && seen == (expected != 0));
    printf("cookie=%" PRIu64 " uid=%u tag=%x entries=%d\n", id, getuid(), expected, seen);
}

int main(void) {
    assert(getuid() == 2000);
    int fd = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    int alias = dup(fd);
    uint64_t id = cookie(fd);
    assert(cookie(alias) == id);
    check(id, 0);
    assert(android_tag_socket(fd, 0x1234) == 0);
    check(id, 0x1234);
    assert(close(fd) == 0);
    int other = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    assert(other == fd && cookie(other) != id && cookie(alias) == id);
    check(id, 0x1234);
    check(cookie(other), 0);
    assert(android_tag_socket(alias, 0x2345) == 0);
    check(id, 0x2345);
    assert(android_untag_socket(alias) == 0);
    check(id, 0);
    assert(android_tag_socket(alias, 0x3456) == 0);
    check(id, 0x3456);
    assert(close(alias) == 0);
    check(id, 0);
    assert(close(other) == 0);
}
