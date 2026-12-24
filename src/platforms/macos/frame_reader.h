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
#include <stddef.h>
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

// The original panel has a 24-byte pose. Modal packets add 12 bytes.
// Marker 2 has no rights. Only marker 3 can introduce a second mapping,
// the already presented base. The caller owns both fds on success.
typedef struct {
    int32_t width, height;
    float x, y, scale, alpha;
    uint32_t base_frame;
    float dim;
    uint32_t reserved;
    int base_fd;
} AetherPanel;
_Static_assert(offsetof(AetherPanel, base_frame) == 24 && offsetof(AetherPanel, base_fd) == 36,
               "panel wire offsets");

static inline int aether_read_shm(int fd, struct stat *st) {
    return fd >= 0 && fcntl(fd,F_SETFD,FD_CLOEXEC) == 0 &&
        (fcntl(fd,F_GETFL) & O_ACCMODE) == O_RDONLY && !fstat(fd,st) &&
        !(st->st_mode & S_IFMT) && !st->st_nlink;
}

// One full screen with the shadow insets of the highest Material elevation.
static inline int aether_pixel_size(int w, int h, off_t bytes) {
    if (w <= 0 || h <= 0 || w > 16384 || h > 16384) return 0;
    int64_t count = (int64_t)((w+3)&~3)*h*4;
    return count <= INT64_C(16777216) && bytes == ((count + 16383) & ~INT64_C(16383));
}

// Keep panel allocations on their separate 16 MiB budget. Only the base
// drawable can occupy the desktop. Rows have four-pixel alignment.
#define AETHER_FRAME_AXIS 4096
static inline int aether_base_pixels(int w, int h, off_t bytes) {
    if (w < 240 || h < 240 ||
        w > AETHER_FRAME_AXIS || h > AETHER_FRAME_AXIS)
        return 0;
    return bytes == ((((int64_t)(w+3)&~INT64_C(3))*h*4+16383)&~INT64_C(16383));
}

static inline int aether_base_size(int fd, int w, int h) {
    struct stat st;
    return fd >= 0 && !fstat(fd, &st) && aether_base_pixels(w,h,st.st_size);
}
#define AETHER_PANEL_TAG (INT64_C(1) << 62)
#define AETHER_MODAL_TAG (AETHER_PANEL_TAG | (INT64_C(1) << 61))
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
    int fd = -1, base = -1;
    int valid = (marker == 1 || (marker == 4 && panel) || ((marker == 2 || marker == 3) && panel)) &&
        !(msg.msg_flags & MSG_CTRUNC);
    if (panel) *panel = (AetherPanel){.base_fd = -1};
    // Darwin installs the received rights before returning. Close every
    // delivered descriptor on rejection, including unexpected extra rights.
    for (struct cmsghdr *c = CMSG_FIRSTHDR(&msg); c; c = CMSG_NXTHDR(&msg,c)) {
        if (c->cmsg_level != SOL_SOCKET || c->cmsg_type != SCM_RIGHTS) {
            valid = 0;
            continue;
        }
        if (c->cmsg_len != CMSG_LEN((marker == 3 ? 2 : 1) * sizeof(int))) valid = 0;
        for (size_t i = 0; CMSG_LEN(i + sizeof(int)) <= c->cmsg_len; i += sizeof(int)) {
            int right;
            memcpy(&right, CMSG_DATA(c) + i, sizeof(right));
            if (fd < 0) fd = right;
            else if (marker == 3 && base < 0) base = right;
            else { close(right); valid = 0; }
        }
    }
    struct stat st;
    uint8_t header[12];
    if (marker == 3) valid = valid && aether_read_shm(base, &st);
    if (marker != 2 && marker != 4) valid = valid && aether_read_shm(fd, &st);
    else if (fd >= 0) valid = 0;
    if (valid && !aether_header(channel, header)) {
        uint32_t pid;
        int64_t frame;
        memcpy(&pid, header, sizeof(pid));
        memcpy(&frame, header + sizeof(pid), sizeof(frame));
        // Marker 4 is the shape of the video on screen, without an image.
        if (marker == 4) {
            if (pid != producer || frame >> 32 != 1) goto fail;
            *number = frame & UINT32_MAX;
            return -4;
        }
        if (pid != producer || frame <= 0 || (marker == 3 && frame <= AETHER_MODAL_TAG)) goto fail;
        if (frame >= (INT64_C(1)<<61) && frame < AETHER_PANEL_TAG) {
            if (!panel || fd < 0) goto fail;
            int w = (int)((frame >> 48)&8191), h = (int)((frame >> 32)&65535);
            frame &= UINT32_MAX;
            if (!frame || !aether_base_pixels(w,h,st.st_size)) goto fail;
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
            if (frame >= AETHER_MODAL_TAG) {
                uint8_t modal[12];
                if (frame == AETHER_MODAL_TAG || aether_header(channel,modal)) goto fail;
                memcpy((uint8_t *)panel + offsetof(AetherPanel, base_frame), modal, sizeof(modal));
                if (!panel->base_frame || panel->reserved || !(panel->dim >= 0 && panel->dim <= 1))
                    goto fail;
                if (marker == 2 && (!(panel->alpha >= 0 && panel->alpha <= 1) ||
                    (panel->alpha == 0 && panel->dim != 0))) goto fail;
                if (marker != 2 && !(panel->alpha > 0 && panel->alpha <= 1)) goto fail;
            }
            int w = panel->width, h = panel->height;
            if (fd >= 0) {
                if (!aether_pixel_size(w,h,st.st_size)) goto fail;
            } else if (w || h) goto fail;
        }
        if (panel) panel->base_fd = base;
        *number = frame;
        return fd < 0 ? -3 : fd;
    }
fail:
    if (base >= 0) close(base);
    if (fd >= 0) close(fd);
    return -1;
}

static inline int aether_frame(int channel, uint32_t producer, int64_t *number) {
    return aether_packet(channel,producer,number,NULL);
}
