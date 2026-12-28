#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <unistd.h>

#define CHECK(test) do { if (!(test)) { \
    fprintf(stderr, "socketpair:%d: %s, errno=%d\n", __LINE__, #test, errno); return 1; \
} } while (0)

static void *reply(void *argument) {
    int fd = *(int *)argument;
    usleep(20000);
    return (void *)(long)(send(fd, "back", 4, MSG_NOSIGNAL) != 4);
}

static ssize_t send_fd(int socket, int fd) {
    struct iovec payload = {(void *)"f", 1};
    union { struct cmsghdr align; char raw[CMSG_SPACE(sizeof(int))]; } control = {0};
    struct msghdr message = {.msg_iov = &payload, .msg_iovlen = 1,
        .msg_control = control.raw, .msg_controllen = sizeof(control.raw)};
    struct cmsghdr *header = CMSG_FIRSTHDR(&message);
    header->cmsg_level = SOL_SOCKET;
    header->cmsg_type = SCM_RIGHTS;
    header->cmsg_len = CMSG_LEN(sizeof(int));
    memcpy(CMSG_DATA(header), &fd, sizeof(fd));
    return sendmsg(socket, &message, MSG_NOSIGNAL);
}

static int receive_fd(int socket) {
    char byte = 0;
    struct iovec payload = {&byte, 1};
    union { struct cmsghdr align; char raw[CMSG_SPACE(sizeof(int))]; } control = {0};
    struct msghdr message = {.msg_iov = &payload, .msg_iovlen = 1,
        .msg_control = control.raw, .msg_controllen = sizeof(control.raw)};
    if (recvmsg(socket, &message, MSG_CMSG_CLOEXEC) != 1 || byte != 'f' ||
        message.msg_flags & MSG_CTRUNC) return -1;
    struct cmsghdr *header = CMSG_FIRSTHDR(&message);
    if (!header || header->cmsg_level != SOL_SOCKET || header->cmsg_type != SCM_RIGHTS ||
        header->cmsg_len != CMSG_LEN(sizeof(int))) return -1;
    int fd;
    memcpy(&fd, CMSG_DATA(header), sizeof(fd));
    return fd;
}

