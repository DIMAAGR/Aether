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

static void transfer_packet(AetherPanel *meta, int reader, unsigned rights, uint32_t pid, int64_t number,
                     size_t length, int end, int accepted) {
    int channel[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, channel) == 0);
    uint8_t marker = 1;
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
        memcpy(CMSG_DATA(c) + n * sizeof(int), &reader, sizeof(reader));
    int baseline = descriptor_count();
    assert(sendmsg(channel[0], &msg, 0) == 1);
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

int main(void) {
    alarm(10);
    panel_update(42, 0, 37, -3);
    panel_update(43, 0, 37, -1);
    panel_update(42, 1, 37, -1);
    for (int n = 1; n < 37; ++n) panel_update(42, 0, n, -1);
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
    dimensions(reader, 1200, 2668, 0);
    close(reader);
    close(writer);
    assert(descriptor_count() == baseline);
    puts("frame reader: 24 transfers, isolation and recovery, zero descriptor delta");
}
