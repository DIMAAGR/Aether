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
#include <mach/mach.h>
#include <CoreFoundation/CoreFoundation.h>
#include <IOSurface/IOSurface.h>

#define AETHER_MSG_IOSURFACE_SLOT 0x41455448
#define AETHER_MSG_PRESENTER_PORT 0x41455449
#define AETHER_MSG_IOSURFACE_EVICT 0x41455445
#define AETHER_IOSURFACE_SLOTS 4

typedef struct {
    uint64_t token;
    uint32_t slot;
    uint32_t gen;
    uint32_t bytes_per_row;
    uint32_t opaque;
} AetherIosurface;

typedef struct {
    uint64_t token;
    uint32_t slot;
    uint32_t gen;
    uint32_t width;
    uint32_t height;
    uint32_t bytes_per_row;
    uint32_t opaque;
} AetherIosMeta;

// Reads Core's private Mach rendezvous port from init_ports[2], clears it,
// allocates a private receive port for this presenter, and sends its send right.
static inline mach_port_t aether_ios_init_receiver(void) {
    mach_port_array_t ports = NULL;
    mach_msg_type_number_t count = 0;
    if (mach_ports_lookup(mach_task_self(), &ports, &count) != KERN_SUCCESS || !ports) return MACH_PORT_NULL;
    mach_port_t hub = count > 2 ? ports[2] : MACH_PORT_NULL;
    mach_port_t cleared[3] = { count > 0 ? ports[0] : MACH_PORT_NULL,
                               count > 1 ? ports[1] : MACH_PORT_NULL,
                               MACH_PORT_NULL };
    if (hub != MACH_PORT_NULL) mach_ports_register(mach_task_self(), cleared, 3);
    vm_deallocate(mach_task_self(), (vm_address_t)ports, count * sizeof(mach_port_t));
    if (hub == MACH_PORT_NULL) return MACH_PORT_NULL;
    mach_port_t recv = MACH_PORT_NULL;
    if (mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &recv) != KERN_SUCCESS) return MACH_PORT_NULL;
    if (mach_port_insert_right(mach_task_self(), recv, recv, MACH_MSG_TYPE_MAKE_SEND) != KERN_SUCCESS) {
        mach_port_mod_refs(mach_task_self(), recv, MACH_PORT_RIGHT_RECEIVE, -1);
        return MACH_PORT_NULL;
    }
    // The default holds five messages. A window that is busy must not make
    // the sender drop the registration of a frame.
    mach_port_limits_t limits = {.mpl_qlimit = 64};
    mach_port_set_attributes(mach_task_self(), recv, MACH_PORT_LIMITS_INFO, (mach_port_info_t)&limits, MACH_PORT_LIMITS_INFO_COUNT);
    struct {
        mach_msg_header_t hdr;
        mach_msg_body_t body;
        mach_msg_port_descriptor_t desc;
        AetherIosMeta meta;
    } msg = {0};
    msg.hdr.msgh_bits = MACH_MSGH_BITS_COMPLEX | MACH_MSGH_BITS_SET(MACH_MSG_TYPE_COPY_SEND, 0, 0, 0);
    msg.hdr.msgh_size = sizeof(msg);
    msg.hdr.msgh_remote_port = hub;
    msg.hdr.msgh_id = AETHER_MSG_PRESENTER_PORT;
    msg.body.msgh_descriptor_count = 1;
    msg.desc.name = recv;
    msg.desc.disposition = MACH_MSG_TYPE_COPY_SEND;
    msg.desc.type = MACH_MSG_PORT_DESCRIPTOR;
    kern_return_t kr = mach_msg(&msg.hdr, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(msg), 0, MACH_PORT_NULL, 1000, MACH_PORT_NULL);
    mach_port_deallocate(mach_task_self(), hub);
    if (kr != KERN_SUCCESS) {
        mach_port_deallocate(mach_task_self(), recv);
        mach_port_mod_refs(mach_task_self(), recv, MACH_PORT_RIGHT_RECEIVE, -1);
        return MACH_PORT_NULL;
    }
    return recv;
}

