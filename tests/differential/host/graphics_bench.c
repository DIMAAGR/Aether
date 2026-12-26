// Cost of each stage of the graphics path, without Android and without a
// window: the GLES driver of the guest runs on the host against the provider
// that ships. The same frames go through Legacy (pixels on the socket) and
// Zephyr (shared pictures). It opens nothing on the screen.
//
// usage: graphics_bench PROVIDER LIBRARIES legacy|zephyr CASE WIDTH HEIGHT FRAMES PACE_HZ
// One line of JSON per run. PACE_HZ 0 draws as fast as it can. A real app is
// paced, and then the clocks of the Mac are lower.
#include "window/shim.h"
#include "../../fixtures/egl_probe/display.c"
#include <CoreFoundation/CoreFoundation.h>
#include <IOSurface/IOSurface.h>
#include <libproc.h>
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <math.h>
#include <signal.h>
#include <stdarg.h>
#include <spawn.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#undef socket
#undef connect

extern char **environ;
int test_socket_fd = -1;
enum { BUFFERS = 3, WARM = 30, REGISTER = 0x41455448, KNOWN = 64 };
static int zephyr, turn;
static pid_t provider;
static mach_port_t hub;
static AHardwareBuffer ring[BUFFERS];
static AHardwareBuffer *last;
struct meta { uint64_t token; uint32_t slot, gen, width, height, row, opaque; };
static struct { struct meta meta; IOSurfaceRef surface; } known[KNOWN];
static int known_count;

#define CHECK(e) do { if (!(e)) { fprintf(stderr, "graphics_bench:%d: %s (egl %#x)\n", __LINE__, #e, eglGetError()); \
    if (provider > 0) kill(provider, SIGKILL); exit(1); } } while (0)

static ANativeWindowBuffer *as_buffer(AHardwareBuffer *b) { return (ANativeWindowBuffer *)b; }
// Three buffers in turn, as an app has. Their content stays, since the tag of
// a shared picture travels in it.
int ANativeWindow_dequeueBuffer(ANativeWindow *w, ANativeWindowBuffer **b, int *fence) {
    AHardwareBuffer *h = &ring[turn++ % BUFFERS];
    if (!h->bytes) {
        *h = (AHardwareBuffer){w->width, w->height, (w->width + 3) & ~3, w->format ? w->format : 1, NULL, 0};
        h->bytes = calloc((size_t)h->stride * h->height, 4);
    }
    *b = as_buffer(h);
    *fence = -1;
    return 0;
}
int ANativeWindow_queueBuffer(ANativeWindow *w, ANativeWindowBuffer *b, int f) { (void)f; ++w->queued; last = (AHardwareBuffer *)b; return 0; }
int ANativeWindow_cancelBuffer(ANativeWindow *w, ANativeWindowBuffer *b, int f) { (void)b; (void)f; ++w->cancelled; return 0; }
int ANativeWindow_setUsage(ANativeWindow *w, uint64_t usage) { (void)w; (void)usage; return 0; }
int ANativeWindow_setBuffersFormat(ANativeWindow *w, int32_t format) { w->format = format; return 0; }
int ANativeWindow_query(const ANativeWindow *w, int what, int *value) {
    *value = what == QUERY_DEFAULT_WIDTH ? w->width : w->height;
    return 0;
}
AHardwareBuffer *ANativeWindowBuffer_getHardwareBuffer(ANativeWindowBuffer *b) { return (AHardwareBuffer *)b; }

// Says that a compositor reads the buffers, which is when Zephyr shares them.
static int perform(ANativeWindow *w, int what, ...) {
    (void)w;
    if (what != GET_CONSUMER_USAGE64) return -1;
    va_list list;
    va_start(list, what);
    *va_arg(list, uint64_t *) = AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY | AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE;
    va_end(list);
    return 0;
}

static double now(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6; }

