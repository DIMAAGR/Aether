// The ring of shared pictures, against the real provider: when a picture may
// be read, when its slot may be drawn again and what the app sees meanwhile.
// Arguments: the provider, the directory of the ANGLE libraries and how many
// samples the surface has, 0 for none.
#include <CoreFoundation/CoreFoundation.h>
#include <IOSurface/IOSurface.h>
#include <fcntl.h>
#include <mach/mach.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <GLES3/gl3.h>
#include "../../fixtures/egl_probe/wire.h"
#include "ops.h"

extern char **environ;
enum { SIZE = 2048, SUCCESS = 0x3000, BAD_ACCESS = 0x3002, BAD_MATCH = 0x3009, REGISTER = 0x41455448, RETIRE = 0x41455452 };
struct meta { uint64_t token; uint32_t slot, gen, width, height, row, opaque; };
static int channel;
static mach_port_t hub;
static unsigned int reply_words[(1 << 22) + 16], reply_size, context, surface;
static struct { struct meta meta; IOSurfaceRef surface; int retired; } known[64];
static int known_count;

#define CHECK(condition) do { if (!(condition)) { \
    fprintf(stderr, "shared_frames:%d: %s\n", __LINE__, #condition); exit(1); } } while (0)

static void all(int sending, void *data, size_t size) {
    for (char *p = data; size;) {
        ssize_t n = sending ? write(channel, p, size) : read(channel, p, size);
        CHECK(n > 0);
        p += n;
        size -= n;
    }
}
static void put(unsigned int op, const void *data, unsigned int size) {
    struct batch b = {8 + size, context, context ? surface : 0, context ? surface : 0};
    unsigned int head[] = {op, size};
    all(1, &b, sizeof(b));
    all(1, head, 8);
    if (size) all(1, (void *)data, size);
}
static unsigned int *ask(unsigned int op, const void *data, unsigned int size) {
    put(op, data, size);
    all(0, &reply_size, 4);
    CHECK(reply_size <= sizeof(reply_words));
    all(0, reply_words, reply_size);
    return reply_words;
}
#define WORDS(...) (unsigned int[]){__VA_ARGS__}, sizeof((unsigned int[]){__VA_ARGS__})

// What the hub of the runtime would receive.
static void drain(void) {
    for (;;) {
        union {
            struct { mach_msg_header_t hdr; struct meta meta; } note;
            struct { mach_msg_header_t hdr; mach_msg_body_t body; mach_msg_port_descriptor_t desc; struct meta meta; } slot;
            char room[256];
        } m = {0};
        if (mach_msg(&m.note.hdr, MACH_RCV_MSG | MACH_RCV_TIMEOUT, 0, sizeof(m), hub, 0, 0) != KERN_SUCCESS) return;
        if (m.note.hdr.msgh_id == RETIRE) {
            int found = 0;
            for (int i = 0; i < known_count; ++i)
                if (known[i].meta.gen == m.note.meta.gen && known[i].meta.token == m.note.meta.token) ++known[i].retired, ++found;
            CHECK(found == 1);
            continue;
        }
        CHECK(m.note.hdr.msgh_id == REGISTER && known_count < 64);
        known[known_count].meta = m.slot.meta;
        known[known_count].surface = IOSurfaceLookupFromMachPort(m.slot.desc.name);
        CHECK(known[known_count].surface);
        mach_port_deallocate(mach_task_self(), m.slot.desc.name);
        ++known_count;
    }
}
struct name { unsigned int low, high, packed; };
static int find(struct name name) {
    for (int i = 0; i < known_count; ++i) {
        if (known[i].meta.token != ((uint64_t)name.high << 32 | name.low) || known[i].meta.gen != name.packed >> 16) continue;
        CHECK(known[i].meta.slot == (name.packed & 0xffff) && known[i].meta.slot < 4);
        return i;
    }
    CHECK(!"registered");
    return -1;
}
static int late;
static unsigned int swap(struct name returned, struct name *out) {
    unsigned int *r = ask(OP_SWAP_IOSURFACE, WORDS(surface, SIZE, SIZE, 1, returned.low, returned.high, returned.packed));
    CHECK(reply_size == 16);
    *out = (struct name){r[1], r[2], r[3]};
    unsigned int status = r[0];
    if (status != SUCCESS) return status;
    // The name is out, so the GPU owes this picture nothing. The kernel usually
    // says so within 0.1 ms, and was seen to take 1.07 ms once in 360 pictures.
    // Without a fence it takes the 3 to 5 ms of the frame, in four to seven
    // pictures of every run. main() judges the count.
    drain();
    IOSurfaceRef named = known[find(*out)].surface;
    uint64_t since = clock_gettime_nsec_np(CLOCK_UPTIME_RAW), took = 0;
    while (IOSurfaceIsInUse(named)) CHECK((took = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - since) < 1000000000);
    late += took > 1000000;
    return status;
}
// Row 0 is the bottom of the picture.
static unsigned int pixel(struct name name, int y) {
    IOSurfaceRef from = known[find(name)].surface;
    CHECK(!IOSurfaceLock(from, kIOSurfaceLockReadOnly, NULL));
    const char *base = IOSurfaceGetBaseAddress(from);
    unsigned int value = *(const unsigned int *)(base + y * IOSurfaceGetBytesPerRow(from) + 40);
    IOSurfaceUnlock(from, kIOSurfaceLockReadOnly, NULL);
    return value & 0xffffff;
}
// Red in the upper half says which frame it is.
static void draw(int number) {
    float upper[] = {number / 255.f, 0, 0, 1}, lower[] = {0, 0, 1, 1};
    put(OP_glEnable, WORDS(GL_SCISSOR_TEST));
    put(OP_glScissor, WORDS(0, SIZE / 2, SIZE, SIZE / 2));
    put(OP_glClearColor, upper, 16);
    // Many passes, so that a picture named too early is still incomplete.
    for (int i = 0; i < 200; ++i) put(OP_glClear, WORDS(GL_COLOR_BUFFER_BIT));
    put(OP_glScissor, WORDS(0, 0, SIZE, SIZE / 2));
    put(OP_glClearColor, lower, 16);
    put(OP_glClear, WORDS(GL_COLOR_BUFFER_BIT));
}
static unsigned int integer(unsigned int name) {
    unsigned int *r = ask(OP_glGetIntegerv, WORDS(name));
    CHECK(r[0] == 4);
    return r[1];
}
static void select_context(unsigned int id) {
    context = 0;
    CHECK(ask(OP_MAKE_CURRENT, WORDS(id, surface, surface, 0))[0] == SUCCESS);
    context = id;
}

// What the window does once a frame is on the screen.
static void present(struct name name) {
    IOSurfaceRef surface = known[find(name)].surface;
    CFTypeRef frame = IOSurfaceCopyValue(surface, CFSTR("aether.frame"));
    CHECK(frame);
    IOSurfaceSetValue(surface, CFSTR("aether.shown"), frame);
    CFRelease(frame);
}
// Whatever stands for the surface, a new context draws on all of it.
static void starts_with_surface(void) {
    for (int i = 0; i < 2; ++i) {
        unsigned int *r = ask(OP_glGetIntegerv, WORDS(i ? GL_SCISSOR_BOX : GL_VIEWPORT));
        CHECK(r[0] == 16 && !r[1] && !r[2] && r[3] == SIZE && r[4] == SIZE);
    }
}

int main(int argc, char **argv) {
    CHECK(argc == 4);
    unsigned int samples = atoi(argv[3]), config = 0;
    int pair[2];
    CHECK(!socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
    // The provider ends when this end closes. It must not hold a copy.
    fcntl(pair[0], F_SETFD, FD_CLOEXEC);
    signal(SIGPIPE, SIG_IGN);
    alarm(60);
    CHECK(!mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &hub));
    CHECK(!mach_port_insert_right(mach_task_self(), hub, hub, MACH_MSG_TYPE_MAKE_SEND));
    mach_port_limits_t limits = {.mpl_qlimit = 256};
    mach_port_set_attributes(mach_task_self(), hub, MACH_PORT_LIMITS_INFO, (mach_port_info_t)&limits, MACH_PORT_LIMITS_INFO_COUNT);
    mach_port_t ports[3] = {0, 0, hub}, none[3] = {0};
    char fd[16];
    snprintf(fd, sizeof(fd), "%d", pair[1]);
    char *arguments[] = {argv[1], fd, "--zephyr=2500,1500,250,8,65536", "--iosurface", "--stats", NULL};
    posix_spawn_file_actions_t actions;
    posix_spawn_file_actions_init(&actions);
    posix_spawn_file_actions_addchdir_np(&actions, argv[2]);
    pid_t pid;
    int status;
    // Without the port the provider refuses to start.
    CHECK(!posix_spawn(&pid, argv[1], &actions, NULL, arguments, environ));
    CHECK(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 7);
    CHECK(!mach_ports_register(mach_task_self(), ports, 3));
    CHECK(!posix_spawn(&pid, argv[1], &actions, NULL, arguments, environ));
    mach_ports_register(mach_task_self(), none, 3);
    close(pair[1]);
    channel = pair[0];

    all(1, "D", 1);
    CHECK(ask(OP_HELLO, WORDS(WIRE_REVISION))[0] == WIRE_REVISION);
    CHECK(ask(OP_CAPABILITIES, NULL, 0)[0] == CAP_IOSURFACE);
    unsigned int *r = ask(OP_CONFIGS, NULL, 0);
    enum { SAMPLES = 16 }; // where EGL_SAMPLES is in a configuration
    while (config < r[0] && r[1 + config * CONFIG_FIELDS + SAMPLES] != samples) ++config;
    CHECK(config < r[0]);
    r = ask(OP_CREATE_CONTEXT, WORDS(0, 0, 3));
    unsigned int first = r[1];
    CHECK(r[0] == SUCCESS);
    r = ask(OP_CREATE_CONTEXT, WORDS(0, 0, 3));
    CHECK(r[0] == SUCCESS);
    unsigned int second = r[1];
    r = ask(OP_CREATE_SURFACE, WORDS(config, SIZE, SIZE));
    CHECK(r[0] == SUCCESS);
    surface = r[1];
    select_context(first);
    starts_with_surface();
    CHECK(ask(OP_ENABLE_IOSURFACE, WORDS(surface, 1))[0] == SUCCESS);

    // The app still has the default framebuffer, with the samples it asked for.
    CHECK(integer(GL_SAMPLES) == samples);
    CHECK(integer(GL_DRAW_FRAMEBUFFER_BINDING) == 0 && integer(GL_READ_FRAMEBUFFER_BINDING) == 0);
    CHECK(integer(GL_READ_BUFFER) == GL_BACK && integer(GL_DRAW_BUFFER0) == GL_BACK);
    put(OP_glDrawBuffers, WORDS(1, 4, GL_BACK));
    CHECK(ask(OP_glGetError, NULL, 0)[0] == GL_NO_ERROR);
    put(OP_glFramebufferRenderbuffer, WORDS(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, 0));
    CHECK(ask(OP_glGetError, NULL, 0)[0] == GL_INVALID_OPERATION);

    // Three buffers hold pictures. Each is whole when its name arrives.
    struct name nobody = {0}, shown[8], other;
    for (int i = 0; i < 3; ++i) {
        draw(50 + i);
        CHECK(swap(nobody, &shown[i]) == SUCCESS);
        CHECK(pixel(shown[i], SIZE - 1) == (unsigned int)(50 + i) << 16 && pixel(shown[i], 0) == 0x0000ff);
    }
    CHECK(shown[0].packed != shown[1].packed && shown[1].packed != shown[2].packed && shown[0].packed != shown[2].packed);
    // A slow consumer returned none. The fourth goes as pixels and the three stay.
    draw(60);
    CHECK(swap(nobody, &other) == BAD_ACCESS);
    // Names of nothing give nothing back.
    CHECK(swap((struct name){shown[0].low ^ 2, shown[0].high, shown[0].packed}, &other) == BAD_ACCESS);
    CHECK(swap((struct name){shown[0].low, shown[0].high, shown[0].packed + 65536 * 9}, &other) == BAD_ACCESS);
    CHECK(swap((struct name){shown[0].low, shown[0].high, 0xffff}, &other) == BAD_ACCESS);
    r = ask(OP_SWAP, WORDS(surface, SIZE, SIZE));
    CHECK(r[0] == SUCCESS && reply_size == 4 + SIZE * SIZE * 4);
    CHECK((r[1] & 0xffffff) == 60 && (r[SIZE * SIZE] & 0xffffff) == 0xff0000);
    for (int i = 0; i < 3; ++i) CHECK(pixel(shown[i], SIZE - 1) == (unsigned int)(50 + i) << 16);
    // The second came back: its slot is drawn next, and only that one.
    draw(70);
    put(OP_glFlush, NULL, 0); // this one leaves by itself, with work in flight
    CHECK(swap(shown[1], &shown[3]) == SUCCESS);
    draw(71);
    CHECK(pixel(shown[0], SIZE - 1) == 50 << 16 && pixel(shown[2], SIZE - 1) == 52 << 16 && pixel(shown[3], SIZE - 1) == 70 << 16);
    CHECK(swap(shown[0], &shown[4]) == SUCCESS && shown[4].packed == shown[1].packed);

    // The app reads its own picture through the buffer, from top to bottom.
    r = ask(OP_READ_IOSURFACE, WORDS(shown[4].low, shown[4].high, shown[4].packed, SIZE, SIZE));
    CHECK(r[0] == 1 && r[1] == (0xff000000 | 71) && r[SIZE * SIZE] == 0xffff0000);
    CHECK(ask(OP_READ_IOSURFACE, WORDS(shown[4].low ^ 2, shown[4].high, shown[4].packed, SIZE, SIZE))[0] == 0);
    CHECK(ask(OP_READ_IOSURFACE, WORDS(shown[4].low, shown[4].high, shown[4].packed, SIZE, SIZE - 1))[0] == 0);

    // Another context goes on with the same picture.
    draw(80);
    select_context(second);
    CHECK(integer(GL_FRAMEBUFFER_BINDING) == 0);
    starts_with_surface();
    CHECK(swap(shown[2], &shown[5]) == SUCCESS && pixel(shown[5], SIZE - 1) == 80 << 16);
    select_context(first);

    // The same on OpenGL ES 2, which has other names for some of it. What the
    // app left on, as the scissor of draw(), neither cuts the picture nor goes.
    context = 0;
    r = ask(OP_CREATE_CONTEXT, WORDS(0, 0, 2));
    CHECK(r[0] == SUCCESS);
    select_context(r[1]);
    draw(85);
    CHECK(swap(shown[3], &shown[6]) == SUCCESS && ask(OP_glGetError, NULL, 0)[0] == GL_NO_ERROR);
    CHECK(pixel(shown[6], SIZE - 1) == 85 << 16 && pixel(shown[6], 0) == 0x0000ff);
    CHECK(integer(GL_FRAMEBUFFER_BINDING) == 0 && integer(GL_SCISSOR_TEST) == 1);
    select_context(first);
    CHECK(swap(shown[6], &shown[3]) == SUCCESS);

    // OpenGL ES 1 has no framebuffer objects: it draws on a whole surface, and
    // its frames go as pixels.
    context = 0;
    r = ask(OP_CREATE_CONTEXT, WORDS(0, 0, 1));
    CHECK(r[0] == SUCCESS);
    select_context(r[1]);
    float plain[] = {0, 1, 0, 1};
    put(OP_glClearColor, plain, 16);
    put(OP_glClear, WORDS(GL_COLOR_BUFFER_BIT));
    CHECK(swap(nobody, &other) == BAD_MATCH);
    r = ask(OP_SWAP, WORDS(surface, SIZE, SIZE));
    CHECK(r[0] == SUCCESS && (r[1] & 0xffffff) == 0x00ff00 && (r[SIZE * SIZE] & 0xffffff) == 0x00ff00);
    select_context(first);
    CHECK(integer(GL_DRAW_FRAMEBUFFER_BINDING) == 0 && ask(OP_glGetError, NULL, 0)[0] == GL_NO_ERROR);

    // Buffers that never come back do not keep pixels on the slow path.
    drain();
    int before = known_count, recovered = 0;
    for (int i = 0; i < 20 && !recovered; ++i) {
        draw(90 + i);
        if (swap(nobody, &other) == SUCCESS) recovered = i;
        else ask(OP_SWAP, WORDS(surface, SIZE, SIZE));
    }
    draw(0); // the next picture is made once the app draws
    ask(OP_glGetError, NULL, 0);
    drain();
    CHECK(recovered && known_count > before);
    CHECK(pixel(shown[5], SIZE - 1) == 80 << 16); // kept by whoever shows it

    // Nobody draws, so only the picture on the screen stays.
    int waited = 0;
    CHECK(swap(other, &shown[6]) == SUCCESS);
    for (int turn = 0; turn < 2; ++turn) {
        if (turn) draw(120); // and here also the picture that the app began
        sleep(3);
        drain();
        int live = 0;
        for (int i = 0; i < known_count; ++i) live += !known[i].retired;
        CHECK(live == 1 + turn && !known[find(shown[6])].retired);
        waited = known_count;
        if (!turn) {
            CHECK(integer(GL_DRAW_FRAMEBUFFER_BINDING) == 0 && integer(GL_READ_BUFFER) == GL_BACK);
            draw(119);
        }
        CHECK(swap(shown[6], &shown[7]) == SUCCESS && pixel(shown[7], SIZE - 1) == (unsigned int)(119 + turn) << 16);
        // The second time the picture that came back is drawn again.
        CHECK(pixel(shown[7], 0) == 0x0000ff && (known_count > waited) == !turn);
        shown[6] = shown[7];
    }
    CHECK(ask(OP_glGetError, NULL, 0)[0] == GL_NO_ERROR);

    // An app with three buffers that draws now and then. The window says what
    // it shows, so two pictures are enough, and the one on screen stays whole
    // also when a buffer comes back with the name of an earlier frame.
    struct name held[3] = {shown[6], nobody, nobody}, on_screen = shown[6];
    int on_screen_is = 120, used = 0, most = 0;
    for (int i = 0; i < 24; ++i) {
        draw(130 + i);
        ask(OP_glGetError, NULL, 0);
        CHECK(pixel(on_screen, SIZE - 1) == (unsigned int)on_screen_is << 16);
        CHECK(swap(held[(i + 1) % 3], &other) == SUCCESS);
        CHECK(pixel(other, SIZE - 1) == (unsigned int)(130 + i) << 16);
        CHECK(pixel(on_screen, SIZE - 1) == (unsigned int)on_screen_is << 16);
        held[(i + 1) % 3] = other;
        if (!i) continue; // two frames at once need a third picture for a while
        present(other);
        on_screen = other;
        on_screen_is = 130 + i;
        if (i > 3) used |= 1 << (other.packed & 0xffff);
        if (i == 2) { drain(); most = 0; for (int k = 0; k < known_count; ++k) most += !known[k].retired; }
        usleep(200000);
    }
    drain();
    int live = 0;
    for (int i = 0; i < known_count; ++i) live += !known[i].retired;
    CHECK(__builtin_popcount(used) == 2 && live == 2 && most == 3);
    // Neither a buffer with an old name nor what the window said about an
    // earlier frame gives away the picture on the screen.
    draw(160);
    CHECK((held[1].packed & 0xffff) == (on_screen.packed & 0xffff) && swap(held[1], &shown[1]) == SUCCESS);
    draw(162);
    ask(OP_glGetError, NULL, 0);
    CHECK(pixel(on_screen, SIZE - 1) == (unsigned int)on_screen_is << 16 && pixel(shown[1], SIZE - 1) == 160 << 16);
    IOSurfaceSetValue(known[find(shown[1])].surface, CFSTR("aether.shown"), kCFBooleanTrue);
    draw(161);
    ask(OP_glGetError, NULL, 0);
    CHECK(pixel(on_screen, SIZE - 1) == (unsigned int)on_screen_is << 16 && pixel(shown[1], SIZE - 1) == 160 << 16);
    CHECK(swap(nobody, &shown[2]) == SUCCESS && shown[2].packed != on_screen.packed && shown[2].packed != shown[1].packed);

    // Another size is another set of pictures, and the old set is retired.
    before = known_count;
    put(OP_RESIZE_SURFACE, WORDS(surface, SIZE + 16, SIZE));
    CHECK(swap(nobody, &other) == BAD_MATCH);
    drain();
    CHECK(known_count > before && known[known_count - 1].meta.width == SIZE + 16);
    for (int i = 0; i < before; ++i) CHECK(known[i].retired == 1);
    context = 0;
    put(OP_DESTROY_SURFACE, WORDS(surface));
    ask(OP_CAPABILITIES, NULL, 0);
    drain();
    for (int i = 0; i < known_count; ++i) CHECK(known[i].retired == 1);

    close(channel);
    CHECK(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 0);
    CHECK(late < 3);
    printf("shared frames: %u samples, %d surfaces, recovered after %d frames without a return\n", samples, known_count, recovered);
    return 0;
}
