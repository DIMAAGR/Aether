#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr, "unix-stream: %s (errno=%d)\n", #expr, errno); return 1; } } while (0)

static unsigned long long now(void) {
    struct timespec time;
    if (clock_gettime(CLOCK_MONOTONIC, &time) != 0) return 0;
    return (unsigned long long)time.tv_sec * 1000000000ULL + (unsigned long long)time.tv_nsec;
}

struct cancellation {
    struct pollfd watched[2];
    atomic_int started;
    atomic_int done;
    int result;
};

static void *wait_for_input_or_cancel(void *argument) {
    struct cancellation *request = argument;
    atomic_store(&request->started, 1);
    request->result = poll(request->watched, 2, -1);
    atomic_store(&request->done, 1);
    return NULL;
}

static int verify_cancellation(int socket) {
    struct pollfd quiet = {.fd = socket, .events = POLLIN, .revents = -1};
    CHECK(poll(&quiet, 1, 10) == 0 && quiet.revents == 0);
    struct pollfd invalid[] = {{.fd = -1, .events = POLLIN, .revents = -1},
                               {.fd = 0x7fffffff, .events = POLLIN}};
    CHECK(poll(invalid, 2, 100) == 1 && invalid[0].revents == 0 && invalid[1].revents == POLLNVAL);

    int ends[2];
    CHECK(pipe2(ends, O_CLOEXEC) == 0);
    CHECK(fcntl(ends[0], F_GETFD) == FD_CLOEXEC && fcntl(ends[1], F_GETFD) == FD_CLOEXEC);
    struct cancellation request = {.watched = {{.fd = socket, .events = POLLIN},
                                               {.fd = ends[0], .events = 0}}};
    pthread_t waiter;
    CHECK(pthread_create(&waiter, NULL, wait_for_input_or_cancel, &request) == 0);
    unsigned long long deadline = now() + 1000000000ULL;
    while (!atomic_load(&request.started) && now() < deadline) sched_yield();
    int blocked = atomic_load(&request.started) && poll(NULL, 0, 20) == 0 && !atomic_load(&request.done);
    int closed = close(ends[1]);
    CHECK(pthread_join(waiter, NULL) == 0);
    CHECK(close(ends[0]) == 0);
    CHECK(blocked && closed == 0 && request.result == 1);
    CHECK(request.watched[0].revents == 0 && request.watched[1].revents == POLLHUP);
    return 0;
}

static ssize_t rights(int fd, char *byte, int *file, int sending, int *truncated) {
    struct iovec io = {.iov_base = byte, .iov_len = 1};
    union { struct cmsghdr header; char buffer[CMSG_SPACE(sizeof(int))]; } data = {0};
    struct msghdr msg = {.msg_iov = &io, .msg_iovlen = 1, .msg_control = data.buffer,
                         .msg_controllen = sizeof(data.buffer)};
    if (sending) {
        struct cmsghdr *header = CMSG_FIRSTHDR(&msg);
        header->cmsg_level = SOL_SOCKET;
        header->cmsg_type = SCM_RIGHTS;
        header->cmsg_len = CMSG_LEN(sizeof(int));
        memcpy(CMSG_DATA(header), file, sizeof(int));
        return sendmsg(fd, &msg, MSG_NOSIGNAL);
    }
    ssize_t result = recvmsg(fd, &msg, MSG_CMSG_CLOEXEC);
    if (result == 1) {
        *truncated = (msg.msg_flags & MSG_CTRUNC) != 0;
        struct cmsghdr *header = CMSG_FIRSTHDR(&msg);
        *file = -1;
        if (header && header->cmsg_level == SOL_SOCKET && header->cmsg_type == SCM_RIGHTS &&
            header->cmsg_len == CMSG_LEN(sizeof(int))) memcpy(file, CMSG_DATA(header), sizeof(int));
    }
    return result;
}

static int verify_rights(int fd, int strict) {
    struct pollfd ready = {.fd = fd, .events = POLLIN};
    char byte;
    int file, truncated;
    CHECK(poll(&ready, 1, 1000) == 1 && (ready.revents & POLLIN));
    CHECK(rights(fd, &byte, &file, 0, &truncated) == 1 && byte == 'f' && file >= 0 && !truncated);
    CHECK(fcntl(file, F_GETFD) == FD_CLOEXEC);
    CHECK(read(file, &byte, 1) == 1 && byte == 'b');
    CHECK(lseek(file, 0, SEEK_CUR) == 2);
    byte = 'r';
    CHECK(rights(fd, &byte, &file, 1, NULL) == 1 && close(file) == 0);
    if (strict) {
        CHECK(poll(&ready, 1, 1000) == 1 && (ready.revents & POLLIN));
        CHECK(rights(fd, &byte, &file, 0, &truncated) == 1 && byte == 'x' && file == -1 && truncated);
        puts("unix-stream: ungranted-right=truncated");
    }
    return 0;
}

