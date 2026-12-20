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

// Marker 2 changes only an existing panel. It carries no rights.
// Layout is width, height and four floats (display x, y, scale, opacity).
typedef struct { int32_t width, height; float x,y,scale,alpha; } AetherPanel;
#define AETHER_PANEL_TAG (INT64_C(1) << 62)
static inline int aether_packet(int channel, uint32_t producer, int64_t *number, AetherPanel *panel) {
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
    int fd = -1, valid = (marker == 1 || (marker == 2 && panel)) && !(msg.msg_flags & MSG_CTRUNC);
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
    struct stat st;
    uint8_t header[12];
    if (marker == 1) {
        valid = valid && fd >= 0 && fcntl(fd,F_SETFD,FD_CLOEXEC) == 0 &&
            (fcntl(fd,F_GETFL) & O_ACCMODE) == O_RDONLY && !fstat(fd,&st) &&
            !(st.st_mode & S_IFMT) && !st.st_nlink;
    } else if (fd >= 0) valid = 0;
    if (valid && !aether_header(channel, header)) {
        uint32_t pid;
        int64_t frame;
        memcpy(&pid, header, sizeof(pid));
        memcpy(&frame, header + sizeof(pid), sizeof(frame));
        if (pid != producer || frame <= 0) goto fail;
        if (frame >= (INT64_C(1)<<61) && frame < AETHER_PANEL_TAG) {
            if (!panel || fd < 0) goto fail;
            int w = (int)((frame >> 48)&8191), h = (int)((frame >> 32)&65535);
            frame &= UINT32_MAX;
            if (!frame || w < 240 || w > 1200 || h < 240 || h > 2667 ||
                st.st_size != ((((w+3)&~3)*h*4+16383)&~16383)) goto fail;
            panel->width = w;
            panel->height = h;
        } else if (frame < AETHER_PANEL_TAG) {
            // Untagged packets from older senders had one fixed extent.
            const int w = 1200, h = 2667;
            if (fd < 0 || st.st_size != ((w * h * 4 + 16383) & ~16383)) goto fail;
            if (panel) {
                panel->width = w;
                panel->height = h;
            }
        } else {
            uint8_t meta[24];
            if (!panel || frame == AETHER_PANEL_TAG ||
                aether_header(channel,meta) || aether_header(channel,meta+12)) goto fail;
            memcpy(panel,meta,sizeof(meta));
            int w = panel->width, h = panel->height;
            if (fd >= 0) {
                if (w <= 0 || w > 1200 || h <= 0 || h > 2667 ||
                    st.st_size != ((((w+3)&~3)*h*4+16383)&~16383)) goto fail;
            } else if (w || h) goto fail;
        }
        *number = frame;
        return fd < 0 ? -3 : fd;
    }
fail:
    if (fd >= 0) close(fd);
    return -1;
}

static inline int aether_frame(int channel, uint32_t producer, int64_t *number) {
    return aether_packet(channel,producer,number,NULL);
}
