// Darwin only. The supervisor passes a private socket, never a guest path.
// Consume exactly one read right and one little-endian producer/frame pair.
// The caller owns the returned descriptor and must close it after mapping.
#pragma once
#include <sys/socket.h>
#include <sys/stat.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdint.h>
#include <unistd.h>
#include <string.h>
#include <time.h>

// A stream can split the header after the rights transfer. A stalled peer
// must not keep AppKit in MSG_WAITALL, including during revocation.
static inline int aether_header(int channel, uint8_t header[12]) {
    size_t filled = 0;
    uint64_t deadline = 0;
    while (filled < 12) {
        ssize_t n = recv(channel, header + filled, 12 - filled, MSG_DONTWAIT);
        if (n > 0) { filled += (size_t)n; continue; }
        if (n == 0 || (errno != EAGAIN && errno != EINTR)) return -1;
        uint64_t now = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
        if (!deadline) deadline = now + 250000000;
        if (now >= deadline) return -1;
        struct pollfd p = {channel, POLLIN, 0};
        int ready = poll(&p, 1, (int)((deadline - now + 999999) / 1000000));
        if (!ready || (ready < 0 && errno != EINTR)) return -1;
    }
    return 0;
}

static inline int aether_frame(int channel, uint32_t producer, int64_t *number) {
    uint8_t marker = 0;
    struct iovec data = {&marker, sizeof(marker)};
    union { struct cmsghdr align; unsigned char bytes[CMSG_SPACE(8 * sizeof(int))]; } control;
    struct msghdr msg = {0};
    msg.msg_iov = &data;
    msg.msg_iovlen = 1;
    msg.msg_control = control.bytes;
    msg.msg_controllen = sizeof(control.bytes);
    ssize_t received = recvmsg(channel, &msg, 0);
    if (!received) return -2;
    if (received != 1) return -1;
    int fd = -1, valid = marker == 1 && !(msg.msg_flags & MSG_CTRUNC);
    // Darwin installs the received rights before returning. Close every
    // delivered descriptor on rejection, including unexpected extra rights.
    for (struct cmsghdr *c = CMSG_FIRSTHDR(&msg); c; c = CMSG_NXTHDR(&msg,c)) {
        if (c->cmsg_level != SOL_SOCKET || c->cmsg_type != SCM_RIGHTS) {
            valid = 0;
            continue;
        }
        if (c->cmsg_len != CMSG_LEN(sizeof(int))) valid = 0;
        for (size_t i = 0; CMSG_LEN(i + sizeof(int)) <= c->cmsg_len; i += sizeof(int)) {
            int right;
            memcpy(&right, CMSG_DATA(c) + i, sizeof(right));
            if (fd < 0) fd = right;
            else { close(right); valid = 0; }
        }
    }
    if (fd < 0) return -1;
    struct stat st;
    uint8_t header[12];
    if (valid && fcntl(fd,F_SETFD,FD_CLOEXEC) == 0 && (fcntl(fd,F_GETFL) & O_ACCMODE) == O_RDONLY &&
        fstat(fd,&st) == 0 && !(st.st_mode & S_IFMT) && !st.st_nlink &&
        st.st_size == ((1200 * 2667 * 4 + 16383) & ~16383) && !aether_header(channel, header)) {
        uint32_t pid;
        int64_t frame;
        memcpy(&pid, header, sizeof(pid));
        memcpy(&frame, header + sizeof(pid), sizeof(frame));
        if (pid == producer && frame > 0) { *number = frame; return fd; }
    }
    close(fd);
    return -1;
}