static void start(const char *path, const char *libraries) {
    int pair[2];
    CHECK(!socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
    fcntl(pair[0], F_SETFD, FD_CLOEXEC);
    test_socket_fd = pair[0];
    if (zephyr) {
        CHECK(!mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &hub));
        CHECK(!mach_port_insert_right(mach_task_self(), hub, hub, MACH_MSG_TYPE_MAKE_SEND));
        mach_port_limits_t limits = {.mpl_qlimit = 256};
        mach_port_set_attributes(mach_task_self(), hub, MACH_PORT_LIMITS_INFO, (mach_port_info_t)&limits, MACH_PORT_LIMITS_INFO_COUNT);
        mach_port_t ports[3] = {0, 0, hub};
        CHECK(!mach_ports_register(mach_task_self(), ports, 3));
    }
    posix_spawn_file_actions_t actions;
    posix_spawn_file_actions_init(&actions);
    posix_spawn_file_actions_addchdir_np(&actions, libraries);
    char fd[16];
    snprintf(fd, sizeof(fd), "%d", pair[1]);
    char *shared[] = {(char *)path, fd, "--zephyr=2500,1500,250,8,65536", "--iosurface", NULL};
    char *pixels[] = {(char *)path, fd, NULL};
    CHECK(!posix_spawn(&provider, path, &actions, NULL, zephyr ? shared : pixels, environ));
    if (zephyr) {
        mach_port_t none[3] = {0};
        mach_ports_register(mach_task_self(), none, 3);
    }
    close(pair[1]);
}

// Receives the pictures that the hub of the runtime would.
static void drain(void) {
    for (;;) {
        union {
            struct { mach_msg_header_t hdr; mach_msg_body_t body; mach_msg_port_descriptor_t desc; struct meta meta; } slot;
            mach_msg_header_t hdr;
            char room[256];
        } m = {0};
        if (mach_msg(&m.hdr, MACH_RCV_MSG | MACH_RCV_TIMEOUT, 0, sizeof(m), hub, 0, 0) != KERN_SUCCESS) return;
        if (m.hdr.msgh_id != REGISTER) continue;
        CHECK(known_count < KNOWN);
        known[known_count].meta = m.slot.meta;
        known[known_count].surface = IOSurfaceLookupFromMachPort(m.slot.desc.name);
        CHECK(known[known_count].surface);
        mach_port_deallocate(mach_task_self(), m.slot.desc.name);
        ++known_count;
    }
}

// The pixel in the middle of the last frame, wherever the frame is.
static unsigned int middle(void) {
    unsigned int value, name[4];
    uint64_t magic;
    memcpy(&magic, last->bytes, 8);
    if (!zephyr) {
        memcpy(&value, last->bytes + 4 * ((size_t)last->height / 2 * last->stride + last->width / 2), 4);
        return value;
    }
    // A frame that fell back to pixels would measure the wrong engine.
    CHECK(magic == AETHER_IOSURFACE_MAGIC);
    memcpy(name, last->bytes + 8, 16);
    drain();
    for (int i = 0; i < known_count; ++i) {
        if (known[i].meta.token != ((uint64_t)name[1] << 32 | name[0]) || known[i].meta.gen != name[3]) continue;
        IOSurfaceRef from = known[i].surface;
        CHECK(!IOSurfaceLock(from, kIOSurfaceLockReadOnly, NULL));
        const char *base = IOSurfaceGetBaseAddress(from);
        memcpy(&value, base + last->height / 2 * IOSurfaceGetBytesPerRow(from) + last->width / 2 * 4, 4);
        IOSurfaceUnlock(from, kIOSurfaceLockReadOnly, NULL);
        return value;
    }
    CHECK(!"registered");
    return 0;
}

static struct rusage_info_v4 usage(pid_t pid) {
    struct rusage_info_v4 u = {0};
    CHECK(!proc_pid_rusage(pid, RUSAGE_INFO_V4, (rusage_info_t *)&u));
    return u;
}
static double cpu_ms(struct rusage_info_v4 a, struct rusage_info_v4 b) {
    static mach_timebase_info_data_t base;
    if (!base.denom) mach_timebase_info(&base);
    return (double)(b.ri_user_time - a.ri_user_time + b.ri_system_time - a.ri_system_time) * base.numer / base.denom / 1e6;
}

static const char VERTEX[] = "#version 300 es\nin vec2 position; uniform vec4 place; out vec2 at;\n"
    "void main() { at = position * .5 + .5; gl_Position = vec4(position * place.xy + place.zw, 0., 1.); }";
static const char PLAIN[] = "#version 300 es\nprecision mediump float; uniform vec4 color; out vec4 result;\n"
    "void main() { result = color; }";
static const char TEXTURED[] = "#version 300 es\nprecision mediump float; uniform vec4 color; uniform sampler2D image; in vec2 at; out vec4 result;\n"
    "void main() { result = texture(image, at) * color; }";
