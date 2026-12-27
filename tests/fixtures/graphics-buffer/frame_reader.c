// Local transport only. No screen, host device or application needed.
#include <assert.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
#include "../../../src/platforms/macos/frame_reader.h"

static int descriptor_count(void) {
    int count = 0;
    // All process descriptors in this standalone control occupy low slots.
    for (int i = 0; i < 128; ++i) count += fcntl(i, F_GETFD) >= 0;
    return count;
}

static void send_rights(int channel, uint8_t marker, int reader, int second, unsigned rights) {
    assert(rights > 0 && rights <= 8);
    struct iovec data = {&marker, 1};
    union { struct cmsghdr align; unsigned char bytes[CMSG_SPACE(8 * sizeof(int))]; } control = {0};
    struct msghdr msg = {0};
    msg.msg_iov = &data;
    msg.msg_iovlen = 1;
    msg.msg_control = control.bytes;
    msg.msg_controllen = CMSG_SPACE(rights * sizeof(int));
    struct cmsghdr *c = CMSG_FIRSTHDR(&msg);
    c->cmsg_len = CMSG_LEN(rights * sizeof(int));
    c->cmsg_type = SCM_RIGHTS;
    c->cmsg_level = SOL_SOCKET;
    for (unsigned n = 0; n < rights; n++)
        memcpy(CMSG_DATA(c) + n * sizeof(int), n == 1 ? &second : &reader, sizeof(reader));
    assert(sendmsg(channel, &msg, 0) == 1);
}

static void transfer_packet(AetherPanel *meta, int reader, unsigned rights, uint32_t pid, int64_t number,
                     size_t length, int end, int accepted) {
    int channel[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, channel) == 0);
    int baseline = descriptor_count();
    send_rights(channel[0], 1, reader, reader, rights);
    uint8_t header[12];
    memcpy(header, &pid, 4);
    memcpy(header + 4, &number, 8);
    assert(write(channel[0], header, length) == (ssize_t)length);
    if (end) assert(!shutdown(channel[0], SHUT_WR));
    int64_t received = 0;
    int fd = meta ? aether_packet(channel[1], 42, &received, meta)
                  : aether_frame(channel[1], 42, &received);
    if (accepted) {
        assert(fd >= 0 && received == (meta ? (number & UINT32_MAX) : number) && fcntl(fd, F_GETFD) == FD_CLOEXEC);
        assert(!close(fd));
    } else {
        assert(fd == -1);
    }
    assert(descriptor_count() == baseline);
    close(channel[0]);
    close(channel[1]);
}

static void transfer(int reader, unsigned rights, uint32_t pid, int64_t number,
                     size_t length, int end, int accepted) {
    transfer_packet(NULL, reader, rights, pid, number, length, end, accepted);
}

static void dimensions(int reader, int w, int h, int accepted) {
    AetherPanel meta = {0};
    int64_t wire = UINT32_MAX;
    if (w) wire |= (INT64_C(1) << 61) | ((int64_t)w << 48) | ((int64_t)h << 32);
    transfer_packet(&meta, reader, 1, 42, wire, 12, 1, accepted);
    if (accepted) assert(meta.width == (w ? w : 1200) && meta.height == (h ? h : 2667));
}

