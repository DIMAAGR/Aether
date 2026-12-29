// Local NETLINK_ROUTE only. Receive at most one nlmsghdr, never an address.
#include <jni.h>
#include <limits.h>
#include <linux/netlink.h>
#include <linux/rtnetlink.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

_Static_assert(sizeof(struct nlmsghdr) == 16, "Linux netlink header");

static bool observe(int fd, char *report, size_t room) {
    const struct {
        struct nlmsghdr header;
        struct ifaddrmsg filter;
    } request = {
        .header = {.nlmsg_len = sizeof(request), .nlmsg_type = RTM_GETADDR,
                   .nlmsg_flags = NLM_F_REQUEST | NLM_F_DUMP, .nlmsg_seq = 1},
        .filter = {.ifa_family = AF_INET},
    };
    // The default unicast destination is the kernel. No multicast subscription.
    if (sendto(fd, &request, sizeof(request), MSG_DONTWAIT, NULL, 0) != sizeof(request))
        return false;

    const int peek = MSG_PEEK | MSG_DONTWAIT;
    struct nlmsghdr first = {0};
    ssize_t n = recvfrom(fd, &first, sizeof(first), peek | MSG_TRUNC, NULL, NULL);
    if (n <= (ssize_t)sizeof(first) || n > INT_MAX ||
        first.nlmsg_type != RTM_NEWADDR || first.nlmsg_seq != request.header.nlmsg_seq ||
        !(first.nlmsg_flags & NLM_F_MULTI) || (first.nlmsg_flags & NLM_F_DUMP_INTR) ||
        first.nlmsg_len <= sizeof(first) ||
        first.nlmsg_len > (size_t)n)
        return false;

    bool prefix = true, guards = true;
    ssize_t from[4], msg[4];
    int flags[4];
    for (int i = 0; i < 4; i++) {
        const size_t cap = i < 2 ? 0 : 8;
        const int mode = peek | (i % 2 ? MSG_TRUNC : 0);
        unsigned char raw[10];
        memset(raw, 0xa5, sizeof(raw));
        from[i] = recvfrom(fd, raw + 1, cap, mode, NULL, NULL);
        prefix &= memcmp(&first, raw + 1, cap) == 0;
        guards &= raw[0] == 0xa5 && raw[9] == 0xa5;
        for (size_t j = cap; j < 8; ++j) guards &= raw[j + 1] == 0xa5;

        // Separate guards around both iovecs catch a contiguous copy.
        unsigned char spans[2][6];
        memset(spans, 0xa5, sizeof(spans));
        struct iovec iov[] = {{spans[0]+1, cap/2}, {spans[1]+1, cap/2}};
        struct msghdr h = {.msg_iov = iov, .msg_iovlen = 2};
        msg[i] = recvmsg(fd, &h, mode);
        flags[i] = h.msg_flags;
        for (size_t j = 0; j < 2; ++j) {
            prefix &= memcmp((const unsigned char *)&first + j * cap/2, spans[j]+1, cap/2) == 0;
            guards &= spans[j][0] == 0xa5 && spans[j][5] == 0xa5;
            for (size_t k = cap/2; k < 4; ++k) guards &= spans[j][k+1] == 0xa5;
        }
    }

    struct nlmsghdr consumed = {0}, next = {0};
    ssize_t used = recvfrom(fd, &consumed, sizeof(consumed), MSG_TRUNC | MSG_DONTWAIT, NULL, NULL);
    prefix &= memcmp(&first, &consumed, sizeof(first)) == 0;
    // Require a single data datagram so the next header proves advancement.
    ssize_t after = recvfrom(fd, &next, sizeof(next), MSG_TRUNC | MSG_DONTWAIT, NULL, NULL);
    if (after < (ssize_t)sizeof(next) || next.nlmsg_type != NLMSG_DONE ||
        next.nlmsg_seq != request.header.nlmsg_seq || (next.nlmsg_flags & NLM_F_DUMP_INTR))
        return false;
    int length = snprintf(report, room,
        "size=%zd\nfrom=%zd,%zd,%zd,%zd\nmsg=%zd,%d,%zd,%d,%zd,%d,%zd,%d\n"
        "prefix=%d\nguards=%d\nconsume=%zd\nadvance=1",
        n, from[0], from[1], from[2], from[3], msg[0], flags[0], msg[1], flags[1],
        msg[2], flags[2], msg[3], flags[3], prefix, guards, used);
    return length > 0 && (size_t)length < room;
}

JNIEXPORT jstring JNICALL
Java_dev_aether_netlinktrunc_ProbeActivity_measure(JNIEnv *env, jclass type) {
    (void)type;
    // Reject shell, system services and isolated UIDs. Never set credentials.
    uid_t app_id = getuid() % 100000;
    if (app_id < 10000 || app_id > 19999) return NULL;
    int fd = socket(AF_NETLINK, SOCK_RAW | SOCK_CLOEXEC | SOCK_NONBLOCK, NETLINK_ROUTE);
    if (fd < 0) return NULL;
    char report[384];
    bool measured = observe(fd, report, sizeof(report));
    if (close(fd) != 0 || !measured) return NULL;
    return (*env)->NewStringUTF(env, report);
}
