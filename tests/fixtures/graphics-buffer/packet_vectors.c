// What frame_reader.h answers to each packet, for the reader in Rust
// (packet_vectors.txt). A `packet` line has the marker, the rights and the body.
// The lines after it change that one: another marker, other rights, the first
// bytes only, or one word of the body.
#include <assert.h>
#include <stdio.h>
#include <sys/mman.h>
#include "../../../src/platforms/macos/frame_reader.h"

#define PRODUCER 42
#define BASE(w, h, n) (INT64_C(1) << 61 | (int64_t)(w) << 48 | (int64_t)(h) << 32 | (n))

typedef struct {
    uint8_t marker;
    const char *rights; // r and w with the pages of the memory, f for a file
    uint8_t body[4096];
    size_t length;
} Packet;

static int right(const char **text) {
    char kind = *(*text)++;
    int pages = 0;
    while (**text >= '0' && **text <= '9') pages = pages * 10 + *(*text)++ - '0';
    if (kind == 'f') return open("/dev/null", O_RDONLY);
    char name[32];
    static int serial;
    snprintf(name, sizeof(name), "/aether.pv.%d.%d", getpid(), serial++);
    int writer = shm_open(name, O_CREAT | O_EXCL | O_RDWR, 0600), reader = shm_open(name, O_RDONLY, 0);
    assert(writer >= 0 && reader >= 0 && !shm_unlink(name) && !ftruncate(writer, pages * 16384));
    close(kind == 'r' ? writer : reader);
    return kind == 'r' ? reader : writer;
}

static void bits(float value) {
    uint32_t raw;
    memcpy(&raw, &value, 4);
    printf(" %x", raw);
}

static void answer(const Packet *p) {
    int channel[2], rights[8], count = 0;
    assert(!socketpair(AF_UNIX, SOCK_STREAM, 0, channel));
    for (const char *text = p->rights; *text && *text != '-';) {
        rights[count++] = right(&text);
        if (*text == ',') ++text;
    }
    union { struct cmsghdr align; unsigned char bytes[CMSG_SPACE(sizeof(rights))]; } control = {0};
    uint8_t marker = p->marker;
    struct iovec data = {&marker, 1};
    struct msghdr msg = {.msg_iov = &data, .msg_iovlen = 1};
    if (count) {
        msg.msg_control = control.bytes;
        msg.msg_controllen = CMSG_SPACE(count * sizeof(int));
        struct cmsghdr *c = CMSG_FIRSTHDR(&msg);
        *c = (struct cmsghdr){.cmsg_len = CMSG_LEN(count * sizeof(int)), .cmsg_level = SOL_SOCKET, .cmsg_type = SCM_RIGHTS};
        memcpy(CMSG_DATA(c), rights, count * sizeof(int));
    }
    assert(sendmsg(channel[0], &msg, 0) == 1);
    for (int i = 0; i < count; ++i) close(rights[i]);
    assert(write(channel[0], p->body, p->length) == (ssize_t)p->length && !shutdown(channel[0], SHUT_WR));

    int64_t number = 0;
    AetherPanel panel;
    AetherIosurface ios;
    AetherLayers layers;
    int fd = aether_packet_layers(channel[1], PRODUCER, &number, &panel, &ios, &layers);
    printf(" =");
    if (fd == -1) printf(" -");
    else if (fd == -4) printf(" video %lld %lld", number >> 16, number & 65535);
    else if (fd == -7) printf(" prepare");
    else if (fd == -5)
        printf(" surface %lld %d %d %llx %u %u %u %u", number, panel.width, panel.height, ios.token, ios.slot, ios.gen,
               ios.bytes_per_row, ios.opaque);
    else if (fd == -6) {
        uint64_t hash = UINT64_C(0xcbf29ce484222325);
        for (uint32_t i = 0; i < layers.count; ++i) {
            // Nobody reads the crop of a color.
            if (layers.layer[i].flags == AETHER_LAYER_COLOR) memset(layers.layer[i].crop, 0, 16);
            const uint8_t *bytes = (const uint8_t *)&layers.layer[i];
            for (size_t n = 0; n < sizeof(AetherLayer); ++n) hash = (hash ^ bytes[n]) * UINT64_C(0x100000001b3);
        }
        printf(" layers %lld %d %d %u %llx", number, panel.width, panel.height, layers.count, hash);
    } else if (number < AETHER_PANEL_TAG) printf(" memory %lld %d %d", number, panel.width, panel.height);
    else {
        printf(" panel %llx %d %d %d", number, fd >= 0, panel.width, panel.height);
        bits(panel.x), bits(panel.y), bits(panel.scale), bits(panel.alpha);
        if (number >= AETHER_MODAL_TAG) {
            printf(" %u %d", panel.base_frame, panel.base_fd >= 0);
            bits(panel.dim);
        }
    }
    printf("\n");
    if (fd >= 0) close(fd);
    if (fd != -1 && panel.base_fd >= 0) close(panel.base_fd);
    close(channel[0]);
    close(channel[1]);
}