static GLint place, color;
static GLuint build(const char *fragment) {
    GLuint p = glCreateProgram();
    const char *sources[] = {VERTEX, fragment};
    for (int i = 0; i < 2; ++i) {
        GLuint s = glCreateShader(i ? GL_FRAGMENT_SHADER : GL_VERTEX_SHADER);
        glShaderSource(s, 1, &sources[i], NULL);
        glCompileShader(s);
        glAttachShader(p, s);
    }
    glBindAttribLocation(p, 0, "position");
    glLinkProgram(p);
    GLint ok = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    CHECK(ok);
    glUseProgram(p);
    place = glGetUniformLocation(p, "place");
    color = glGetUniformLocation(p, "color");
    return p;
}

// What one frame does. `load` is the number after the name of the case.
static void work(const char *kind, int load, int frame, unsigned char *texels) {
    glClearColor(frame % 7 / 7.f, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    if (!strcmp(kind, "calls")) { // many small things, as a list of text and icons
        for (int i = 0; i < load; ++i) {
            glUniform4f(place, .01f, .01f, (i % 100) / 50.f - 1, (i / 100 % 100) / 50.f - 1);
            glUniform4f(color, 0, 1, (i & 15) / 15.f, 1);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        }
    } else if (!strcmp(kind, "client")) { // the same, with the vertices in the memory of the app
        glUniform4f(place, 1, 1, 0, 0);
        glUniform4f(color, 0, 1, 0, 1);
        glBindVertexArray(0);
        glBindBuffer(GL_ARRAY_BUFFER, 0);
        glEnableVertexAttribArray(0);
        for (int i = 0; i < load; ++i) {
            float l = (i % 100) / 50.f - 1, b = (i / 100 % 100) / 50.f - 1;
            const float quad[] = {l, b, l + .02f, b, l, b + .02f, l + .02f, b + .02f};
            glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, quad);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        }
    } else if (!strcmp(kind, "gets")) { // questions, each of which can cost a round trip
        for (int i = 0; i < load; ++i) {
            GLint value;
            glGetIntegerv(GL_MAX_TEXTURE_SIZE, &value);
        }
    } else if (!strcmp(kind, "errors")) {
        for (int i = 0; i < load; ++i) CHECK(glGetError() == GL_NO_ERROR);
    } else if (!strcmp(kind, "layers")) { // blended over the whole window
        glUniform4f(place, 1, 1, 0, 0);
        for (int i = 0; i < load; ++i) {
            glUniform4f(color, 0, 0, i & 1, .1f);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        }
    } else if (!strcmp(kind, "upload")) { // a new square picture each frame, as video and photos
        texels[frame % (load * load) * 4] ^= 0xff;
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, load, load, GL_RGBA, GL_UNSIGNED_BYTE, texels);
        glUniform4f(place, 1, 1, 0, 0);
        glUniform4f(color, 1, 1, 1, 1);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    } else if (!strcmp(kind, "programs")) { // new effects in the middle of an animation
        for (int i = 0; i < load; ++i) {
            char source[512];
            snprintf(source, sizeof(source), "#version 300 es\nprecision highp float; uniform vec4 color; in vec2 at; out vec4 result;\n"
                "void main() { result = color * sin(at.x * %d.%d); }", getpid() % 9973, frame * load + i);
            GLuint p = build(source);
            glUniform4f(place, .1f, .1f, 0, 0);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
            glDeleteProgram(p);
        }
    }
}

static int ascending(const void *a, const void *b) { double x = *(double *)a - *(double *)b; return (x > 0) - (x < 0); }
static void line(const char *name, double *v, int n) {
    qsort(v, n, sizeof(double), ascending);
    printf(",\"%s\":[%.3f,%.3f,%.3f,%.3f]", name, v[n / 2], v[n * 95 / 100], v[n * 99 / 100], v[n - 1]);
}

