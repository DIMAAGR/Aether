#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr, "unix-stream: %s (errno=%d)\n", #expr, errno); return 1; } } while (0)

static unsigned long long now(void) {
    struct timespec time;
    if (clock_gettime(CLOCK_MONOTONIC, &time) != 0) return 0;
    return (unsigned long long)time.tv_sec * 1000000000ULL + (unsigned long long)time.tv_nsec;
}

static int client(int fd) {
    int value;
    socklen_t len = sizeof(value);
    CHECK(getsockopt(fd, SOL_SOCKET, SO_DOMAIN, &value, &len) == 0 && len == 4 && value == AF_UNIX);
    CHECK(getsockopt(fd, SOL_SOCKET, SO_TYPE, &value, &len) == 0 && len == 4 && value == SOCK_STREAM);
    CHECK(fcntl(fd, F_GETFD) == FD_CLOEXEC);
    int flags = fcntl(fd, F_GETFL);
    CHECK(flags >= 0 && (flags & O_NONBLOCK));
    CHECK(fcntl(fd, F_SETFL, flags | O_NONBLOCK) == 0);

    char first[] = "re";
    char second[] = "quest";
    struct iovec output[] = {{first, 2}, {second, 5}};
    struct msghdr outgoing = {.msg_iov = output, .msg_iovlen = 2};
    char peek[8];
    CHECK(recv(fd, peek, sizeof(peek), MSG_PEEK | MSG_DONTWAIT) == -1 && errno == EAGAIN);
    int ordinary = open("/proc/self/exe", O_RDONLY | O_CLOEXEC);
    CHECK(ordinary >= 0);
    CHECK(sendmsg(ordinary, &outgoing, MSG_NOSIGNAL) == -1 && errno == ENOTSOCK);
    CHECK(close(ordinary) == 0);

    struct iovec invalid = {(void*)1, 1};
    struct msghdr bad = {.msg_iov = &invalid, .msg_iovlen = 1};
    CHECK(sendmsg(fd, &bad, MSG_NOSIGNAL) == -1 && errno == EFAULT);
    CHECK(sendmsg(fd, &outgoing, MSG_NOSIGNAL) == 7);

    unsigned long long start = now();
    CHECK(start != 0);
    ssize_t n;
    do {
        n = recv(fd, peek, sizeof(peek), MSG_PEEK | MSG_DONTWAIT);
        CHECK(n > 0 || (n == -1 && errno == EAGAIN));
        if (n < (ssize_t)sizeof(peek)) sched_yield();
        CHECK(now() - start < 2000000000ULL);
    } while (n < (ssize_t)sizeof(peek));
    CHECK(memcmp(peek, "response", sizeof(peek)) == 0);

    char lead[3], tail[5];
    struct iovec input[] = {{lead, sizeof(lead)}, {tail, sizeof(tail)}};
    struct msghdr incoming = {.msg_iov = input, .msg_iovlen = 2};
    CHECK(recvmsg(fd, &incoming, MSG_DONTWAIT) == 8 && incoming.msg_flags == 0);
    CHECK(memcmp(lead, "res", 3) == 0 && memcmp(tail, "ponse", 5) == 0);
    do {
        n = recv(fd, peek, sizeof(peek), MSG_DONTWAIT);
        CHECK(n == 0 || (n == -1 && errno == EAGAIN));
        if (n != 0) sched_yield();
        CHECK(now() - start < 2000000000ULL);
    } while (n != 0);
    CHECK(sendmsg(fd, &outgoing, MSG_NOSIGNAL) == -1 && errno == EPIPE);
    CHECK(close(fd) == 0);
    CHECK(recv(fd, peek, sizeof(peek), MSG_DONTWAIT) == -1 && errno == EBADF);
    puts("unix-stream: vectored=matched peek=preserved faults=matched peer-close=eof+epipe");
    return 0;
}

static int reference(void) {
    int endpoints[2];
    CHECK(socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, endpoints) == 0);
    pid_t peer = fork();
    CHECK(peer >= 0);
    if (peer == 0) {
        close(endpoints[0]);
        char request[7];
        ssize_t count = recv(endpoints[1], request, sizeof(request), MSG_WAITALL);
        if (count != sizeof(request) || memcmp(request, "request", sizeof(request)) != 0) _exit(2);
        _exit(send(endpoints[1], "response", 8, MSG_NOSIGNAL) == 8 ? 0 : 3);
    }

    close(endpoints[1]);
    int flags = fcntl(endpoints[0], F_GETFL);
    int status = flags < 0 || fcntl(endpoints[0], F_SETFL, flags | O_NONBLOCK) != 0
                 ? 1 : client(endpoints[0]);
    if (status != 0) close(endpoints[0]);
    int peer_status;
    CHECK(waitpid(peer, &peer_status, 0) == peer && WIFEXITED(peer_status) && WEXITSTATUS(peer_status) == 0);
    return status;
}

int main(int argc, char **argv) {
    CHECK(argc == 2);
    if (strcmp(argv[1], "reference") == 0) return reference();
    return client(atoi(argv[1]));
}