static void every(uint8_t marker, const char *rights, int64_t number, const void *rest, size_t size) {
    static const char *const others[] = {"-", "r1", "r2", "r15", "w15", "w2", "f", "r2,r2", "r2,r15", "r2,w15", "w2,r15",
                                         "r2,f", "r15,r15", "r2,r15,r2"};
    static const uint32_t words[] = {0, 1, 2, 3, 4, 41, 43, 100, 239, 240, 4095, 4096, 4097, 16384, 16385, 0x7fffffff,
                                     0x80000000, 0xffffffff, 0x20f000f0, 0x30000000, 0x40000000, 0x60000000, 0x7fc00000,
                                     0x7f800000, 0xff800000, 0x3f800000, 0x3f800001, 0xbf800000, 0x3f000000, 0x49742400,
                                     0x49742408,
                                     // The rows of a surface of 240 pixels.
                                     959, 960, 1216, 1217};
    Packet p = {.marker = marker, .rights = rights, .length = 12 + size};
    uint32_t pid = PRODUCER;
    memcpy(p.body, &pid, 4);
    memcpy(p.body + 4, &number, 8);
    memcpy(p.body + 12, rest, size);
    printf("packet %d %s ", marker, rights);
    for (size_t i = 0; i < p.length; ++i) printf("%02x", p.body[i]);
    answer(&p);
    for (int other = 0; other < 9; ++other) {
        if (other == marker) continue;
        Packet q = p;
        q.marker = (uint8_t)other;
        printf("marker %d", other);
        answer(&q);
    }
    for (size_t i = 0; i < sizeof(others) / sizeof(*others); ++i) {
        Packet q = p;
        q.rights = others[i];
        printf("rights %s", others[i]);
        answer(&q);
    }
    for (size_t length = 0; length < p.length; length += length < 40 ? 1 : 7) {
        Packet q = p;
        q.length = length;
        printf("cut %zu", length);
        answer(&q);
    }
    for (size_t at = 0; at < p.length / 4; ++at)
        for (size_t i = 0; i < sizeof(words) / sizeof(*words); ++i) {
            Packet q = p;
            memcpy(q.body + at * 4, &words[i], 4);
            printf("word %zu %x", at, words[i]);
            answer(&q);
        }
}

int main(void) {
    const int64_t panel = AETHER_PANEL_TAG + 7, modal = AETHER_MODAL_TAG + 7, slot = AETHER_PANEL_TAG | INT64_C(3) << 56 | 7;
    const AetherPanel pose = {.width = 100, .height = 50, .x = 10.5f, .y = -3, .scale = 1, .alpha = 0.75f, .base_frame = 5, .dim = 0.5f};
    AetherPanel move = pose, away = {.scale = 1, .base_frame = 5};
    move.width = move.height = 0;
    every(1, "r15", BASE(240, 240, 5), "", 0);
    every(1, "r2", panel, &pose, 24);
    every(1, "r2", slot, &pose, 24);
    every(2, "-", panel, &move, 24);
    every(2, "-", slot, &away, 24);
    every(3, "r2,r15", modal, &pose, 36);
    every(2, "-", modal, &move, 36);
    every(2, "-", modal, &away, 36);
    every(4, "-", INT64_C(1) << 32 | 16 << 16 | 9, "", 0);
    const AetherIosurface surface = {.token = 0x1122334455667788, .slot = 3, .gen = 9, .bytes_per_row = 1024, .opaque = 1};
    every(5, "-", BASE(240, 300, 6), &surface, sizeof(surface));
    struct __attribute__((packed)) { uint32_t count; AetherLayer layer[AETHER_LAYERS + 1]; } scene = {.count = 2};
    scene.layer[0] = (AetherLayer){.token = 7, .slot = 2, .gen = 1, .flags = AETHER_LAYER_OPAQUE, .frame = {-1.5f, 0, 240, 300},
                                   .clip = {0, 1, 240, 299}, .crop = {2, 3, 58, 77}, .alpha = 0.5f};
    scene.layer[1] = (AetherLayer){.flags = AETHER_LAYER_COLOR, .color = 0xff112233, .frame = {0, 0, 9, 9},
                                   .clip = {0, 0, 9, 9}, .alpha = 1};
    every(6, "-", BASE(240, 300, 6), &scene, 4 + 2 * sizeof(AetherLayer));
    // As many as fit, and one more.
    for (int i = 1; i <= AETHER_LAYERS; ++i) scene.layer[i] = scene.layer[0];
    for (scene.count = AETHER_LAYERS; scene.count <= AETHER_LAYERS + 1; ++scene.count) {
        Packet p = {.marker = 6, .rights = "-", .length = 16 + scene.count * sizeof(AetherLayer)};
        uint32_t pid = PRODUCER;
        int64_t number = BASE(240, 300, 6);
        memcpy(p.body, &pid, 4);
        memcpy(p.body + 4, &number, 8);
        memcpy(p.body + 12, &scene, p.length - 12);
        printf("packet 6 - ");
        for (size_t i = 0; i < p.length; ++i) printf("%02x", p.body[i]);
        answer(&p);
    }
    return 0;
}