// Receives one IOSurface registration from Core. timeout_ms=0 polls non-blocking.
// Returns 1 with an owned +1 IOSurfaceRef in *out_surface, 2 when *out_meta names
// a surface that no frame can show any more, 0 on timeout, -1 on error.
static inline int aether_ios_recv_slot(mach_port_t recv, int timeout_ms, IOSurfaceRef *out_surface, AetherIosMeta *out_meta) {
    if (recv == MACH_PORT_NULL) return 0;
    struct {
        mach_msg_header_t hdr;
        mach_msg_body_t body;
        mach_msg_port_descriptor_t desc;
        AetherIosMeta meta;
        mach_msg_trailer_t trailer;
    } msg = {0};
    mach_msg_option_t opt = MACH_RCV_MSG | MACH_RCV_TIMEOUT;
    kern_return_t kr = mach_msg(&msg.hdr, opt, 0, sizeof(msg), recv, (mach_msg_timeout_t)timeout_ms, MACH_PORT_NULL);
    if (kr == MACH_RCV_TIMED_OUT) return 0;
    if (kr != KERN_SUCCESS) return -1;
    if (msg.hdr.msgh_id == AETHER_MSG_IOSURFACE_EVICT && !(msg.hdr.msgh_bits & MACH_MSGH_BITS_COMPLEX) &&
        msg.hdr.msgh_size == sizeof(mach_msg_header_t) + sizeof(AetherIosMeta)) {
        memcpy(out_meta, (const uint8_t *)&msg + sizeof(mach_msg_header_t), sizeof(*out_meta));
        return 2;
    }
    if (msg.hdr.msgh_id != AETHER_MSG_IOSURFACE_SLOT ||
        !(msg.hdr.msgh_bits & MACH_MSGH_BITS_COMPLEX) ||
        msg.body.msgh_descriptor_count != 1 ||
        msg.desc.type != MACH_MSG_PORT_DESCRIPTOR ||
        msg.desc.name == MACH_PORT_NULL) {
        if ((msg.hdr.msgh_bits & MACH_MSGH_BITS_COMPLEX) && msg.body.msgh_descriptor_count >= 1 && msg.desc.name != MACH_PORT_NULL)
            mach_port_deallocate(mach_task_self(), msg.desc.name);
        return -1;
    }
    IOSurfaceRef surf = IOSurfaceLookupFromMachPort(msg.desc.name);
    mach_port_deallocate(mach_task_self(), msg.desc.name);
    if (!surf) return -1;
    *out_surface = surf;
    *out_meta = msg.meta;
    return 1;
}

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
static inline int aether_packet_ios(int channel, uint32_t producer, int64_t *number, AetherPanel *panel, AetherIosurface *ios) {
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
    int valid = (marker == 1 || (marker == 4 && panel) || (marker == 5 && panel && ios) ||
                 ((marker == 2 || marker == 3) && panel)) &&
        !(msg.msg_flags & MSG_CTRUNC);
    if (panel) *panel = (AetherPanel){.base_fd = -1};
    if (ios) *ios = (AetherIosurface){0};
    // Darwin installs the received rights before returning. Close every
    // delivered descriptor on rejection, including unexpected extra rights.
    for (struct cmsghdr *c = CMSG_FIRSTHDR(&msg); c; c = CMSG_NXTHDR(&msg,c)) {
        if (c->cmsg_level != SOL_SOCKET || c->cmsg_type != SCM_RIGHTS) {
            valid = 0;
            continue;
        }
        if (marker == 5 || c->cmsg_len != CMSG_LEN((marker == 3 ? 2 : 1) * sizeof(int))) valid = 0;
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
    if (marker != 2 && marker != 4 && marker != 5) valid = valid && aether_read_shm(fd, &st);
    else if (fd >= 0) valid = 0;
    if (valid && !aether_header(channel, header)) {
        uint32_t pid;
        int64_t frame;
        memcpy(&pid, header, sizeof(pid));
        memcpy(&frame, header + sizeof(pid), sizeof(frame));
        // Marker 5 is a zero-copy IOSurface frame without an shm descriptor.
        if (marker == 5) {
            uint8_t meta[24];
            if (pid != producer || frame < (INT64_C(1) << 61) || frame >= AETHER_PANEL_TAG) goto fail;
            int w = (int)((frame >> 48) & 8191), h = (int)((frame >> 32) & 65535);
            frame &= UINT32_MAX;
            if (!frame || w < 240 || h < 240 || w > AETHER_FRAME_AXIS || h > AETHER_FRAME_AXIS) goto fail;
            if (aether_header(channel, meta) || aether_header(channel, meta + 12)) goto fail;
            memcpy(ios, meta, sizeof(*ios));
            if (!ios->token || ios->slot >= AETHER_IOSURFACE_SLOTS || !ios->gen || ios->opaque > 1 ||
                ios->bytes_per_row < (uint32_t)w * 4 || ios->bytes_per_row > (uint32_t)w * 4 + 256)
                goto fail;
            panel->width = w;
            panel->height = h;
            *number = frame;
            return -5;
        }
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

static inline int aether_packet(int channel, uint32_t producer, int64_t *number, AetherPanel *panel) {
    return aether_packet_ios(channel, producer, number, panel, NULL);
}

static inline int aether_frame(int channel, uint32_t producer, int64_t *number) {
    return aether_packet_ios(channel,producer,number,NULL,NULL);
}