static int verify_unconnected_shutdown(void) {
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    CHECK(fd >= 0);
    struct sockaddr_un missing = {.sun_family = AF_UNIX, .sun_path = "/dev/socket/aether-shutdown-missing"};
    CHECK(connect(fd, (struct sockaddr*)&missing, sizeof(missing)) == -1 && errno == ENOENT);
    CHECK(shutdown(fd, 8) == -1 && errno == EINVAL);
    struct pollfd state = {.fd = fd, .events = POLLIN | POLLOUT | POLLRDHUP};
    CHECK(poll(&state, 1, 0) == 1 && state.revents == (POLLOUT | POLLHUP));
    CHECK(shutdown(fd, SHUT_RDWR) == 0);
    CHECK(poll(&state, 1, 0) == 1 && state.revents == (POLLIN | POLLOUT | POLLHUP | POLLRDHUP));
    CHECK(fcntl(fd, F_GETFD) == FD_CLOEXEC);
    CHECK(close(fd) == 0);
    CHECK(shutdown(fd, SHUT_RDWR) == -1 && errno == EBADF);
    return 0;
}

static int client(int fd, int strict) {
    int value;
    socklen_t len = sizeof(value);
    CHECK(getsockopt(fd, SOL_SOCKET, SO_DOMAIN, &value, &len) == 0 && len == 4 && value == AF_UNIX);
    CHECK(getsockopt(fd, SOL_SOCKET, SO_TYPE, &value, &len) == 0 && len == 4 && value == SOCK_STREAM);
    CHECK(fcntl(fd, F_GETFD) == FD_CLOEXEC);
    int flags = fcntl(fd, F_GETFL);
    CHECK(flags >= 0 && (flags & O_NONBLOCK));
    CHECK(fcntl(fd, F_SETFL, flags | O_NONBLOCK) == 0);
    CHECK(verify_cancellation(fd) == 0);

    char first[] = "re";
    char second[] = "quest";
    struct iovec output[] = {{first, 2}, {second, 5}};
    struct msghdr outgoing = {.msg_iov = output, .msg_iovlen = 2};
    char peek[8];
    CHECK(recv(fd, peek, sizeof(peek), MSG_PEEK | MSG_DONTWAIT) == -1 && errno == EAGAIN);
    int ordinary = open("/proc/self/exe", O_RDONLY | O_CLOEXEC);
    CHECK(ordinary >= 0);
    CHECK(shutdown(ordinary, SHUT_RDWR) == -1 && errno == ENOTSOCK);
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
        struct pollfd ready = {.fd = fd, .events = POLLIN};
        CHECK(poll(&ready, 1, 500) == 1 && (ready.revents & POLLIN));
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
    CHECK(verify_rights(fd, strict) == 0);
    CHECK(shutdown(fd, SHUT_WR) == 0);
    CHECK(sendmsg(fd, &outgoing, MSG_NOSIGNAL) == -1 && errno == EPIPE);
    struct pollfd reply = {.fd = fd, .events = POLLIN};
    CHECK(poll(&reply, 1, 1000) == 1);
    char after_shutdown;
    CHECK(recv(fd, &after_shutdown, 1, MSG_DONTWAIT) == 1 && after_shutdown == 'z');
    puts("unix-stream: shutdown=unconnected-state+write-half-close");
    do {
        n = recv(fd, peek, sizeof(peek), MSG_DONTWAIT);
        CHECK(n == 0 || (n == -1 && errno == EAGAIN));
        if (n != 0) sched_yield();
        CHECK(now() - start < 2000000000ULL);
    } while (n != 0);
    CHECK(sendmsg(fd, &outgoing, MSG_NOSIGNAL) == -1 && errno == EPIPE);
    CHECK(close(fd) == 0);
    CHECK(recv(fd, peek, sizeof(peek), MSG_DONTWAIT) == -1 && errno == EBADF);
    puts("unix-stream: data=matched peek=preserved faults=matched close=eof+epipe timeout=ok cancel=hup rights=shared-offset");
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
        if (send(endpoints[1], "response", 8, MSG_NOSIGNAL) != 8) _exit(3);
        char location[] = "/data/local/tmp/aether-diff/unix-right.XXXXXX";
        int staging = mkstemp(location);
        if (staging < 0 || write(staging, "abc", 3) != 3 || close(staging) != 0) _exit(4);
        int grant = open(location, O_RDONLY | O_CLOEXEC);
        if (unlink(location) != 0 || grant < 0 || lseek(grant, 1, SEEK_SET) != 1) _exit(5);
        char message = 'f';
        if (rights(endpoints[1], &message, &grant, 1, NULL) != 1) _exit(6);
        int returned, truncated;
        if (rights(endpoints[1], &message, &returned, 0, &truncated) != 1 ||
            message != 'r' || returned < 0 || truncated || read(returned, &message, 1) != 1 ||
            message != 'c' || lseek(grant, 0, SEEK_CUR) != 3) _exit(7);
        if (recv(endpoints[1], &message, 1, 0) != 0) _exit(8);
        if (send(endpoints[1], "z", 1, MSG_NOSIGNAL) != 1) _exit(9);
        _exit(0);
    }

    close(endpoints[1]);
    int flags = fcntl(endpoints[0], F_GETFL);
    int status = flags < 0 || fcntl(endpoints[0], F_SETFL, flags | O_NONBLOCK) != 0
                 ? 1 : client(endpoints[0], 0);
    if (status != 0) close(endpoints[0]);
    int peer_status;
    CHECK(waitpid(peer, &peer_status, 0) == peer && WIFEXITED(peer_status) && WEXITSTATUS(peer_status) == 0);
    return status;
}

int main(int argc, char **argv) {
    CHECK(argc == 2);
    CHECK(verify_unconnected_shutdown() == 0);
    if (strcmp(argv[1], "reference") == 0) return reference();
    return client(atoi(argv[1]), 1);
}