static void panel_update(int pid, int width, int length, int expected) {
    int sockets[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    uint8_t wire[37] = {2};
    int64_t sequence = AETHER_PANEL_TAG + 1, actual = 0;
    memcpy(wire + 1, &pid, 4);
    memcpy(wire + 5, &sequence, 8);
    memcpy(wire + 13, &width, 4);
    assert(write(sockets[0], wire, length) == length);
    assert(!shutdown(sockets[0], SHUT_WR));
    AetherPanel meta;
    assert(aether_packet(sockets[1], 42, &actual, &meta) == expected);
    if (expected == -3) assert(actual == sequence && !meta.width && !meta.height);
    close(sockets[0]);
    close(sockets[1]);
}

static void shape(int pid, int64_t wire, size_t length, int expected) {
    int sockets[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    uint8_t packet[13] = {4};
    int64_t actual = 0;
    memcpy(packet + 1, &pid, 4);
    memcpy(packet + 5, &wire, 8);
    assert(write(sockets[0], packet, length) == (ssize_t)length);
    assert(!shutdown(sockets[0], SHUT_WR));
    AetherPanel meta;
    assert(aether_packet(sockets[1], 42, &actual, &meta) == expected);
    if (expected == -4) assert(actual == (wire & UINT32_MAX));
    close(sockets[0]);
    close(sockets[1]);
}

static void modal_packet(int reader, int base, int rights, int64_t sequence, AetherPanel pose,
                         size_t length, int accepted) {
    int sockets[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    int baseline = descriptor_count();
    if (rights) send_rights(sockets[0], 3, reader, base, rights);
    else assert(write(sockets[0], (uint8_t[]){2}, 1) == 1);
    uint8_t wire[48] = {42};
    memcpy(wire + 4, &sequence, 8);
    memcpy(wire + 12, &pose, 36);
    assert(write(sockets[0], wire, length) == (ssize_t)length);
    assert(!shutdown(sockets[0], SHUT_WR));
    int64_t actual = 0;
    AetherPanel meta;
    int fd = aether_packet(sockets[1], 42, &actual, &meta);
    if (!accepted) assert(fd == -1);
    else {
        assert(actual == sequence && meta.dim == pose.dim && meta.base_frame == 8);
        assert(meta.alpha == pose.alpha && meta.scale == pose.scale && meta.x == pose.x && meta.y == pose.y);
        if (rights) {
            assert(fd >= 0 && meta.base_fd >= 0 && fd != meta.base_fd);
            assert(fcntl(meta.base_fd, F_GETFD) == FD_CLOEXEC);
            assert(aether_base_size(meta.base_fd, 1200, 2667));
            // The first row that needs one more page of the mapping.
            assert(!aether_base_size(meta.base_fd, 1200, 2670));
            close(fd);
            close(meta.base_fd);
        } else assert(fd == -3 && meta.base_fd == -1);
    }
    assert(descriptor_count() == baseline);
    close(sockets[0]);
    close(sockets[1]);
}

static void modal_cases(int reader, int writer) {
    int64_t first = AETHER_MODAL_TAG + 1;
    AetherPanel pose = {.width=1200, .height=2667, .alpha=1, .scale=1, .base_frame=8, .dim=0.5f};
    modal_packet(reader, reader, 2, first, pose, 48, 1);
    for (size_t n = 0; n < 48; n++) modal_packet(reader, reader, 2, first, pose, n, 0);
    modal_packet(reader, writer, 2, first, pose, 48, 0);
    modal_packet(writer, reader, 2, first, pose, 48, 0);
    modal_packet(reader, reader, 1, first, pose, 48, 0);
    modal_packet(reader, reader, 3, first, pose, 48, 0);
    modal_packet(reader, reader, 2, AETHER_PANEL_TAG + 1, pose, 48, 0);
    pose.dim = 1.01f;
    modal_packet(reader, reader, 2, first, pose, 48, 0);
    pose = (AetherPanel){.base_frame=8};
    modal_packet(reader, reader, 0, first + 1, pose, 48, 1);
    pose.dim = 0.5f;
    modal_packet(reader, reader, 0, first + 1, pose, 48, 0);
    pose = (AetherPanel){.base_frame=8, .alpha=0.3f, .scale=0.93f, .x=535.65f, .y=104};
    modal_packet(reader, reader, 0, first + 1, pose, 48, 1);
    pose.width = 1;
    modal_packet(reader, reader, 0, first + 1, pose, 48, 0);
    pose.width = 0;
    pose.alpha = 1.1f;
    modal_packet(reader, reader, 0, first + 1, pose, 48, 0);
    pose.alpha = -0.1f;
    modal_packet(reader, reader, 0, first + 1, pose, 48, 0);
}

static void scene_packet(int64_t wire, uint32_t count, const AetherLayer *layers, size_t length, int accepted) {
    int sockets[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    int baseline = descriptor_count(), pid = 42;
    uint8_t packet[17 + 9 * sizeof(AetherLayer)] = {6};
    memcpy(packet + 1, &pid, 4);
    memcpy(packet + 5, &wire, 8);
    memcpy(packet + 13, &count, 4);
    memcpy(packet + 17, layers, 9 * sizeof(AetherLayer));
    assert(write(sockets[0], packet, length) == (ssize_t)length);
    assert(!shutdown(sockets[0], SHUT_WR));
    int64_t actual = 0;
    AetherPanel meta;
    AetherLayers scene;
    int got = aether_packet_layers(sockets[1], 42, &actual, &meta, NULL, &scene);
    assert(got == (accepted ? count ? -6 : -7 : -1));
    if (accepted && count) {
        assert(actual == (wire & UINT32_MAX) && meta.width == 600 && meta.height == 1334 && scene.count == count);
        assert(!memcmp(scene.layer, layers, count * sizeof(AetherLayer)));
    }
    assert(descriptor_count() == baseline);
    close(sockets[0]);
    close(sockets[1]);
}

static void scene_cases(void) {
    const int64_t wire = INT64_C(1) << 61 | INT64_C(600) << 48 | INT64_C(1334) << 32 | 7;
    const AetherLayer good = {.token = 9, .slot = 3, .gen = 1, .flags = AETHER_LAYER_OPAQUE, .frame = {-5, 0, 600, 1334},
                              .clip = {0, 0, 600, 1334}, .crop = {0, 0, 600, 1334}, .alpha = 0.5f};
    AetherLayer all[9];
    for (int i = 0; i < 9; ++i) all[i] = good;
    all[1] = (AetherLayer){.flags = AETHER_LAYER_COLOR, .color = 0xff112233, .frame = {0, 0, 1, 1}, .clip = {0, 0, 1, 1}, .alpha = 1};
    const size_t two = 17 + 2 * sizeof(AetherLayer);
    scene_packet(wire, 2, all, two, 1);
    scene_packet(wire, 8, all, 17 + 8 * sizeof(AetherLayer), 1);
    scene_packet(wire, 9, all, 17 + 9 * sizeof(AetherLayer), 0);
    scene_packet(wire, 0, all, 17, 1);
    scene_packet(wire & ~UINT32_MAX, 0, all, 17, 0);
    scene_packet(wire, UINT32_MAX, all, two, 0);
    scene_packet(wire & ~UINT32_MAX, 2, all, two, 0);
    scene_packet(INT64_C(1) << 61 | INT64_C(8) << 48 | INT64_C(1334) << 32 | 7, 2, all, two, 0);
    for (size_t n = 1; n < two; n += 7) scene_packet(wire, 2, all, n, 0);
    #define REFUSED(change) do { AetherLayer l = good; change; all[0] = l; scene_packet(wire, 2, all, two, 0); } while (0)
    REFUSED(l.token = 0);
    REFUSED(l.slot = AETHER_IOSURFACE_SLOTS);
    REFUSED(l.gen = 0);
    REFUSED(l.flags = 4);
    REFUSED(l.flags = AETHER_LAYER_COLOR);
    REFUSED(l.flags = AETHER_LAYER_COLOR | AETHER_LAYER_OPAQUE);
    REFUSED(l.color = 1);
    REFUSED(l.reserved = 1);
    REFUSED(l.frame[0] = NAN);
    REFUSED(l.frame[2] = INFINITY);
    REFUSED(l.frame[1] = -2e6f);
    REFUSED(l.frame[2] = -5);
    REFUSED(l.clip[0] = -1);
    REFUSED(l.clip[2] = 601);
    REFUSED(l.clip[3] = 1335);
    REFUSED(l.clip[1] = 1334);
    REFUSED(l.crop[0] = -1);
    REFUSED(l.crop[2] = 0);
    REFUSED(l.crop[3] = AETHER_FRAME_AXIS + 1);
    REFUSED(l.alpha = 0);
    REFUSED(l.alpha = 1.01f);
    REFUSED(l.alpha = NAN);
    #undef REFUSED
}

int main(void) {
    alarm(10);
    const int64_t video = INT64_C(1) << 32 | 1080 << 16 | 607;
    shape(42, video, 13, -4);
    shape(42, INT64_C(1) << 32, 13, -4);
    shape(43, video, 13, -1);
    shape(42, video & UINT32_MAX, 13, -1);
    shape(42, video, 12, -1);
    panel_update(42, 0, 37, -3);
    panel_update(43, 0, 37, -1);
    panel_update(42, 1, 37, -1);
    for (int n = 1; n < 37; ++n) panel_update(42, 0, n, -1);
    scene_cases();
    int baseline = descriptor_count();
    char name[32];
    snprintf(name, sizeof(name), "/aeth.%08x%08x", arc4random(), arc4random());
    int writer = shm_open(name, O_CREAT | O_EXCL | O_RDWR, 0600);
    int reader = shm_open(name, O_RDONLY, 0);
    assert(writer >= 0 && reader >= 0 && !shm_unlink(name));
    assert(!ftruncate(writer, (1200 * 2667 * 4 + 16383) & ~16383));
    transfer(reader, 1, 42, 1, 12, 1, 1);
    transfer(writer, 1, 42, 1, 12, 1, 0);
    transfer(reader, 1, 43, 1, 12, 1, 0);
    transfer(reader, 1, 42, 0, 12, 1, 0);
    transfer(reader, 2, 42, 1, 12, 1, 0);
    transfer(reader, 8, 42, 1, 12, 1, 0);
    for (unsigned n = 0; n < 12; ++n) transfer(reader, 1, 42, 1, n, 1, 0);
    transfer(reader, 1, 42, 1, 5, 0, 0);
    transfer(reader, 1, 42, 2, 12, 1, 1);
    dimensions(reader, 0, 0, 1);
    dimensions(reader, 1200, 2667, 1);
    dimensions(reader, 1080, 2400, 0);
    dimensions(reader, 1200, 2672, 0);
    modal_cases(reader, writer);
    close(reader);
    close(writer);
    writer = shm_open(name, O_CREAT | O_EXCL | O_RDWR, 0600);
    reader = shm_open(name, O_RDONLY, 0);
    assert(writer >= 0 && reader >= 0 && !shm_unlink(name));
    assert(!ftruncate(writer, 2560 * 1600 * 4));
    dimensions(reader, 2560, 1600, 1);
    dimensions(reader, 4096, 1000, 1);
    dimensions(reader, 8191, 500, 0);
    dimensions(reader, 1600, 2560, 1);
    close(reader);
    close(writer);
    assert(descriptor_count() == baseline);
    puts("frame reader: base, panel, modal and layer transfers, isolation and recovery, zero descriptor delta");
}