int main(int argc, char **argv) {
    CHECK(argc == 9);
    zephyr = !strcmp(argv[3], "zephyr");
    CHECK(zephyr || !strcmp(argv[3], "legacy"));
    char kind[16] = "";
    int load = 0, width = atoi(argv[5]), height = atoi(argv[6]), frames = atoi(argv[7]);
    double pace = atof(argv[8]);
    CHECK(sscanf(argv[4], "%15[a-z]%d", kind, &load) >= 1);
    CHECK(!strcmp(kind, "clear") || (load > 0 && (!strcmp(kind, "calls") || !strcmp(kind, "client") || !strcmp(kind, "gets") || !strcmp(kind, "errors") ||
        !strcmp(kind, "layers") || (!strcmp(kind, "upload") && load <= 4096) || !strcmp(kind, "programs"))));
    CHECK(width > 0 && height > 0 && width <= 4096 && height <= 4096 && frames > 0 && frames <= 100000 && pace >= 0);
    signal(SIGPIPE, SIG_IGN);
    alarm(300);
    double opened = now();
    start(argv[1], argv[2]);
    EGLint major, minor, n;
    EGLDisplay d = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    CHECK(d && eglInitialize(d, &major, &minor));
    EGLint wanted[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_ALPHA_SIZE, 8,
        EGL_STENCIL_SIZE, 8, EGL_NONE}, version[] = {EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE};
    EGLConfig config;
    CHECK(eglChooseConfig(d, wanted, &config, 1, &n) && n == 1);
    ANativeWindow window = {.width = width, .height = height};
    struct window_hooks hooks = {.magic = WINDOW_MAGIC, .version = sizeof(hooks), .perform = perform};
    _Static_assert(sizeof(hooks) == sizeof(window.hooks), "the hooks of the window");
    memcpy(window.hooks, &hooks, sizeof(hooks));
    EGLContext c = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
    EGLSurface s = eglCreateWindowSurface(d, config, &window, NULL);
    CHECK(c && s && eglMakeCurrent(d, s, s, c));

    static const GLfloat corners[] = {-1, -1, 1, -1, -1, 1, 1, 1};
    GLuint buffer, texture;
    glGenBuffers(1, &buffer);
    glBindBuffer(GL_ARRAY_BUFFER, buffer);
    glBufferData(GL_ARRAY_BUFFER, sizeof(corners), corners, GL_STATIC_DRAW);
    glEnableVertexAttribArray(0);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, NULL);
    int upload = !strcmp(kind, "upload");
    unsigned char *texels = NULL;
    if (upload) {
        texels = malloc((size_t)load * load * 4);
        for (size_t i = 0; i < (size_t)load * load * 4; ++i) texels[i] = (unsigned char)(i * 2654435761u >> 24);
        glGenTextures(1, &texture);
        glBindTexture(GL_TEXTURE_2D, texture);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, load, load, 0, GL_RGBA, GL_UNSIGNED_BYTE, texels);
    }
    build(upload ? TEXTURED : PLAIN);
    if (!strcmp(kind, "layers")) {
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    }

    double *submit = calloc(frames, sizeof(double)), *swap = calloc(frames, sizeof(double)), *total = calloc(frames, sizeof(double));
    double first = 0, begun = 0;
    struct rusage_info_v4 before = {0}, own = {0};
    uint64_t peak = 0;
    for (int i = -WARM; i < frames; ++i) {
        if (!i) { before = usage(provider); own = usage(getpid()); begun = now(); }
        double start = now();
        work(kind, load, i + WARM, texels);
        double sent = now();
        CHECK(eglSwapBuffers(d, s));
        double end = now();
        if (zephyr) drain();
        if (i == -WARM) first = end - opened;
        if (i < 0) continue;
        submit[i] = sent - start;
        swap[i] = end - sent;
        total[i] = end - start;
        if (!(i & 15)) { uint64_t size = usage(provider).ri_phys_footprint; if (size > peak) peak = size; }
        if (pace > 0) {
            double rest = begun + (floor((now() - begun) * pace / 1e3) + 1) * 1e3 / pace - now();
            if (rest > 0) usleep((useconds_t)(rest * 1e3));
        }
    }
    double lasted = now() - begun, theirs = cpu_ms(before, usage(provider)), mine = cpu_ms(own, usage(getpid()));
    // The frames were real ones, in the engine asked for.
    CHECK(glGetError() == GL_NO_ERROR);
    glDisable(GL_BLEND);
    glClearColor(0, 1, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(eglSwapBuffers(d, s) && middle() == 0xff00ff00u && !window.cancelled);
    CHECK(window.queued == frames + WARM + 1);
    printf("{\"engine\":\"%s\",\"case\":\"%s\",\"width\":%d,\"height\":%d,\"frames\":%d,\"pace\":%g,\"first_ms\":%.1f,\"per_second\":%.1f",
        argv[3], argv[4], width, height, frames, pace, first, frames * 1e3 / lasted);
    line("submit_ms", submit, frames);
    line("swap_ms", swap, frames);
    line("total_ms", total, frames);
    printf(",\"provider_cpu_ms\":%.3f,\"driver_cpu_ms\":%.3f,\"provider_peak_mb\":%.1f}\n", theirs / frames, mine / frames, peak / 1e6);
    kill(provider, SIGKILL);
    waitpid(provider, NULL, 0);
    return 0;
}