int main(int argc, char **argv) {
    CHECK(argc == 2);
    int reference = argv[1][0] == '/';
    int granted = reference ? open(argv[1], O_RDONLY | O_CLOEXEC) : atoi(argv[1]);
    CHECK(granted > 2);
    int stream[2];
    CHECK(socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, stream) == 0);
    CHECK(fcntl(stream[0], F_GETFD) == FD_CLOEXEC && fcntl(stream[1], F_GETFL) == O_RDWR);
    char part[8] = {0};
    CHECK(recv(stream[0], part, sizeof(part), MSG_DONTWAIT) == -1 && errno == EAGAIN);
    pthread_t responder;
    CHECK(pthread_create(&responder, NULL, reply, &stream[1]) == 0);
    CHECK(read(stream[0], part, 2) == 2 && memcmp(part, "ba", 2) == 0);
    CHECK(read(stream[0], part, 2) == 2 && memcmp(part, "ck", 2) == 0);
    void *status;
    CHECK(pthread_join(responder, &status) == 0 && status == NULL);
    // android_net_LocalSocketImpl delegates to libbase ReceiveFileDescriptorVector.
    // Input TRUNC/CTRUNC flags must not discard the tail of a byte stream.
    struct iovec piece = {part, 2};
    char ancillary[CMSG_SPACE(64 * sizeof(int))];
    struct msghdr incoming_stream = {.msg_iov = &piece, .msg_iovlen = 1,
        .msg_control = ancillary, .msg_controllen = sizeof(ancillary)};
    const int local_flags = MSG_CMSG_CLOEXEC | MSG_NOSIGNAL | MSG_TRUNC | MSG_CTRUNC;
    CHECK(recvmsg(stream[0], &incoming_stream, local_flags | MSG_DONTWAIT) == -1 && errno == EAGAIN);
    CHECK(pthread_create(&responder, NULL, reply, &stream[1]) == 0);
    CHECK(recvmsg(stream[0], &incoming_stream, local_flags) == 2 && memcmp(part, "ba", 2) == 0);
    CHECK(incoming_stream.msg_controllen == 0 && !(incoming_stream.msg_flags & (MSG_TRUNC | MSG_CTRUNC)));
    CHECK(read(stream[0], part, 2) == 2 && memcmp(part, "ck", 2) == 0);
    CHECK(pthread_join(responder, &status) == 0 && status == NULL);
    CHECK(write(stream[0], "abc", 3) == 3);
    CHECK(recv(stream[1], part, 3, MSG_PEEK) == 3 && memcmp(part,"abc",3) == 0);
    CHECK(read(stream[1], part, 3) == 3 && memcmp(part,"abc",3) == 0);
    CHECK(fcntl(stream[0], F_SETFL, O_NONBLOCK) == 0);
    CHECK(read(stream[0], part, 1) == -1 && errno == EAGAIN);
    CHECK(recvmsg(stream[0], &incoming_stream, local_flags) == -1 && errno == EAGAIN);
    CHECK(close(stream[1]) == 0 && read(stream[0], part, 1) == 0);
    CHECK(recvmsg(stream[0], &incoming_stream, local_flags) == 0);
    // libcore puts such an end over a socket that it closes under a thread,
    // and that thread asks for the error and the name of what it finds.
    int failure = -1;
    socklen_t told = sizeof(failure);
    CHECK(getsockopt(stream[0], SOL_SOCKET, SO_ERROR, &failure, &told) == 0);
    CHECK(failure == 0 && told == sizeof(failure));
    struct sockaddr_storage own = {0};
    told = sizeof(own);
    CHECK(getsockname(stream[0], (struct sockaddr *)&own, &told) == 0);
    CHECK(own.ss_family == AF_UNIX && told == sizeof(sa_family_t));
    CHECK(getsockname(granted, (struct sockaddr *)&own, &told) == -1 && errno == ENOTSOCK);
    CHECK(close(stream[0]) == 0);
    puts("socketpair: anonymous stream blocking partial reads reverse peek nonblock eof");
    int pair[2] = {-1, -1};
    CHECK(syscall(SYS_socketpair, AF_UNIX, SOCK_SEQPACKET, 0, NULL) == -1 && errno == EFAULT);
    CHECK(socketpair(AF_UNIX, SOCK_SEQPACKET, 17, pair) == -1 && errno == EPROTONOSUPPORT);
    CHECK(socketpair(AF_UNIX, SOCK_SEQPACKET, AF_UNIX, pair) == 0);
    CHECK(close(pair[0]) == 0 && close(pair[1]) == 0);
    CHECK(socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, pair) == 0);
    CHECK(fcntl(pair[0], F_GETFD) == FD_CLOEXEC && fcntl(pair[1], F_GETFD) == FD_CLOEXEC);
    CHECK(fcntl(pair[0], F_GETFL) == O_RDWR);
    int alias = dup(pair[0]);
    CHECK(alias >= 0 && fcntl(alias, F_GETFD) == 0);
    CHECK(fcntl(alias, F_SETFL, O_NONBLOCK) == 0);
    CHECK(fcntl(pair[0], F_GETFL) == (O_RDWR | O_NONBLOCK));
    CHECK(fcntl(pair[1], F_GETFL) == O_RDWR && fcntl(pair[0], F_GETFD) == FD_CLOEXEC);
    CHECK(fcntl(pair[0], F_SETFL, 0) == 0 && fcntl(alias, F_GETFL) == O_RDWR);
    CHECK(close(pair[0]) == 0);
    pair[0] = alias;
    int size = 32768;
    CHECK(setsockopt(pair[1], SOL_SOCKET, SO_SNDBUF, &size, sizeof(size)) == 0);
    CHECK(setsockopt(pair[1], SOL_SOCKET, SO_RCVBUF, &size, sizeof(size)) == 0);
    socklen_t length = sizeof(size);
    CHECK(getsockopt(pair[1], SOL_SOCKET, SO_SNDBUF, &size, &length) == 0 && size == 65536);
    char data[8] = {0};
    pthread_t worker;
    CHECK(pthread_create(&worker, NULL, reply, &pair[0]) == 0);
    CHECK(recv(pair[1], data, sizeof(data), 0) == 4 && memcmp(data, "back", 4) == 0);
    void *exit_value;
    CHECK(pthread_join(worker, &exit_value) == 0 && exit_value == NULL);
    CHECK(fcntl(pair[0], F_SETFL, O_NONBLOCK) == 0);
    CHECK(recv(pair[0], data, sizeof(data), 0) == -1 && errno == EAGAIN);
    CHECK(send(pair[1], "ab", 2, MSG_NOSIGNAL) == 2);
    CHECK(send(pair[1], "xyz", 3, MSG_NOSIGNAL) == 3);
    struct pollfd ready = {pair[0], POLLIN, 0};
    CHECK(poll(&ready, 1, 1000) == 1 && (ready.revents & POLLIN));
    CHECK(recv(pair[0], data, sizeof(data), MSG_PEEK) == 2 && !memcmp(data, "ab", 2));
    CHECK(recv(pair[0], data, 1, MSG_TRUNC) == 2 && data[0] == 'a');
    CHECK(recv(pair[0], data, sizeof(data), 0) == 3 && !memcmp(data, "xyz", 3));
    CHECK(lseek(granted, 1, SEEK_SET) == 1);
    if (!reference) CHECK(send_fd(pair[1], STDOUT_FILENO) == -1 && errno == EACCES);
    CHECK(send_fd(pair[1], granted) == 1);
    int received = receive_fd(pair[0]);
    CHECK(received >= 0 && fcntl(received, F_GETFD) == FD_CLOEXEC);
    CHECK(read(received, data, 1) == 1 && data[0] == 'b');
    CHECK(read(granted, data, 1) == 1 && data[0] == 'c');
    CHECK(close(received) == 0 && close(granted) == 0);
    CHECK(shutdown(pair[1], SHUT_WR) == 0);
    CHECK(recv(pair[0], data, sizeof(data), 0) == 0);
    CHECK(send(pair[0], "ok", 2, MSG_NOSIGNAL) == 2);
    CHECK(recv(pair[1], data, sizeof(data), 0) == 2 && !memcmp(data, "ok", 2));
    CHECK(close(pair[1]) == 0);
    CHECK(poll(&ready, 1, 1000) == 1 && (ready.revents & POLLHUP));
    CHECK(send(pair[0], "x", 1, MSG_DONTWAIT | MSG_NOSIGNAL) == -1 && errno == EPIPE);
    CHECK(close(pair[0]) == 0);
    puts("socketpair: flags faults bidirectional boundaries peek truncate blocking ready rights half-close hup");
    return 0;
}
