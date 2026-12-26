// ANGLE provider of one hosted app, and an independent self test without
// arguments. Everything read from the channel is untrusted: sizes, counts and
// handles are checked here, and any malformed batch ends the process.
// ANGLE platform constants from android-15.0.0_r1 include/EGL/eglext_angle.h.
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <GLES2/gl2ext.h>
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread/qos.h>
#include <sys/resource.h>
#include <sys/sysctl.h>
#include <pwd.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <CoreFoundation/CoreFoundation.h>
#include <IOSurface/IOSurface.h>
#include <mach/mach.h>
#include <time.h>
#include <unistd.h>
#include "../../fixtures/egl_probe/wire.h"
#include "ops.h"
#include "legacy.h"

int sandbox_init(const char *profile, uint64_t flags, char **error);

enum { CONTEXTS = 64, SURFACES = 64, SYNCS = 1024, SCRATCH = 33, STRINGS = 4096 };
enum { WITHDRAWN = -1, REFUSED = 0 };

static struct {
#define GL_FUNCTION(name) __typeof__(&name) name;
#include "functions.inc"
#undef GL_FUNCTION
} gl;

#define EGL_FUNCTIONS(X) X(eglGetProcAddress) X(eglGetError) X(eglInitialize) X(eglChooseConfig) X(eglGetConfigs) \
    X(eglGetConfigAttrib) X(eglCreatePbufferSurface) X(eglCreatePbufferFromClientBuffer) X(eglBindTexImage) \
    X(eglReleaseTexImage) X(eglQueryString) X(eglCreateContext) X(eglMakeCurrent) X(eglDestroySurface) \
    X(eglDestroyContext) X(eglTerminate) X(eglReleaseThread)
#define EGL_FUNCTION(name) static __typeof__(&name) p_##name;
EGL_FUNCTIONS(EGL_FUNCTION)

// Three Android buffers can each hold a frame while a fourth one is drawn.
enum { IOS_SLOTS = 4, IOS_STARVED = 8, IOS_MSG_SLOT = 0x41455448, IOS_MSG_RETIRE = 0x41455452 };
typedef struct {
    uint64_t token;
    uint32_t slot, gen, width, height, bytes_per_row, opaque;
} IosMeta;

static int ios_enabled;
static PFNEGLCREATESYNCKHRPROC ios_create_sync;
static PFNEGLCLIENTWAITSYNCKHRPROC ios_wait_sync;
static PFNEGLDESTROYSYNCKHRPROC ios_destroy_sync;
#define IOS_FRAME CFSTR("aether.frame")
#define IOS_SHOWN CFSTR("aether.shown")
static mach_port_t ios_hub_port = MACH_PORT_NULL;
static unsigned long long ios_swaps, ios_bytes_saved, ios_wait_ns, ios_starved, ios_recycled, ios_reads, ios_made, ios_idled, ios_early;
static unsigned long long ios_fresh; // when the last frame left, until everything was quiet

struct context {
    EGLContext handle;
    GLenum error; // refused before reaching ANGLE
    GLuint scratch[SCRATCH]; // vertices per attribute, then indices
    size_t scratch_room[SCRATCH], scratch_used[SCRATCH], scratch_last[SCRATCH];
    unsigned int group; // contexts that share their textures
    unsigned int version;
    int seen; // was current once
    GLuint program, external[TEXTURE_UNITS]; // bound to TEXTURE_EXTERNAL, which only this process knows
    GLuint draw_fbo, read_fbo; // logical guest framebuffer bindings (0 = default surface / active ios_fbo)
};
struct surface {
    EGLSurface handle;
    int config, width, height;
    int cleared; // its depth and stencil had their first clear
    // Frames in GPU memory shared with the window. A slot is busy from its
    // swap until the Android buffer that names it is dequeued again, or until
    // the window says that a later frame is on the screen.
    int ios_wanted, ios_active, ios_opaque, ios_starved;
    int ios_blank; // nothing was asked for the next picture, so any free slot can be it
    int64_t ios_frames;
    unsigned int ios_shown, ios_slot, ios_last_gen, ios_context; // framebuffers belong to one context
    unsigned long long ios_token;
    GLuint ios_depth, ios_stencil; // undefined after a swap, so one for all
    struct ios_slot {
        IOSurfaceRef surface;
        EGLSurface egl;
        GLuint texture, framebuffer;
        unsigned int gen;
        int row, busy;
        int64_t frame;
        unsigned int stale; // buffers that still name an earlier frame of it
        unsigned long long used;
    } ios[IOS_SLOTS];
};

static void *gles_library, *egl_library;
static EGLDisplay display;
static EGLConfig configs[CONFIG_LIMIT];
static int config_count;
static struct context contexts[CONTEXTS];
static struct surface surfaces[SURFACES];
static GLsync syncs[SYNCS];
static struct batch bound;
static struct context *current;

static int load(void) {
    gles_library = dlopen("./libGLESv2.dylib", RTLD_NOW | RTLD_LOCAL);
    egl_library = dlopen("./libEGL.dylib", RTLD_NOW | RTLD_LOCAL);
    if (!gles_library || !egl_library) { fprintf(stderr, "ANGLE: %s\n", dlerror()); return 1; }
#define GL_FUNCTION(name) if (!(gl.name = dlsym(gles_library, #name))) return 2;
#include "functions.inc"
#undef GL_FUNCTION
#undef EGL_FUNCTION
#define EGL_FUNCTION(name) if (!(p_##name = dlsym(egl_library, #name))) return 2;
    EGL_FUNCTIONS(EGL_FUNCTION)
    PFNEGLGETPLATFORMDISPLAYEXTPROC platform =
        (PFNEGLGETPLATFORMDISPLAYEXTPROC)p_eglGetProcAddress("eglGetPlatformDisplayEXT");
    if (!platform) return 3;
    EGLint options[] = {0x3203, 0x3489, EGL_NONE}; // ANGLE Metal
    display = platform(0x3202, NULL, options);
    EGLint major = 0, minor = 0;
    if (!display || !p_eglInitialize(display, &major, &minor) || major != 1 || minor < 4) {
        fprintf(stderr, "Metal EGL unavailable: %#x\n", p_eglGetError());
        return 4;
    }
    const char *exts = p_eglQueryString(display, EGL_EXTENSIONS);
    // Sharing also needs a fence: see gpu_done.
    ios_create_sync = (void *)p_eglGetProcAddress("eglCreateSyncKHR");
    ios_wait_sync = (void *)p_eglGetProcAddress("eglClientWaitSyncKHR");
    ios_destroy_sync = (void *)p_eglGetProcAddress("eglDestroySyncKHR");
    ios_enabled = exts && strstr(exts, "EGL_ANGLE_iosurface_client_buffer") && strstr(exts, "EGL_KHR_fence_sync") &&
        ios_create_sync && ios_wait_sync && ios_destroy_sync;
    fprintf(stderr, "ANGLE: default Metal display acquired, EGL %d.%d (iosurface=%d)\n", major, minor, ios_enabled);
    return 0;
}

// Linked programs of this app, kept between runs. ANGLE writes the Metal source
// of a program in a different order in each process, so the system's compiler
// cache only recognises a source that comes back from here. The directory is
// private to one installed app and the app cannot reach it. A damaged entry
// fails ANGLE's own check, and the program is linked again.
enum { CACHE_KEY = 64, CACHE_ENTRY = 4 << 20, CACHE_TOTAL = 32 << 20 };
static const char *cache_directory;
static size_t cache_used;

static int cache_path(char *out, size_t capacity, const void *key, EGLsizeiANDROID size) {
    int used = snprintf(out, capacity, "%s/", cache_directory);
    if (used < 0 || size < 1 || size > CACHE_KEY || (size_t)used + 2 * (size_t)size >= capacity) return 0;
    for (EGLsizeiANDROID i = 0; i < size; ++i, used += 2) snprintf(out + used, 3, "%02x", ((const unsigned char *)key)[i]);
    return 1;
}
static void cache_set(const void *key, EGLsizeiANDROID key_size, const void *value, EGLsizeiANDROID size) {
    char path[2048], next[2048];
    if (size < 1 || size > CACHE_ENTRY || cache_used + size > CACHE_TOTAL || !cache_path(path, sizeof(path), key, key_size)) return;
    if (snprintf(next, sizeof(next), "%s/next", cache_directory) >= (int)sizeof(next)) return;
    int file = open(next, O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW | O_CLOEXEC, 0600);
    if (file < 0) return;
    int whole = write(file, value, size) == size;
    close(file);
    // The rename keeps a process killed here from leaving half an entry.
    if (whole && !rename(next, path)) cache_used += size;
    else unlink(next);
}
static EGLsizeiANDROID cache_get(const void *key, EGLsizeiANDROID key_size, void *value, EGLsizeiANDROID size) {
    char path[2048];
    struct stat status;
    if (!cache_path(path, sizeof(path), key, key_size)) return 0;
    int file = open(path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (file < 0) return 0;
    EGLsizeiANDROID found = 0;
    if (!fstat(file, &status) && S_ISREG(status.st_mode) && status.st_size > 0 && status.st_size <= CACHE_ENTRY
        && (status.st_size > size || read(file, value, status.st_size) == status.st_size)) found = status.st_size;
    close(file);
    return found;
}
static void open_cache(void) {
    PFNEGLSETBLOBCACHEFUNCSANDROIDPROC functions =
        (PFNEGLSETBLOBCACHEFUNCSANDROIDPROC)p_eglGetProcAddress("eglSetBlobCacheFuncsANDROID");
    DIR *entries = functions ? opendir(cache_directory) : NULL;
    if (!entries) return;
    struct stat status;
    for (struct dirent *entry; (entry = readdir(entries));)
        if (!fstatat(dirfd(entries), entry->d_name, &status, AT_SYMLINK_NOFOLLOW) && S_ISREG(status.st_mode))
            cache_used += status.st_size;
    // A full cache starts over: old programs of an updated app never come back.
    if (cache_used > CACHE_TOTAL / 4 * 3) {
        rewinddir(entries);
        for (struct dirent *entry; (entry = readdir(entries));)
            if (entry->d_name[0] != '.') unlinkat(dirfd(entries), entry->d_name, 0);
        cache_used = 0;
    }
    closedir(entries);
    functions(display, cache_set, cache_get);
}

// The libraries and the device are open. What remains is the shader compiler
// service, its cache and the app's programs, not the user's files, the network
// or new programs.
static int confine(void) {
    char cache[1024];
    struct passwd *user = getpwuid(getuid());
    if (!user || !confstr(_CS_DARWIN_USER_CACHE_DIR, cache, sizeof(cache))) return 0;
    char real[1024], profile[4096];
    if (!realpath(cache, real) || strpbrk(real, "\"\\") || strpbrk(user->pw_dir, "\"\\")) return 0;
    int used = snprintf(profile, sizeof(profile),
             "(version 1)(allow default)(deny network*)(deny process-fork)(deny process-exec*)"
             "(deny file-write* (require-not (subpath \"%s\")))(allow file-write-data (literal \"/dev/null\"))"
             "(deny file-read-data (subpath \"%s\"))", real, user->pw_dir);
    if (cache_directory)
        used += snprintf(profile + used, sizeof(profile) - used, "(allow file-read-data file-write* (subpath \"%s\"))", cache_directory);
    if (used >= (int)sizeof(profile)) return 0;
    char *error = NULL;
    if (sandbox_init(profile, 0, &error)) {
        fprintf(stderr, "ANGLE: confinement: %s\n", error ? error : "unknown");
        return 0;
    }
    return 1;
}

// Request cursor.
static const unsigned char *in;
static size_t in_left;
static int in_bad;
static unsigned int in32(void) {
    unsigned int value = 0;
    if (in_left < 4) { in_bad = 1; return 0; }
    memcpy(&value, in, 4);
    in += 4;
    in_left -= 4;
    return value;
}
static unsigned long long in64(void) {
    unsigned long long low = in32();
    return low | (unsigned long long)in32() << 32;
}
static float inf(void) {
    unsigned int bits = in32();
    float value;
    memcpy(&value, &bits, 4);
    return value;
}
static const void *in_field(size_t *size) {
    static const long long empty;
    size_t n = in32();
    *size = 0;
    if (in_bad || padded(n) > in_left) { in_bad = 1; return &empty; }
    const void *data = in;
    in += padded(n);
    in_left -= padded(n);
    *size = n;
    return n ? data : NULL;
}
static int text_field(size_t size, const char *text) { return size && size <= STRINGS && !text[size - 1]; }
static int in_done(void) { return !in_bad && !in_left; }

static const GLchar **in_strings(GLsizei n) {
    static char *arena;
    static const GLchar **list;
    free(arena);
    free(list);
    arena = NULL;
    list = NULL;
    // Each string has at least its size on the wire.
    if (n < 0 || (size_t)n > in_left / 4) n = 0;
    arena = malloc(in_left + n + 1);
    list = malloc((n + 1) * sizeof(*list));
    char *p = arena;
    for (GLsizei i = 0; arena && list && i < n; ++i) {
        size_t size;
        const void *data = in_field(&size);
        list[i] = p;
        if (size) memcpy(p, data, size);
        p[size] = 0;
        p += size + 1;
    }
    return arena ? list : NULL;
}

// Reply. The first word is the size, filled when it is sent.
enum { MODE_LEGACY = 0, MODE_ZEPHYR_EAGER = 1, MODE_ZEPHYR_ADAPTIVE = 2 };
static unsigned char *out;
static size_t out_length, out_capacity;
static int out_ready, out_mapped, out_zeroed;
static int zephyr_mode, emit_stats, keep_memset;
static unsigned shrink_streak;
// Policy supplied once by Core (`--zephyr=N,W,C,STREAK,THRESH`); zero hardcoded QGK policy here.
static struct {
    int idle_normal_ms;
    int idle_warning_ms;
    int idle_critical_ms;
    unsigned shrink_streak;
    size_t mapped_threshold;
} qgk_policy;
static unsigned char *swap_line;
static size_t swap_line_size;
static struct {
    unsigned long long alloc_count, alloc_bytes, reuse_count, release_count, idle_releases, shrink_releases, alloc_ns, flip_ns;
    struct rusage ru_start;
} buf_stats;
static unsigned long long now_ns(void) {
    return clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
}
static int host_idle_ms(void) {
    // Query macOS memory pressure at most every 250 ms; zero polling while idle.
    static unsigned long long last_ns;
    static int cached_ms;
    unsigned long long t = now_ns();
    if (last_ns && t - last_ns < 250000000ULL) return cached_ms;
    last_ns = t;
    int level = 1; // NOTE_MEMORYSTATUS_PRESSURE_NORMAL
    size_t len = sizeof(level);
    if (sysctlbyname("kern.memorystatus_vm_pressure_level", &level, &len, NULL, 0) != 0) {
        cached_ms = qgk_policy.idle_normal_ms;
    } else if (level >= 4) {
        cached_ms = qgk_policy.idle_critical_ms;
    } else if (level >= 2) {
        cached_ms = qgk_policy.idle_warning_ms;
    } else {
        cached_ms = qgk_policy.idle_normal_ms;
    }
    return cached_ms;
}
static void scratch_release(void) {
    if (swap_line) {
        free(swap_line);
        swap_line = NULL;
        swap_line_size = 0;
    }
}
static void out_release(void) {
    if (!out) return;
    unsigned long long t0 = emit_stats ? now_ns() : 0;
    if (out_mapped) munmap(out, out_capacity);
    else free(out);
    if (emit_stats) {
        buf_stats.release_count++;
        buf_stats.alloc_ns += now_ns() - t0;
    }
    out = NULL;
    out_capacity = 0;
    out_length = 0;
    out_mapped = 0;
    out_zeroed = 0;
    shrink_streak = 0;
}
static void out_trim(void) {
    if (zephyr_mode == MODE_ZEPHYR_EAGER && out_mapped) {
        out_release();
        scratch_release();
    }
}
static int parse_policy(const char *arg) {
    unsigned long vals[5];
    char trail = 0;
    if (sscanf(arg, "--zephyr=%lu,%lu,%lu,%lu,%lu%c", &vals[0], &vals[1], &vals[2], &vals[3], &vals[4], &trail) != 5)
        return 0;
    if (vals[0] < 1 || vals[0] > 60000 || vals[1] < 1 || vals[1] > 60000 || vals[2] < 1 || vals[2] > 60000) return 0;
    if (vals[3] < 1 || vals[3] > 1000 || vals[4] < 4096 || vals[4] > (16u << 20)) return 0;
    qgk_policy.idle_normal_ms = (int)vals[0];
    qgk_policy.idle_warning_ms = (int)vals[1];
    qgk_policy.idle_critical_ms = (int)vals[2];
    qgk_policy.shrink_streak = (unsigned)vals[3];
    qgk_policy.mapped_threshold = (size_t)vals[4];
    return 1;
}
static void *out_reserve_mode(size_t size, int full_overwrite) {
    if (size > REPLY_LIMIT) return NULL;
    size_t need = size + 4;
    int is_large = zephyr_mode != MODE_LEGACY && need > qgk_policy.mapped_threshold;
    // Update shrink_streak ONLY on large requests so interleaved small replies
    // (e.g. glGetError, answer(0)) never reset the streak prematurely.
    if (zephyr_mode == MODE_ZEPHYR_ADAPTIVE && out_mapped && is_large) {
        if (out_capacity > need * 2) {
            if (++shrink_streak >= qgk_policy.shrink_streak) {
                out_release();
                if (emit_stats) buf_stats.shrink_releases++;
            }
        } else {
            shrink_streak = 0;
        }
    }
    if (need > out_capacity) {
        out_release();
        unsigned long long t0 = emit_stats ? now_ns() : 0;
        if (is_large) {
            size_t page = (need + 16383u) & ~(size_t)16383u;
            void *p = mmap(NULL, page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
            if (p == MAP_FAILED) return NULL;
            out = p;
            out_capacity = page;
            out_mapped = 1;
            out_zeroed = 1;
            if (emit_stats) { buf_stats.alloc_count++; buf_stats.alloc_bytes += page; }
        } else {
            unsigned char *grown = malloc(need);
            if (!grown) return NULL;
            out = grown;
            out_capacity = need;
            out_mapped = 0;
            out_zeroed = 0;
            if (emit_stats) { buf_stats.alloc_count++; buf_stats.alloc_bytes += need; }
        }
        if (emit_stats) buf_stats.alloc_ns += now_ns() - t0;
    } else if (emit_stats && is_large) {
        buf_stats.reuse_count++;
    }
    // Always guarantee full zero-init unless the caller overwrites 100% of bytes
    // (swap / image_read) and keep_memset is off, or freshly mapped MAP_ANON pages.
    if (keep_memset || (!out_zeroed && !full_overwrite)) {
        memset(out + 4, 0, size);
    }
    out_zeroed = 0;
    out_length = size;
    out_ready = 1;
    return out + 4;
}
static void *out_reserve(size_t size) { return out_reserve_mode(size, 0); }
static void *out_reserve_full(size_t size) { return out_reserve_mode(size, 1); }
static void out_values(GLsizei written, size_t element) {
    unsigned int size = written > 0 ? (unsigned int)(written * element) : 0;
    if (size > VALUES_LIMIT) size = 0;
    memcpy(out + 4, &size, 4);
    out_length = 4 + padded(size);
}
static int answer(unsigned int value) {
    unsigned char *o = out_reserve(4);
    if (!o) return REFUSED;
    memcpy(o, &value, 4);
    return 1;
}
static int refuse(void) { return REFUSED; }
static void *gl_symbol(const char *name) { return dlsym(gles_library, name); }
static GLint integer(GLenum name) {
    GLint value = 0;
    gl.glGetIntegerv(name, &value);
    return value;
}
// ANGLE on Metal moves a texture to new storage when its base or maximum level
// changes, and a framebuffer it was already attached to keeps drawing on the old
// one: the texture shows its first content for good. Impeller sets the level
// whenever it samples a layer. Attaching the texture again, as the app did,
// joins both. Kept per context, since framebuffers are not shared.
struct attachment {
    struct context *owner;
    GLuint framebuffer, texture;
    GLenum point, face; // face 0: a layer of a texture
    GLint level, layer;
    int moved;
};
static struct attachment *attachments;
static __typeof__(gl) angle; // the functions of ANGLE, below the ones that follow
static size_t attachment_count, attachment_capacity;
static int attachments_moved;

static void detach_if(const struct context *owner, GLuint framebuffer, GLenum point, GLuint texture) {
    for (size_t i = attachment_count; i--;) {
        const struct attachment *a = &attachments[i];
        if (texture ? a->owner->group == owner->group && a->texture == texture
                    : a->owner == owner && (!framebuffer || a->framebuffer == framebuffer) && (!point || a->point == point))
            attachments[i] = attachments[--attachment_count];
    }
}
static GLuint framebuffer_of(GLenum target) {
    return integer(target == GL_READ_FRAMEBUFFER ? GL_READ_FRAMEBUFFER_BINDING : GL_DRAW_FRAMEBUFFER_BINDING);
}
static void attach(GLenum target, GLenum point, GLenum face, GLuint texture, GLint level, GLint layer) {
    GLuint framebuffer = framebuffer_of(target);
    if (!framebuffer) return;
    if (point == GL_DEPTH_STENCIL_ATTACHMENT) {
        attach(target, GL_DEPTH_ATTACHMENT, face, texture, level, layer);
        attach(target, GL_STENCIL_ATTACHMENT, face, texture, level, layer);
        return;
    }
    detach_if(current, framebuffer, point, 0);
    if (!texture) return;
    if (attachment_count == attachment_capacity) {
        size_t capacity = attachment_capacity ? attachment_capacity * 2 : 64;
        struct attachment *grown = realloc(attachments, capacity * sizeof(*grown));
        if (!grown) return;
        attachments = grown;
        attachment_capacity = capacity;
    }
    attachments[attachment_count++] = (struct attachment){current, framebuffer, texture, point, face, level, layer, 0};
}
static void join_attachments(GLenum target) {
    if (!attachments_moved) return;
    GLuint framebuffer = framebuffer_of(target);
    for (size_t i = 0; framebuffer && i < attachment_count; ++i) {
        struct attachment *a = &attachments[i];
        if (!a->moved || a->owner != current || a->framebuffer != framebuffer) continue;
        GLint attached = 0, kind = 0;
        gl.glGetFramebufferAttachmentParameteriv(target, a->point, GL_FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE, &kind);
        if (kind == GL_TEXTURE)
            gl.glGetFramebufferAttachmentParameteriv(target, a->point, GL_FRAMEBUFFER_ATTACHMENT_OBJECT_NAME, &attached);
        a->moved = 0;
        --attachments_moved;
        if ((GLuint)attached != a->texture) continue; // the app's own call had failed
        if (a->face) angle.glFramebufferTexture2D(target, a->point, a->face, a->texture, a->level);
        else angle.glFramebufferTextureLayer(target, a->point, a->texture, a->level, a->layer);
    }
}
static void count_moved(void) {
    attachments_moved = 0;
    for (size_t i = 0; i < attachment_count; ++i) attachments_moved += attachments[i].moved;
}
static GLint level_of(GLenum target, GLenum name) {
    GLint value = 0;
    if (name == GL_TEXTURE_BASE_LEVEL || name == GL_TEXTURE_MAX_LEVEL) gl.glGetTexParameteriv(target, name, &value);
    return value;
}
static void levels_changed(GLenum target) {
    GLuint texture = integer(target == GL_TEXTURE_2D ? GL_TEXTURE_BINDING_2D : target == GL_TEXTURE_3D ? GL_TEXTURE_BINDING_3D
        : target == GL_TEXTURE_2D_ARRAY ? GL_TEXTURE_BINDING_2D_ARRAY : GL_TEXTURE_BINDING_CUBE_MAP);
    for (size_t i = 0; texture && i < attachment_count; ++i)
        if (attachments[i].owner->group == current->group && attachments[i].texture == texture) attachments[i].moved = 1;
    count_moved();
    join_attachments(GL_DRAW_FRAMEBUFFER);
    join_attachments(GL_READ_FRAMEBUFFER);
}

// External textures are 2D textures here. The external binding of a unit takes
// the place of its 2D binding only while a program that samples it draws, or
// while a command names the external target.
struct borrowed { GLenum unit; GLuint texture; };
struct sampler { unsigned int group; GLuint program; GLint location; };
struct source { unsigned int group; GLuint shader; char *names; }; // one after another, then an empty one
static struct sampler *samplers;
static struct source *sources;
static size_t sampler_count, sampler_capacity, source_count, source_capacity;

static struct borrowed borrow(GLenum unit) {
    struct borrowed b = {integer(GL_ACTIVE_TEXTURE), 0};
    if (b.unit != unit) angle.glActiveTexture(unit);
    b.texture = integer(GL_TEXTURE_BINDING_2D);
    angle.glBindTexture(GL_TEXTURE_2D, current->external[unit - GL_TEXTURE0]);
    if (b.unit != unit) angle.glActiveTexture(b.unit);
    return b;
}
static void give_back(GLenum unit, struct borrowed b) {
    if (b.unit != unit) angle.glActiveTexture(unit);
    angle.glBindTexture(GL_TEXTURE_2D, b.texture);
    if (b.unit != unit) angle.glActiveTexture(b.unit);
}
static void *room(void *all, size_t count, size_t *capacity, size_t size) {
    if (count < *capacity) return all;
    size_t next = *capacity ? *capacity * 2 : 16;
    void *grown = realloc(all, next * size);
    if (grown) *capacity = next;
    return grown;
}
static void forget_program(GLuint program) {
    for (size_t i = sampler_count; i--;)
        if (samplers[i].group == current->group && samplers[i].program == program) samplers[i] = samplers[--sampler_count];
}
static void forget_source(GLuint shader) {
    for (size_t i = source_count; i--;) {
        if (sources[i].group != current->group || sources[i].shader != shader) continue;
        free(sources[i].names);
        sources[i] = sources[--source_count];
    }
}
static int word(char c) { return c == '_' || (c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); }
// Rewrites the shader for sampler2D, with the same length, and lists what it
// declared as external. The names of parameters are listed too, and no program
// has a uniform for them.
static char *without_external(char *text) {
    static const char type[] = "samplerExternalOES", plain[] = "sampler2D         ";
    for (char *line = text; line; line = strchr(line, '\n')) {
        line += strspn(line, "\n \t\r");
        size_t length = strcspn(line, "\n");
        if (*line != '#') continue;
        size_t name = 1 + strspn(line + 1, " \t");
        char *extension = strstr(line, "GL_OES_EGL_image_external");
        if (!strncmp(line + name, "extension", 9) && extension && extension < line + length) memset(line, ' ', length);
    }
    char *names = calloc(1, strlen(text) + 2), *out = names;
    for (char *at = text; names && (at = strstr(at, type));) {
        char *end = at + sizeof(type) - 1;
        if ((at > text && word(at[-1])) || word(*end)) { at = end; continue; }
        memcpy(at, plain, sizeof(plain) - 1);
        for (at = end; *at && *at != ';' && *at != ')';) {
            if (!word(*at)) { ++at; continue; }
            size_t n = 0;
            while (word(at[n])) ++n;
            memcpy(out, at, n);
            out += n + 1;
            at += n;
            at += strcspn(at, ",;)");
        }
    }
    return names;
}
static void follow_glShaderSource(GLuint shader, GLsizei n, const GLchar *const *strings, const GLint *lengths) {
    size_t total = 1;
    int external = 0;
    forget_source(shader);
    for (GLsizei i = 0; i < n; ++i) {
        total += strlen(strings[i]);
        external |= strstr(strings[i], "xternal") != NULL;
    }
    char *text = external && !lengths ? malloc(total) : NULL;
    if (!text) return angle.glShaderSource(shader, n, strings, lengths);
    *text = 0;
    for (GLsizei i = 0; i < n; ++i) strlcat(text, strings[i], total);
    char *names = without_external(text);
    angle.glShaderSource(shader, 1, (const GLchar *const *)&text, NULL);
    free(text);
    struct source *grown = names && *names ? room(sources, source_count, &source_capacity, sizeof(*sources)) : NULL;
    if (!grown) { free(names); return; }
    sources = grown;
    sources[source_count++] = (struct source){current->group, shader, names};
}
static GLuint follow_glCreateShader(GLenum kind) {
    GLuint shader = angle.glCreateShader(kind);
    forget_source(shader);
    return shader;
}
static GLuint follow_glCreateProgram(void) {
    GLuint program = angle.glCreateProgram();
    forget_program(program);
    return program;
}
static void follow_glLinkProgram(GLuint program) {
    angle.glLinkProgram(program);
    forget_program(program);
    GLuint shaders[8];
    GLsizei n = 0;
    if (!source_count) return;
    angle.glGetAttachedShaders(program, 8, &n, shaders);
    for (size_t i = 0; i < source_count; ++i)
        for (GLsizei k = 0; k < n; ++k) {
            if (sources[i].group != current->group || sources[i].shader != shaders[k]) continue;
            for (const char *name = sources[i].names; *name; name += strlen(name) + 1) {
                GLint location = angle.glGetUniformLocation(program, name);
                struct sampler *grown = location < 0 ? NULL : room(samplers, sampler_count, &sampler_capacity, sizeof(*samplers));
                if (!grown) continue;
                samplers = grown;
                samplers[sampler_count++] = (struct sampler){current->group, program, location};
            }
        }
}
static void follow_glUseProgram(GLuint program) {
    angle.glUseProgram(program);
    current->program = integer(GL_CURRENT_PROGRAM);
}
static void follow_glBindTexture(GLenum target, GLuint texture) {
    if (target != TEXTURE_EXTERNAL) return angle.glBindTexture(target, texture);
    GLint unit = integer(GL_ACTIVE_TEXTURE);
    if (unit >= GL_TEXTURE0 + TEXTURE_UNITS) return;
    int first = texture && !angle.glIsTexture(texture);
    current->external[unit - GL_TEXTURE0] = texture;
    if (!first) return;
    // The initial state of an external texture, unlike that of a 2D one.
    struct borrowed b = borrow(unit);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    give_back(unit, b);
}
struct drawing { GLenum units[8]; struct borrowed was[8]; int n; };
static struct drawing sample_external(void) {
    struct drawing d = {.n = 0};
    for (size_t i = 0; current->program && i < sampler_count && d.n < 8; ++i) {
        if (samplers[i].group != current->group || samplers[i].program != current->program) continue;
        GLint unit = 0;
        angle.glGetUniformiv(current->program, samplers[i].location, &unit);
        if (unit < 0 || unit >= TEXTURE_UNITS) continue;
        d.units[d.n] = GL_TEXTURE0 + unit;
        d.was[d.n++] = borrow(GL_TEXTURE0 + unit);
    }
    return d;
}
static void sampled(struct drawing d) {
    while (d.n--) give_back(d.units[d.n], d.was[d.n]);
}
#define DRAW(name, parameters, ...) static void follow_##name parameters { \
    struct drawing d = sample_external(); \
    angle.name(__VA_ARGS__); \
    sampled(d); }
DRAW(glDrawArrays, (GLenum mode, GLint first, GLsizei n), mode, first, n)
DRAW(glDrawArraysInstanced, (GLenum mode, GLint first, GLsizei n, GLsizei instances), mode, first, n, instances)
DRAW(glDrawElements, (GLenum mode, GLsizei n, GLenum type, const void *at), mode, n, type, at)
DRAW(glDrawElementsInstanced, (GLenum mode, GLsizei n, GLenum type, const void *at, GLsizei instances), mode, n, type, at,
     instances)

// The generated commands reach ANGLE through these.
#define PARAMETER(name, type) static void follow_##name(GLenum target, GLenum which, type value) { \
    if (target == TEXTURE_EXTERNAL) { \
        GLenum unit = integer(GL_ACTIVE_TEXTURE); \
        if (unit >= GL_TEXTURE0 + TEXTURE_UNITS) return; \
        struct borrowed b = borrow(unit); \
        angle.name(GL_TEXTURE_2D, which, value); \
        return give_back(unit, b); \
    } \
    GLint before = level_of(target, which); \
    angle.name(target, which, value); \
    if (level_of(target, which) != before) levels_changed(target); }
PARAMETER(glTexParameteri, GLint)
PARAMETER(glTexParameterf, GLfloat)
PARAMETER(glTexParameteriv, const GLint *)
PARAMETER(glTexParameterfv, const GLfloat *)
static void follow_glFramebufferTexture2D(GLenum target, GLenum point, GLenum face, GLuint texture, GLint level) {
    angle.glFramebufferTexture2D(target, point, face, texture, level);
    attach(target, point, face, texture, level, 0);
}
static void follow_glFramebufferTextureLayer(GLenum target, GLenum point, GLuint texture, GLint level, GLint layer) {
    angle.glFramebufferTextureLayer(target, point, texture, level, layer);
    attach(target, point, 0, texture, level, layer);
}
static void follow_glFramebufferRenderbuffer(GLenum target, GLenum point, GLenum kind, GLuint renderbuffer) {
    angle.glFramebufferRenderbuffer(target, point, kind, renderbuffer);
    attach(target, point, 0, 0, 0, 0);
}
static int ios_samples(const struct surface *s) {
    EGLint samples = 0;
    p_eglGetConfigAttrib(display, configs[s->config], EGL_SAMPLES, &samples);
    return samples > 1;
}
static GLuint ios_picture(const struct surface *s) {
    return s->ios_active && s->ios_context == bound.context ? s->ios[s->ios_slot].framebuffer : 0;
}
// Where the app draws instead of on its surface. One with several samples per
// pixel stays the surface of ANGLE, which also reads it as the app expects, and
// each frame is joined into its picture as it leaves.
static GLuint active_ios_fbo(unsigned int id) {
    if (!id || id > SURFACES) return 0;
    GLuint picture = ios_picture(&surfaces[id - 1]);
    return picture && !ios_samples(&surfaces[id - 1]) ? picture : 0;
}
// The app sees framebuffer 0, whatever stands for it.
static GLuint standing_for(GLuint framebuffer, unsigned int id) { return framebuffer ? framebuffer : active_ios_fbo(id); }
static int on_shared_default(GLenum target) {
    if (!current || current->version == 1) return 0;
    int read = target == GL_READ_FRAMEBUFFER;
    return !(read ? current->read_fbo : current->draw_fbo) && active_ios_fbo(read ? bound.read : bound.draw);
}
static void ios_rebind_default(void) {
    if (!current || current->version == 1) return;
    if (current->version == 2) {
        if (!current->draw_fbo) angle.glBindFramebuffer(GL_FRAMEBUFFER, active_ios_fbo(bound.draw));
        return;
    }
    if (!current->draw_fbo) angle.glBindFramebuffer(GL_DRAW_FRAMEBUFFER, active_ios_fbo(bound.draw));
    if (!current->read_fbo) angle.glBindFramebuffer(GL_READ_FRAMEBUFFER, active_ios_fbo(bound.read));
}
static IosMeta ios_meta(const struct surface *s, unsigned int slot) {
    return (IosMeta){.token = s->ios_token, .slot = slot, .gen = s->ios[slot].gen, .width = s->width,
                     .height = s->height, .bytes_per_row = s->ios[slot].row, .opaque = s->ios_opaque != 0};
}
static int ios_register(const struct surface *s, unsigned int slot) {
    mach_port_t right = IOSurfaceCreateMachPort(s->ios[slot].surface);
    if (right == MACH_PORT_NULL) return 0;
    struct {
        mach_msg_header_t hdr;
        mach_msg_body_t body;
        mach_msg_port_descriptor_t desc;
        IosMeta meta;
    } msg = {0};
    msg.hdr.msgh_bits = MACH_MSGH_BITS_COMPLEX | MACH_MSGH_BITS_SET(MACH_MSG_TYPE_COPY_SEND, 0, 0, 0);
    msg.hdr.msgh_size = sizeof(msg);
    msg.hdr.msgh_remote_port = ios_hub_port;
    msg.hdr.msgh_id = IOS_MSG_SLOT;
    msg.body.msgh_descriptor_count = 1;
    msg.desc.name = right;
    msg.desc.disposition = MACH_MSG_TYPE_MOVE_SEND;
    msg.desc.type = MACH_MSG_PORT_DESCRIPTOR;
    msg.meta = ios_meta(s, slot);
    if (mach_msg(&msg.hdr, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(msg), 0, MACH_PORT_NULL, 1000, MACH_PORT_NULL) == KERN_SUCCESS)
        return 1;
    mach_port_deallocate(mach_task_self(), right);
    return 0;
}
static void ios_retire(const struct surface *s, unsigned int slot) {
    struct { mach_msg_header_t hdr; IosMeta meta; } msg = {0};
    msg.hdr.msgh_bits = MACH_MSGH_BITS_SET(MACH_MSG_TYPE_COPY_SEND, 0, 0, 0);
    msg.hdr.msgh_size = sizeof(msg);
    msg.hdr.msgh_remote_port = ios_hub_port;
    msg.hdr.msgh_id = IOS_MSG_RETIRE;
    msg.meta = ios_meta(s, slot);
    mach_msg(&msg.hdr, MACH_SEND_MSG | MACH_SEND_TIMEOUT, sizeof(msg), 0, MACH_PORT_NULL, 1000, MACH_PORT_NULL);
}
// Names are only valid in the context that made them. Another context can have
// the same numbers for objects of the app.
static int ios_enter(unsigned int context) {
    if (bound.context == context) return 1;
    return context && contexts[context - 1].handle &&
        p_eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, contexts[context - 1].handle);
}
static void ios_leave(unsigned int context) {
    if (bound.context == context) return;
    p_eglMakeCurrent(display, bound.draw ? surfaces[bound.draw - 1].handle : EGL_NO_SURFACE,
                     bound.read ? surfaces[bound.read - 1].handle : EGL_NO_SURFACE,
                     bound.context ? contexts[bound.context - 1].handle : EGL_NO_CONTEXT);
}
static void ios_forget_names(struct surface *s, unsigned int slot, int entered) {
    struct ios_slot *i = &s->ios[slot];
    if (entered && i->framebuffer) angle.glDeleteFramebuffers(1, &i->framebuffer);
    if (entered && i->texture) angle.glDeleteTextures(1, &i->texture);
    i->framebuffer = i->texture = 0;
    if (i->egl) p_eglDestroySurface(display, i->egl);
    i->egl = EGL_NO_SURFACE;
}
static void ios_forget_slot(struct surface *s, unsigned int slot, int entered) {
    struct ios_slot *i = &s->ios[slot];
    ios_forget_names(s, slot, entered);
    if (i->surface) {
        // Frames that name it hold it on their own. New ones cannot.
        if (i->gen) ios_retire(s, slot);
        CFRelease(i->surface);
    }
    *i = (struct ios_slot){0};
}
// Leaves the pictures and takes only what the context owns.
static void ios_leave_context(struct surface *s) {
    unsigned int context = s->ios_context;
    if (!context) return;
    int entered = ios_enter(context);
    for (unsigned int k = 0; k < IOS_SLOTS; ++k) ios_forget_names(s, k, entered);
    if (entered && s->ios_depth) gl.glDeleteRenderbuffers(1, &s->ios_depth);
    if (entered && s->ios_stencil) gl.glDeleteRenderbuffers(1, &s->ios_stencil);
    ios_leave(context);
    s->ios_depth = s->ios_stencil = s->ios_context = 0;
    s->ios_active = 0;
}
static void ios_release_surface(struct surface *s) {
    ios_leave_context(s);
    for (unsigned int k = 0; k < IOS_SLOTS; ++k) ios_forget_slot(s, k, 0);
    s->ios_slot = 0;
    s->ios_starved = 0;
}
static IOSurfaceRef ios_create(int width, int height, int row) {
    int bytes = 4, format = 0x42475241; // BGRA
    const void *keys[] = {kIOSurfaceWidth, kIOSurfaceHeight, kIOSurfaceBytesPerElement, kIOSurfaceBytesPerRow, kIOSurfacePixelFormat};
    const int numbers[] = {width, height, bytes, row, format};
    const void *values[5];
    for (int i = 0; i < 5; ++i) values[i] = CFNumberCreate(NULL, kCFNumberIntType, &numbers[i]);
    CFDictionaryRef properties = CFDictionaryCreate(NULL, keys, values, 5, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    IOSurfaceRef surface = properties ? IOSurfaceCreate(properties) : NULL;
    if (properties) CFRelease(properties);
    for (int i = 0; i < 5; ++i) if (values[i]) CFRelease(values[i]);
    return surface;
}
static void ios_storage(struct surface *s) {
    if (s->ios_depth || s->ios_stencil) return;
    EGLint depth = 0, stencil = 0;
    p_eglGetConfigAttrib(display, configs[s->config], EGL_DEPTH_SIZE, &depth);
    p_eglGetConfigAttrib(display, configs[s->config], EGL_STENCIL_SIZE, &stencil);
    int packed = current->version > 2 && (depth || stencil);
    if (depth || packed) {
        gl.glGenRenderbuffers(1, &s->ios_depth);
        gl.glBindRenderbuffer(GL_RENDERBUFFER, s->ios_depth);
        gl.glRenderbufferStorage(GL_RENDERBUFFER, packed ? GL_DEPTH24_STENCIL8 : GL_DEPTH_COMPONENT16, s->width, s->height);
    }
    if (stencil && !packed) {
        gl.glGenRenderbuffers(1, &s->ios_stencil);
        gl.glBindRenderbuffer(GL_RENDERBUFFER, s->ios_stencil);
        gl.glRenderbufferStorage(GL_RENDERBUFFER, GL_STENCIL_INDEX8, s->width, s->height);
    }
}
// Makes the slot drawable in the current context and known to the window.
static int ios_ensure_slot(struct surface *s, unsigned int slot) {
    struct ios_slot *i = &s->ios[slot];
    if (i->framebuffer) return 1;
    int full = current->version > 2;
    GLenum pending = angle.glGetError();
    if (pending && !current->error) current->error = pending;
    if (!i->surface) {
        i->row = (s->width * 4 + 63) & ~63; // the row alignment of Apple GPUs
        i->surface = ios_create(s->width, s->height, i->row);
        if (!i->surface) return 0;
        i->row = IOSurfaceGetBytesPerRow(i->surface);
        if (++s->ios_last_gen > 65535) {
            // The name has 16 bits for it. A new token starts over.
            arc4random_buf(&s->ios_token, sizeof(s->ios_token));
            s->ios_token |= 1;
            s->ios_last_gen = 1;
        }
        i->gen = s->ios_last_gen;
        if (!ios_register(s, slot)) { i->gen = 0; ios_forget_slot(s, slot, 1); return 0; }
        ++ios_made;
    }
    const EGLint attributes[] = {
        EGL_WIDTH, s->width, EGL_HEIGHT, s->height, 0x345A /* EGL_IOSURFACE_PLANE_ANGLE */, 0,
        EGL_TEXTURE_TARGET, EGL_TEXTURE_2D, 0x345D /* EGL_TEXTURE_INTERNAL_FORMAT_ANGLE */, 0x80E1 /* GL_BGRA_EXT */,
        EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA, 0x345C /* EGL_TEXTURE_TYPE_ANGLE */, GL_UNSIGNED_BYTE, EGL_NONE};
    i->egl = p_eglCreatePbufferFromClientBuffer(display, 0x3454 /* EGL_IOSURFACE_ANGLE */, i->surface, configs[s->config], attributes);
    if (!i->egl) { p_eglGetError(); ios_forget_slot(s, slot, 1); return 0; }
    GLint texture = integer(GL_TEXTURE_BINDING_2D), renderbuffer = integer(GL_RENDERBUFFER_BINDING);
    GLint draw = integer(GL_FRAMEBUFFER_BINDING), read = full ? integer(GL_READ_FRAMEBUFFER_BINDING) : draw;
    gl.glGenTextures(1, &i->texture);
    angle.glBindTexture(GL_TEXTURE_2D, i->texture);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    angle.glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    int complete = p_eglBindTexImage(display, i->egl, EGL_BACK_BUFFER);
    if (complete) {
        if (!ios_samples(s)) ios_storage(s);
        gl.glGenFramebuffers(1, &i->framebuffer);
        angle.glBindFramebuffer(GL_FRAMEBUFFER, i->framebuffer);
        angle.glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, i->texture, 0);
        if (s->ios_depth) angle.glFramebufferRenderbuffer(GL_FRAMEBUFFER, full ? GL_DEPTH_STENCIL_ATTACHMENT : GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, s->ios_depth);
        if (s->ios_stencil) angle.glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, s->ios_stencil);
        complete = gl.glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    }
    gl.glBindRenderbuffer(GL_RENDERBUFFER, renderbuffer);
    angle.glBindTexture(GL_TEXTURE_2D, texture);
    angle.glBindFramebuffer(full ? GL_DRAW_FRAMEBUFFER : GL_FRAMEBUFFER, draw);
    if (full) angle.glBindFramebuffer(GL_READ_FRAMEBUFFER, read);
    GLenum failed = angle.glGetError(); // ours, never the app's
    if (complete && !failed) return 1;
    fprintf(stderr, "ANGLE: shared surface refused, GL %#x EGL %#x\n", failed, p_eglGetError());
    ios_forget_slot(s, slot, 1);
    return 0;
}
// To make a picture again costs a few milliseconds, and the retired one stays
// some seconds. So a blinking cursor never counts as rest, under any pressure.
static int ios_rest_ms(void) {
    int ms = host_idle_ms();
    return ms > qgk_policy.idle_warning_ms ? ms : qgk_policy.idle_warning_ms;
}
// An app that stopped drawing needs only the picture on the screen. The others
// come back with its next frame. A frame that was queued late still finds its
// own: the hub keeps what is retired here for some seconds.
static void ios_quiet(void) {
    if (!ios_fresh || now_ns() - ios_fresh < (unsigned long long)ios_rest_ms() * 1000000) return;
    ios_fresh = 0;
    for (int i = 0; i < SURFACES; ++i) {
        struct surface *s = &surfaces[i];
        if (!s->ios_active) continue;
        int entered = ios_enter(s->ios_context);
        for (unsigned int k = 0; k < IOS_SLOTS; ++k) {
            if (!s->ios[k].surface || (k == s->ios_slot ? !s->ios_blank : k == s->ios_shown)) continue;
            ios_forget_slot(s, k, entered);
            ++ios_idled;
        }
        ios_leave(s->ios_context);
    }
}
// The window writes on a picture which frame of it reached the screen. It shows
// frames in order, so it is done with those before. An app that draws now and
// then goes on with two pictures, where the buffers alone would ask for four.
static void ios_reclaim(struct surface *s) {
    int64_t on_screen = 0;
    for (unsigned int k = 0; k < IOS_SLOTS; ++k) {
        struct ios_slot *i = &s->ios[k];
        if (!i->busy || i->frame <= on_screen) continue;
        CFTypeRef said = IOSurfaceCopyValue(i->surface, IOS_SHOWN);
        int64_t frame = 0;
        if (said && CFGetTypeID(said) == CFNumberGetTypeID()) CFNumberGetValue(said, kCFNumberSInt64Type, &frame);
        if (said) CFRelease(said);
        if (frame == i->frame) on_screen = frame;
    }
    for (unsigned int k = 0; k < IOS_SLOTS; ++k) {
        struct ios_slot *i = &s->ios[k];
        if (!i->busy || i->frame >= on_screen || IOSurfaceIsInUse(i->surface)) continue;
        i->busy = 0;
        ++i->stale;
        ++ios_early;
    }
}
static void ios_wake(unsigned int id) {
    struct surface *s = &surfaces[id - 1];
    if (!s->ios_active || s->ios_context != bound.context) { s->ios_blank = 0; return; }
    if (s->ios_blank) {
        // Always the first free one, so that those too many grow old.
        s->ios_blank = 0;
        ios_reclaim(s);
        unsigned int slot = s->ios_slot;
        for (unsigned int k = IOS_SLOTS; k--;)
            if (!s->ios[k].busy && s->ios[k].framebuffer) slot = k;
        unsigned long long now = now_ns(), rest = (unsigned long long)ios_rest_ms() * 1000000;
        s->ios[slot].used = now;
        for (unsigned int k = 0; k < IOS_SLOTS; ++k)
            if (k != slot && !s->ios[k].busy && s->ios[k].surface && now - s->ios[k].used > rest) {
                ios_forget_slot(s, k, 1);
                ++ios_idled;
            }
        if (slot != s->ios_slot) { s->ios_slot = slot; ios_rebind_default(); }
    }
    if (!s->ios[s->ios_slot].framebuffer && ios_ensure_slot(s, s->ios_slot)) {
        s->ios[s->ios_slot].used = now_ns();
        ios_rebind_default();
    }
}
// Before the app draws on the surface with the current context.
static void ios_prepare(struct surface *s) {
    if (!s->ios_wanted || current->version < 2 || s->ios_context == bound.context) return;
    ios_leave_context(s); // the pictures stay, with what was drawn
    s->ios_context = bound.context;
    s->ios_active = ios_ensure_slot(s, s->ios_slot);
}
static void follow_glBindFramebuffer(GLenum target, GLuint framebuffer) {
    int draw = target != GL_READ_FRAMEBUFFER, read = target != GL_DRAW_FRAMEBUFFER;
    if (framebuffer || current->version < 3 || target != GL_FRAMEBUFFER) {
        angle.glBindFramebuffer(target, standing_for(framebuffer, draw ? bound.draw : bound.read));
    } else {
        angle.glBindFramebuffer(GL_DRAW_FRAMEBUFFER, standing_for(0, bound.draw));
        angle.glBindFramebuffer(GL_READ_FRAMEBUFFER, standing_for(0, bound.read));
    }
    if (draw) current->draw_fbo = framebuffer;
    if (read) current->read_fbo = framebuffer;
    join_attachments(target);
}
// The default framebuffer calls its images BACK, COLOR, DEPTH and STENCIL.
static GLenum shared_point(GLenum name) {
    switch (name) {
        case GL_BACK: case GL_COLOR: return GL_COLOR_ATTACHMENT0;
        case GL_DEPTH: return GL_DEPTH_ATTACHMENT;
        case GL_STENCIL: return GL_STENCIL_ATTACHMENT;
        case GL_NONE: return GL_NONE;
        default: return GL_INVALID_ENUM; // as on the default framebuffer
    }
}
static void follow_glReadBuffer(GLenum source) {
    angle.glReadBuffer(on_shared_default(GL_READ_FRAMEBUFFER) ? shared_point(source) : source);
}
static void follow_glDrawBuffers(GLsizei n, const GLenum *buffers) {
    if (n != 1 || !on_shared_default(GL_DRAW_FRAMEBUFFER)) { angle.glDrawBuffers(n, buffers); return; }
    GLenum point = shared_point(buffers[0]);
    angle.glDrawBuffers(1, &point);
}
static void follow_glInvalidateFramebuffer(GLenum target, GLsizei n, const GLenum *names) {
    GLenum points[8];
    if (n < 0 || n > 8 || !on_shared_default(target)) { angle.glInvalidateFramebuffer(target, n, names); return; }
    for (GLsizei i = 0; i < n; ++i) points[i] = shared_point(names[i]);
    angle.glInvalidateFramebuffer(target, n, points);
}
static void follow_glInvalidateSubFramebuffer(GLenum target, GLsizei n, const GLenum *names, GLint x, GLint y, GLsizei w, GLsizei h) {
    GLenum points[8];
    if (n < 0 || n > 8 || !on_shared_default(target)) { angle.glInvalidateSubFramebuffer(target, n, names, x, y, w, h); return; }
    for (GLsizei i = 0; i < n; ++i) points[i] = shared_point(names[i]);
    angle.glInvalidateSubFramebuffer(target, n, points, x, y, w, h);
}
static void follow_glDeleteFramebuffers(GLsizei n, const GLuint *names) {
    angle.glDeleteFramebuffers(n, names);
    for (GLsizei i = 0; i < n; ++i) {
        if (!names[i]) continue;
        detach_if(current, names[i], 0, 0);
        // A deleted framebuffer leaves the default one bound.
        if (current->draw_fbo == names[i]) current->draw_fbo = 0;
        if (current->read_fbo == names[i]) current->read_fbo = 0;
    }
    ios_rebind_default();
    count_moved();
}
static void follow_glDeleteTextures(GLsizei n, const GLuint *names) {
    angle.glDeleteTextures(n, names);
    for (GLsizei i = 0; i < n; ++i) if (names[i]) detach_if(current, 0, 0, names[i]);
    for (GLsizei i = 0; i < n; ++i)
        for (int unit = 0; names[i] && unit < TEXTURE_UNITS; ++unit)
            if (current->external[unit] == names[i]) current->external[unit] = 0;
    count_moved();
}
static void follow_attachments(void) {
    angle = gl;
#define FOLLOW(name) gl.name = follow_##name;
    FOLLOW(glTexParameteri) FOLLOW(glTexParameterf) FOLLOW(glTexParameteriv) FOLLOW(glTexParameterfv)
    FOLLOW(glFramebufferTexture2D) FOLLOW(glFramebufferTextureLayer) FOLLOW(glFramebufferRenderbuffer)
    FOLLOW(glReadBuffer) FOLLOW(glDrawBuffers) FOLLOW(glInvalidateFramebuffer) FOLLOW(glInvalidateSubFramebuffer)
    FOLLOW(glBindFramebuffer) FOLLOW(glDeleteFramebuffers) FOLLOW(glDeleteTextures)
    FOLLOW(glShaderSource) FOLLOW(glCreateShader) FOLLOW(glCreateProgram) FOLLOW(glLinkProgram) FOLLOW(glUseProgram)
    FOLLOW(glBindTexture) FOLLOW(glDrawArrays) FOLLOW(glDrawArraysInstanced) FOLLOW(glDrawElements)
    FOLLOW(glDrawElementsInstanced)
}
static int reject(void) {
    if (!current->error) current->error = GL_INVALID_OPERATION;
    return 1;
}

// A pixel source is absent, inline, or an offset in a bound buffer. An offset
// without a buffer would be an address of this process.
static int in_source(const void **data, size_t *size) {
    unsigned int kind = in32();
    *data = NULL;
    *size = 0;
    if (kind == 2) {
        *data = (const void *)(uintptr_t)in64();
        return in_done() && (!*data || integer(GL_PIXEL_UNPACK_BUFFER_BINDING)) ? 1 : REFUSED;
    }
    *data = in_field(size);
    // Without data the size is irrelevant, but a buffer must not be bound.
    return kind <= 1 && in_done() && !integer(GL_PIXEL_UNPACK_BUFFER_BINDING) ? 1 : REFUSED;
}
#define ARGUMENTS(n) GLint a[n]; for (int i = 0; i < (n); ++i) a[i] = in32(); \
    const void *data; size_t size; if (!in_source(&data, &size)) return refuse()
#define ROBUST(type, name) static type name##_robust; \
    if (!name##_robust && !(name##_robust = (type)gl_symbol(#name "RobustANGLE"))) return refuse()

typedef void (*image_call)(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, GLsizei, const void *);
typedef void (*image3_call)(GLenum, GLint, GLint, GLsizei, GLsizei, GLsizei, GLint, GLenum, GLenum, GLsizei, const void *);
typedef void (*sub_call)(GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, GLsizei, const void *);
typedef void (*sub3_call)(GLenum, GLint, GLint, GLint, GLint, GLsizei, GLsizei, GLsizei, GLenum, GLenum, GLsizei, const void *);
typedef void (*read_call)(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, GLsizei, GLsizei *, GLsizei *, GLsizei *, void *);

// OpenGL ES 1.1 arrays. The unit of the texture coordinates is a state of the app.
static void array_pointer(GLuint slot, GLint size, GLenum type, GLsizei stride, const void *offset) {
    enum { CLIENT_ACTIVE_TEXTURE = 0x84E1 };
    switch (slot) {
        case ARRAY_VERTEX: return gl.glVertexPointer(size, type, stride, offset);
        case ARRAY_NORMAL: return gl.glNormalPointer(type, stride, offset);
        case ARRAY_COLOR: return gl.glColorPointer(size, type, stride, offset);
        case ARRAY_POINT_SIZE: return gl.glPointSizePointerOES(type, stride, offset);
    }
    GLint unit = integer(CLIENT_ACTIVE_TEXTURE);
    gl.glClientActiveTexture(GL_TEXTURE0 + slot - ARRAY_TEXTURE);
    gl.glTexCoordPointer(size, type, stride, offset);
    gl.glClientActiveTexture(unit);
}

// Puts the data of one draw after the data of the last one, and binds it.
// ANGLE on Metal keeps drawing with the first contents if the same buffer is
// filled again at the same offset, so no two draws share a place. Nothing that
// a draw may still read is written: a full buffer gets new storage.
static int scratch_put(GLenum target, unsigned int index, const void *data, size_t size, GLenum usage, size_t *at) {
    enum { ROOM = 256 << 10, ALIGNMENT = 16 };
    static PFNGLMAPBUFFERRANGEPROC map;
    static PFNGLUNMAPBUFFERPROC unmap;
    // The names that ES 1.1 and 2 have too.
    if (!map) map = (PFNGLMAPBUFFERRANGEPROC)gl_symbol("glMapBufferRangeEXT");
    if (!unmap) unmap = (PFNGLUNMAPBUFFERPROC)gl_symbol("glUnmapBufferOES");
    if (!map || !unmap) return 0;
    size_t *room = &current->scratch_room[index], *used = &current->scratch_used[index];
    gl.glBindBuffer(target, current->scratch[index]);
    if (!*room || size > *room - *used) {
        size_t least = (size + ALIGNMENT) * 2;
        if (*room < least) *room = least > ROOM ? least : ROOM;
        gl.glBufferData(target, *room, NULL, usage);
        // New storage alone is not a new place.
        *used = current->scratch_last[index] ? 0 : ALIGNMENT;
    }
    *at = current->scratch_last[index] = *used;
    if (!size) return 1;
    void *to = map(target, *at, size, GL_MAP_WRITE_BIT | GL_MAP_UNSYNCHRONIZED_BIT | GL_MAP_INVALIDATE_RANGE_BIT);
    if (!to) { *room = 0; return 0; }
    memcpy(to, data, size);
    *used = (*at + size + ALIGNMENT - 1) & ~(size_t)(ALIGNMENT - 1);
    if (*used > *room) *used = *room;
    return unmap(target);
}

static int draw_client(void) {
    GLint elements = in32();
    GLenum mode = in32();
    GLint first = in32();
    GLsizei n = in32();
    GLenum type = in32();
    GLsizei instances = in32();
    size_t size;
    const void *indices = in_field(&size);
    unsigned int attributes = in32();
    int legacy = current->version == 1;
    if (in_bad || attributes > SCRATCH - 1 || (!legacy && integer(GL_VERTEX_ARRAY_BINDING))) return refuse();
    if (!current->scratch[0]) gl.glGenBuffers(SCRATCH, current->scratch);
    // ANGLE keeps vertices in GPU buffers: nothing here is read by address.
    // ES 1.1 has no stream usage.
    GLenum usage = legacy ? GL_DYNAMIC_DRAW : GL_STREAM_DRAW;
    GLint array = integer(GL_ARRAY_BUFFER_BINDING), element = integer(GL_ELEMENT_ARRAY_BUFFER_BINDING);
    for (unsigned int i = 0; i < attributes; ++i) {
        GLuint index = in32();
        GLint components = in32();
        GLenum kind = in32();
        unsigned int flags = in32();
        GLsizei stride = in32();
        size_t bytes, at;
        const void *vertices = in_field(&bytes);
        if (in_bad || index >= (legacy ? ARRAY_SLOTS : SCRATCH - 1)) return refuse();
        if (!scratch_put(GL_ARRAY_BUFFER, index, vertices, bytes, usage, &at)) return refuse();
        const void *offset = (const void *)at;
        if (legacy) array_pointer(index, components, kind, stride, offset);
        else if (flags & 2) gl.glVertexAttribIPointer(index, components, kind, stride, offset);
        else gl.glVertexAttribPointer(index, components, kind, flags & 1, stride, offset);
    }
    if (!in_done()) return refuse();
    gl.glBindBuffer(GL_ARRAY_BUFFER, array);
    if (elements) {
        size_t at;
        if (!scratch_put(GL_ELEMENT_ARRAY_BUFFER, SCRATCH - 1, indices, size, usage, &at)) return refuse();
        if (instances == 1) gl.glDrawElements(mode, n, type, (const void *)at);
        else gl.glDrawElementsInstanced(mode, n, type, (const void *)at, instances);
        gl.glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, element);
    } else if (instances == 1) gl.glDrawArrays(mode, first, n);
    else gl.glDrawArraysInstanced(mode, first, n, instances);
    return 1;
}

static int read_buffer(void) {
    GLenum target = in32();
    GLintptr offset = in64();
    GLsizeiptr length = in64();
    unsigned int fetch = in32();
    if (!in_done() || length <= 0 || length > REPLY_LIMIT - 4) return refuse();
    void *mapped = gl.glMapBufferRange(target, offset, length, GL_MAP_READ_BIT);
    unsigned int ok = mapped != NULL;
    unsigned char *o = out_reserve(4 + (ok && fetch ? padded(length) : 0));
    if (!o) return refuse();
    memcpy(o, &ok, 4);
    if (ok && fetch) memcpy(o + 4, mapped, length);
    if (ok) gl.glUnmapBuffer(target);
    return 1;
}

// Tight RGBA rows of a framebuffer, leaving the state of the app as it was.
static GLenum read_rows(GLuint from, GLenum wanted, GLint y, GLsizei width, GLsizei height, void *pixels) {
    // ES 2 has one framebuffer target, no pack buffer and only the alignment.
    static const GLenum names[] = {GL_PACK_ALIGNMENT, GL_PACK_ROW_LENGTH, GL_PACK_SKIP_PIXELS, GL_PACK_SKIP_ROWS};
    // ES 1.1 has only the surface, since no framebuffer extension is offered.
    int full = current->version > 2, plain = current->version == 1, stores = full ? 4 : 1;
    GLenum target = full ? GL_READ_FRAMEBUFFER : GL_FRAMEBUFFER;
    GLint framebuffer = plain ? 0 : integer(full ? GL_READ_FRAMEBUFFER_BINDING : GL_FRAMEBUFFER_BINDING), store[4];
    GLint buffer = full ? integer(GL_PIXEL_PACK_BUFFER_BINDING) : 0, source = wanted;
    for (int i = 0; i < stores; ++i) {
        store[i] = integer(names[i]);
        gl.glPixelStorei(names[i], i ? 0 : 4);
    }
    if (!plain) angle.glBindFramebuffer(target, from);
    if (full) {
        source = integer(GL_READ_BUFFER);
        if (source != (GLint)wanted) angle.glReadBuffer(wanted);
        gl.glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
    }
    gl.glReadPixels(0, y, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    GLenum status = gl.glGetError();
    if (source != (GLint)wanted) angle.glReadBuffer(source);
    if (!plain) angle.glBindFramebuffer(target, framebuffer);
    if (full) gl.glBindBuffer(GL_PIXEL_PACK_BUFFER, buffer);
    for (int i = 0; i < stores; ++i) gl.glPixelStorei(names[i], store[i]);
    return status;
}

// Rows are sent from top to bottom, as Android buffers store them.
static void ios_recycle(struct surface *s);
static int swap(void) {
    unsigned int id = in32();
    GLsizei width = in32(), height = in32();
    if (!in_done() || !id || id != bound.draw || width <= 0 || height <= 0) return refuse();
    struct surface *s = &surfaces[id - 1];
    if (width > s->width || height > s->height) return refuse();
    size_t row = (size_t)width * 4;
    unsigned char *o = out_reserve_full(4 + row * height);
    if (!o) return refuse();
    if (row > swap_line_size) {
        free(swap_line);
        swap_line = malloc(row);
        swap_line_size = swap_line ? row : 0;
        if (!swap_line) return refuse();
    }
    GLenum pending = gl.glGetError();
    unsigned char *pixels = o + 4;
    // The visible part of a surface larger than the window is its top.
    GLuint src_fbo = active_ios_fbo(id);
    GLenum src_buf = src_fbo ? GL_COLOR_ATTACHMENT0 : GL_BACK;
    GLenum status = read_rows(src_fbo, src_buf, s->height - height, width, height, pixels);
    if (pending && !current->error) current->error = pending;
    if (s->ios_starved >= IOS_STARVED) ios_recycle(s);
    if (status) {
        fprintf(stderr, "ANGLE: frame read back %#x\n", status);
        return answer(status == GL_OUT_OF_MEMORY ? EGL_BAD_ALLOC : EGL_BAD_SURFACE);
    }
    unsigned long long f0 = emit_stats ? now_ns() : 0;
    for (GLsizei top = 0, bottom = height - 1; top < bottom; ++top, --bottom) {
        memcpy(swap_line, pixels + top * row, row);
        memcpy(pixels + top * row, pixels + bottom * row, row);
        memcpy(pixels + bottom * row, swap_line, row);
    }
    if (emit_stats) buf_stats.flip_ns += now_ns() - f0;
    unsigned int success = EGL_SUCCESS;
    memcpy(o, &success, 4);
    return 1;
}

// Gives the pixels of an Android buffer to the texture bound to the target.
static int image_texture(void) {
    GLenum target = in32();
    GLsizei width = in32(), height = in32();
    unsigned int format = in32();
    size_t size;
    const void *data = in_field(&size);
    int small = format == IMAGE_565;
    if (!in_done() || width <= 0 || height <= 0 || width > 16384 || height > 16384 || (!small && format != IMAGE_RGBA) ||
        size != (size_t)width * height * (small ? 2 : 4)) return refuse();
    int external = target == TEXTURE_EXTERNAL, full = current->version > 2;
    GLenum unit = integer(GL_ACTIVE_TEXTURE);
    if (external && unit >= GL_TEXTURE0 + TEXTURE_UNITS) return reject();
    if (!external && target != GL_TEXTURE_2D) return refuse();
    if (!(external ? current->external[unit - GL_TEXTURE0] : (GLuint)integer(GL_TEXTURE_BINDING_2D))) return reject();
    ROBUST(image_call, glTexImage2D);
    static const GLenum names[] = {GL_UNPACK_ALIGNMENT, GL_UNPACK_ROW_LENGTH, GL_UNPACK_SKIP_PIXELS, GL_UNPACK_SKIP_ROWS};
    const GLint tight[] = {small ? 2 : 4, 0, 0, 0};
    GLint store[4], source = full ? integer(GL_PIXEL_UNPACK_BUFFER_BINDING) : 0;
    for (int i = 0; i < (full ? 4 : 1); ++i) {
        store[i] = integer(names[i]);
        gl.glPixelStorei(names[i], tight[i]);
    }
    if (source) gl.glBindBuffer(GL_PIXEL_UNPACK_BUFFER, 0);
    struct borrowed b = {0};
    if (external) b = borrow(unit);
    GLint stored = small ? full ? GL_RGB565 : GL_RGB : full ? GL_RGBA8 : GL_RGBA;
    glTexImage2D_robust(GL_TEXTURE_2D, 0, stored, width, height, 0, small ? GL_RGB : GL_RGBA,
                        small ? GL_UNSIGNED_SHORT_5_6_5 : GL_UNSIGNED_BYTE, size, data);
    if (external) give_back(unit, b);
    if (source) gl.glBindBuffer(GL_PIXEL_UNPACK_BUFFER, source);
    for (int i = 0; i < (full ? 4 : 1); ++i) gl.glPixelStorei(names[i], store[i]);
    return 1;
}

// What the app wrote to a texture that is an Android buffer.
static int image_read(void) {
    GLuint texture = in32(), framebuffer = 0;
    GLsizei width = in32(), height = in32();
    if (!in_done() || width <= 0 || height <= 0 || width > 16384 || height > 16384 ||
        (size_t)width * height * 4 > REPLY_LIMIT - 4) return refuse();
    if (current->version == 1 || !angle.glIsTexture(texture)) return answer(0);
    size_t size = (size_t)width * height * 4;
    unsigned char *o = out_reserve_full(4 + size);
    if (!o) return refuse();
    GLenum pending = angle.glGetError(), target = current->version > 2 ? GL_READ_FRAMEBUFFER : GL_FRAMEBUFFER;
    GLint was = integer(current->version > 2 ? GL_READ_FRAMEBUFFER_BINDING : GL_FRAMEBUFFER_BINDING);
    angle.glGenFramebuffers(1, &framebuffer);
    angle.glBindFramebuffer(target, framebuffer);
    angle.glFramebufferTexture2D(target, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture, 0);
    unsigned int ok = !read_rows(framebuffer, GL_COLOR_ATTACHMENT0, 0, width, height, o + 4);
    angle.glBindFramebuffer(target, was);
    angle.glDeleteFramebuffers(1, &framebuffer);
    if (!ok) memset(o + 4, 0, size);
    if (pending && !current->error) current->error = pending;
    memcpy(o, &ok, 4);
    return 1;
}

static int select_objects(unsigned int context, unsigned int draw, unsigned int read);
static void first_clear(struct surface *s);

static int enable_iosurface(void) {
    unsigned int id = in32(), opaque = in32();
    if (!in_done() || !id || id != bound.draw) return refuse();
    struct surface *s = &surfaces[id - 1];
    if (!ios_enabled || ios_hub_port == MACH_PORT_NULL || current->version < 2) return answer(EGL_BAD_MATCH);
    if (s->ios_active) return answer(EGL_SUCCESS);
    if (!s->ios_token) {
        arc4random_buf(&s->ios_token, sizeof(s->ios_token));
        s->ios_token |= 1;
    }
    s->ios_opaque = opaque != 0;
    s->ios_wanted = 1;
    ios_prepare(s);
    if (!s->ios_active) {
        s->ios_wanted = 0;
        ios_release_surface(s);
        return answer(EGL_BAD_ALLOC);
    }
    ios_rebind_default();
    first_clear(s);
    return answer(EGL_SUCCESS);
}

// Every other slot stayed busy for several frames, so the buffers that named
// them are gone. Whoever still shows one of the pictures keeps it.
static void ios_recycle(struct surface *s) {
    for (unsigned int k = 0; k < IOS_SLOTS; ++k)
        if (k != s->ios_slot && s->ios[k].busy) { ios_forget_slot(s, k, s->ios_context == bound.context); ++ios_recycled; }
    s->ios_starved = 0;
}

// Whether the GPU finished everything asked so far. glFinish does not say it:
// on ANGLE Metal it only waits for what was not submitted yet, and making a
// texture or a glFlush of the app submits the frame.
static int gpu_done(void) {
    EGLSyncKHR sync = ios_create_sync(display, EGL_SYNC_FENCE_KHR, NULL);
    if (!sync) { p_eglGetError(); return 0; }
    EGLint result = ios_wait_sync(display, sync, EGL_SYNC_FLUSH_COMMANDS_BIT_KHR, 2000000000);
    ios_destroy_sync(display, sync);
    return result == EGL_CONDITION_SATISFIED_KHR;
}

static int ios_join_samples(struct surface *s) {
    if (bound.read != bound.draw) return 0;
    int full = current->version > 2;
    static PFNGLBLITFRAMEBUFFERPROC blit_2; // OpenGL ES 2 has it by another name
    if (!full && !blit_2) blit_2 = (PFNGLBLITFRAMEBUFFERPROC)gl_symbol("glBlitFramebufferANGLE");
    PFNGLBLITFRAMEBUFFERPROC blit = full ? gl.glBlitFramebuffer : blit_2;
    if (!blit) return 0;
    GLenum pending = angle.glGetError();
    if (pending && !current->error) current->error = pending;
    GLboolean scissor = gl.glIsEnabled(GL_SCISSOR_TEST);
    if (scissor) gl.glDisable(GL_SCISSOR_TEST);
    angle.glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    angle.glBindFramebuffer(GL_DRAW_FRAMEBUFFER, ios_picture(s));
    GLint source = full ? integer(GL_READ_BUFFER) : GL_BACK;
    if (source != GL_BACK) angle.glReadBuffer(GL_BACK);
    blit(0, 0, s->width, s->height, 0, 0, s->width, s->height, GL_COLOR_BUFFER_BIT, GL_NEAREST);
    GLenum failed = angle.glGetError(); // ours, never the app's
    if (source != GL_BACK) angle.glReadBuffer(source);
    angle.glBindFramebuffer(GL_DRAW_FRAMEBUFFER, standing_for(current->draw_fbo, bound.draw));
    angle.glBindFramebuffer(GL_READ_FRAMEBUFFER, standing_for(current->read_fbo, bound.read));
    if (scissor) gl.glEnable(GL_SCISSOR_TEST);
    if (failed) fprintf(stderr, "ANGLE: samples not joined, GL %#x\n", failed);
    return !failed;
}
static int swap_iosurface(void) {
    unsigned int id = in32();
    GLsizei width = in32(), height = in32();
    unsigned int opaque = in32(), low = in32(), high = in32(), returned = in32();
    if (!in_done() || !id || id != bound.draw || width <= 0 || height <= 0) return refuse();
    struct surface *s = &surfaces[id - 1];
    unsigned int *o = (void *)out_reserve(16);
    if (!o) return refuse();
    memset(o, 0, 16);
    // The app can write to its buffers. The worst it can do here is to spoil
    // its own picture: only its slots, of this surface, are looked at.
    unsigned int was = returned & 0xffff;
    if (s->ios_token && s->ios_token == ((unsigned long long)high << 32 | low) && was < IOS_SLOTS &&
        s->ios[was].gen == returned >> 16) {
        // The buffers do not say which frame of the slot they had. The slot is
        // free when all are back.
        if (s->ios[was].stale) --s->ios[was].stale;
        else s->ios[was].busy = 0;
    }
    if (!ios_picture(s) || width != s->width || height != s->height || s->ios_opaque != (opaque != 0)) {
        o[0] = EGL_BAD_MATCH;
        return 1;
    }
    // Know a next one before this one leaves. ios_wake chooses, once the app
    // draws: by then the window may be done with another.
    unsigned int slot = s->ios_slot, next = IOS_SLOTS;
    for (int turn = 0; turn < 2 && next == IOS_SLOTS; ++turn) {
        if (turn) ios_reclaim(s);
        for (unsigned int k = 0; k < IOS_SLOTS; ++k)
            if (k != slot && !s->ios[k].busy && (next == IOS_SLOTS || (!s->ios[next].framebuffer && s->ios[k].framebuffer))) next = k;
    }
    if (next == IOS_SLOTS) {
        ++s->ios_starved;
        ++ios_starved;
        o[0] = EGL_BAD_ACCESS;
        return 1;
    }
    // The name may be read as soon as this answers, by processes that share no
    // fence with this one. So the GPU finishes the picture first. It costs the
    // wait that reading the pixels back also had, and none of the copies.
    unsigned long long from = emit_stats ? now_ns() : 0;
    if ((ios_samples(s) && !ios_join_samples(s)) || !gpu_done()) { o[0] = EGL_BAD_ACCESS; return 1; }
    if (emit_stats) {
        ios_wait_ns += now_ns() - from;
        ++ios_swaps;
        ios_bytes_saved += (unsigned long long)width * height * 4;
    }
    s->ios[slot].frame = ++s->ios_frames;
    CFNumberRef frame = CFNumberCreate(NULL, kCFNumberSInt64Type, &s->ios_frames);
    if (frame) {
        IOSurfaceSetValue(s->ios[slot].surface, IOS_FRAME, frame);
        CFRelease(frame);
    }
    s->ios[slot].busy = 1;
    s->ios_starved = 0;
    s->ios_shown = slot;
    s->ios_slot = next;
    s->ios_blank = 1;
    ios_fresh = now_ns();
    ios_rebind_default();
    o[0] = EGL_SUCCESS;
    o[1] = (unsigned int)s->ios_token;
    o[2] = (unsigned int)(s->ios_token >> 32);
    o[3] = slot | s->ios[slot].gen << 16;
    return 1;
}

// The rows of a picture that the app reads through its Android buffer.
static int read_iosurface(void) {
    unsigned int low = in32(), high = in32(), name = in32();
    GLsizei width = in32(), height = in32();
    unsigned long long token = (unsigned long long)high << 32 | low;
    if (!in_done() || width <= 0 || height <= 0 || width > SURFACE_LIMIT || height > SURFACE_LIMIT) return refuse();
    const struct ios_slot *found = NULL;
    int opaque = 0;
    for (int i = 0; token && i < SURFACES && !found; ++i) {
        const struct surface *s = &surfaces[i];
        if (s->ios_token != token || (name & 0xffff) >= IOS_SLOTS) continue;
        const struct ios_slot *slot = &s->ios[name & 0xffff];
        if (slot->surface && slot->gen == name >> 16 && s->width == width && s->height == height) found = slot, opaque = s->ios_opaque;
    }
    if (!found || IOSurfaceLock(found->surface, kIOSurfaceLockReadOnly, NULL)) return answer(0);
    unsigned int *o = (void *)out_reserve_full(4 + (size_t)width * height * 4);
    if (o) {
        const unsigned char *base = IOSurfaceGetBaseAddress(found->surface);
        o[0] = 1;
        for (GLsizei y = 0; y < height; ++y) {
            const unsigned int *from = (const void *)(base + (size_t)(height - 1 - y) * found->row);
            unsigned int *to = o + 1 + (size_t)y * width;
            for (GLsizei x = 0; x < width; ++x)
                to[x] = (from[x] & 0xff00ff00) | (from[x] >> 16 & 0xff) | (from[x] & 0xff) << 16 | (opaque ? 0xff000000 : 0);
        }
        ++ios_reads;
    }
    IOSurfaceUnlock(found->surface, kIOSurfaceLockReadOnly, NULL);
    return o ? 1 : refuse();
}

static int resize(void) {
    unsigned int id = in32();
    GLsizei width = in32(), height = in32();
    if (!in_done() || !id || id > SURFACES || !surfaces[id - 1].handle || width <= 0 || height <= 0 ||
        width > SURFACE_LIMIT || height > SURFACE_LIMIT) return refuse();
    struct surface *s = &surfaces[id - 1];
    ios_release_surface(s);
    EGLint size[] = {EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE};
    EGLSurface next = p_eglCreatePbufferSurface(display, configs[s->config], size);
    if (!next) return refuse();
    EGLSurface old = s->handle;
    s->handle = next;
    s->width = width;
    s->height = height;
    s->cleared = 0;
    struct batch again = bound;
    bound = (struct batch){0};
    if (again.context && !select_objects(again.context, again.draw, again.read)) return refuse();
    p_eglDestroySurface(display, old);
    return 1;
}

static int context_command(unsigned int op) {
    if (op == OP_glGetIntegerv && in_left == 4 && current->version > 1) {
        // The names that the app gave, never the ones that stand for them.
        GLenum name;
        memcpy(&name, in, 4);
        int shared = name == GL_READ_BUFFER ? on_shared_default(GL_READ_FRAMEBUFFER)
                   : name == GL_DRAW_BUFFER0 && on_shared_default(GL_DRAW_FRAMEBUFFER);
        if (name == GL_FRAMEBUFFER_BINDING || name == GL_READ_FRAMEBUFFER_BINDING || shared) {
            unsigned int *o = (void *)out_reserve(8);
            if (!o) return refuse();
            o[0] = 4;
            o[1] = shared ? integer(name) == GL_NONE ? GL_NONE : GL_BACK
                 : name == GL_READ_FRAMEBUFFER_BINDING ? current->read_fbo : current->draw_fbo;
            return 1;
        }
    }
    if (op == OP_glGetFramebufferAttachmentParameteriv && in_left == 12) {
        static unsigned int words[3];
        memcpy(words, in, 12);
        if (on_shared_default(words[0])) {
            words[1] = shared_point(words[1]);
            in = (const unsigned char *)words; // answered below, as any other
        }
    }
    if ((op == OP_glFramebufferTexture2D || op == OP_glFramebufferTextureLayer || op == OP_glFramebufferRenderbuffer) && in_left >= 4) {
        unsigned int target;
        memcpy(&target, in, 4);
        if (on_shared_default(target)) return reject(); // the default framebuffer takes no images
    }
    switch (op) {
#include "host.inc"
        case OP_glGetError: {
            if (!in_done()) return refuse();
            GLenum value = current->error;
            current->error = GL_NO_ERROR;
            return answer(value ? value : gl.glGetError());
        }
        case OP_glCheckFramebufferStatus: {
            GLenum target = in32();
            return in_done() ? answer(gl.glCheckFramebufferStatus(target)) : refuse();
        }
        case OP_glFlush: gl.glFlush(); return in_done();
        case OP_glFinish: gl.glFinish(); return in_done() ? answer(0) : refuse();
        case OP_glDrawArraysInstanced: {
            GLenum mode = in32();
            GLint first = in32();
            GLsizei n = in32(), instances = in32();
            if (!in_done()) return refuse();
            if (instances == 1) gl.glDrawArrays(mode, first, n);
            else gl.glDrawArraysInstanced(mode, first, n, instances);
            return 1;
        }
        case OP_glDrawElementsInstanced: {
            GLenum mode = in32();
            GLsizei n = in32();
            GLenum type = in32();
            const void *offset = (const void *)(uintptr_t)in64();
            GLsizei instances = in32();
            if (!in_done()) return refuse();
            if (!integer(GL_ELEMENT_ARRAY_BUFFER_BINDING)) return reject();
            if (instances == 1) gl.glDrawElements(mode, n, type, offset);
            else gl.glDrawElementsInstanced(mode, n, type, offset, instances);
            return 1;
        }
        case OP_ARRAY_POINTER: case OP_glVertexAttribPointer: case OP_glVertexAttribIPointer: {
            GLuint index = in32();
            GLint size = in32();
            GLenum type = in32();
            GLboolean normalized = in32() != 0;
            GLsizei stride = in32();
            const void *offset = (const void *)(uintptr_t)in64();
            if (!in_done()) return refuse();
            if (offset && !integer(GL_ARRAY_BUFFER_BINDING)) return reject();
            if (op == OP_ARRAY_POINTER) {
                if (current->version != 1 || index >= ARRAY_SLOTS) return refuse();
                array_pointer(index, size, type, stride, offset);
            } else if (op == OP_glVertexAttribIPointer) gl.glVertexAttribIPointer(index, size, type, stride, offset);
            else gl.glVertexAttribPointer(index, size, type, normalized, stride, offset);
            return 1;
        }
        case OP_glGetPointerv: case OP_glGetVertexAttribPointerv: {
            GLuint index = in32();
            GLenum name = in32();
            void *value = NULL;
            if (!in_done()) return refuse();
            if (op == OP_glGetPointerv) gl.glGetPointerv(name, &value);
            else gl.glGetVertexAttribPointerv(index, name, &value);
            unsigned char *o = out_reserve(8);
            if (!o) return refuse();
            memcpy(o, &value, 8);
            return 1;
        }
        case OP_glTexImage2D: {
            ARGUMENTS(8);
            ROBUST(image_call, glTexImage2D);
            glTexImage2D_robust(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], size, data);
            return 1;
        }
        case OP_glTexSubImage2D: {
            ARGUMENTS(8);
            ROBUST(sub_call, glTexSubImage2D);
            glTexSubImage2D_robust(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], size, data);
            return 1;
        }
        case OP_glTexImage3D: {
            ARGUMENTS(9);
            ROBUST(image3_call, glTexImage3D);
            glTexImage3D_robust(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], size, data);
            return 1;
        }
        case OP_glTexSubImage3D: {
            ARGUMENTS(10);
            ROBUST(sub3_call, glTexSubImage3D);
            glTexSubImage3D_robust(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], size, data);
            return 1;
        }
        // The declared image size is what ANGLE reads.
#define COMPRESSED(n) ARGUMENTS(n); if (data && size && size != items(a[(n) - 1])) return refuse()
        case OP_glCompressedTexImage2D: {
            COMPRESSED(7);
            gl.glCompressedTexImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], data);
            return 1;
        }
        case OP_glCompressedTexSubImage2D: {
            COMPRESSED(8);
            gl.glCompressedTexSubImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], data);
            return 1;
        }
        case OP_glCompressedTexImage3D: {
            COMPRESSED(8);
            gl.glCompressedTexImage3D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], data);
            return 1;
        }
        case OP_glCompressedTexSubImage3D: {
            COMPRESSED(10);
            gl.glCompressedTexSubImage3D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], data);
            return 1;
        }
        case OP_glReadPixels: {
            GLint a[7];
            for (int i = 0; i < 7; ++i) a[i] = in32();
            unsigned long long value = in64();
            if (!in_done() || !a[6] != !integer(GL_PIXEL_PACK_BUFFER_BINDING)) return refuse();
            unsigned char *o = out_reserve(a[6] ? 0 : value);
            if (!o) return refuse();
            GLsizei length, columns, rows;
            ROBUST(read_call, glReadPixels);
            glReadPixels_robust(a[0], a[1], a[2], a[3], a[4], a[5], a[6] ? REPLY_LIMIT : (GLsizei)value,
                                &length, &columns, &rows, a[6] ? (void *)(uintptr_t)value : o);
            return 1;
        }
        case OP_glFenceSync: {
            GLenum condition = in32();
            GLbitfield flags = in32();
            if (!in_done()) return refuse();
            for (unsigned int i = 0; i < SYNCS; ++i) {
                if (syncs[i]) continue;
                syncs[i] = gl.glFenceSync(condition, flags);
                return answer(syncs[i] ? i + 1 : 0);
            }
            reject();
            return answer(0);
        }
        case OP_glIsSync: case OP_glDeleteSync: case OP_glClientWaitSync: case OP_glWaitSync: case OP_glGetSynciv: {
            unsigned int id = in32();
            GLsync sync = id && id <= SYNCS ? syncs[id - 1] : NULL;
            if (op == OP_glIsSync) return in_done() ? answer(sync && gl.glIsSync(sync)) : refuse();
            if (op == OP_glDeleteSync) {
                if (!in_done()) return refuse();
                if (!sync) return reject();
                gl.glDeleteSync(sync);
                syncs[id - 1] = NULL;
                return 1;
            }
            unsigned int argument = in32();
            if (op == OP_glWaitSync) {
                GLuint64 timeout = in64();
                if (!in_done()) return refuse();
                if (!sync) return reject();
                gl.glWaitSync(sync, argument, timeout);
                return 1;
            }
            unsigned int wait = op == OP_glClientWaitSync ? in32() : 0;
            if (!in_done()) return refuse();
            if (!sync) { reject(); return answer(op == OP_glClientWaitSync ? GL_WAIT_FAILED : 0); }
            if (op == OP_glClientWaitSync)
                return answer(gl.glClientWaitSync(sync, argument, wait < 10000000 ? wait : 10000000));
            GLint value = 0;
            GLsizei length = 0;
            gl.glGetSynciv(sync, argument, 1, &length, &value);
            return answer(value);
        }
        case OP_DRAW_CLIENT: return draw_client();
        case OP_IMAGE_TEXTURE: return image_texture();
        case OP_IMAGE_READ: return image_read();
        case OP_READ_BUFFER: return read_buffer();
        case OP_SWAP: return swap();
        case OP_ENABLE_IOSURFACE: return enable_iosurface();
        case OP_SWAP_IOSURFACE: return swap_iosurface();
        case OP_READ_IOSURFACE: return read_iosurface();
        case OP_RESIZE_SURFACE: return resize();
        default: return refuse();
    }
}

// ANGLE on Metal loses the stencil clear of the first frame of a pbuffer: paths
// that Impeller counts in the stencil come out inverted. With several samples it
// loses all of the first frame, unless that begins with a clear of the whole
// surface. All of it starts undefined for the app, so one clear before its first
// command changes nothing it may rely on. Its own state stays.
static void first_clear(struct surface *s) {
    int full = current->version > 2, plain = current->version == 1;
    GLboolean scissor = gl.glIsEnabled(GL_SCISSOR_TEST), discard = full && gl.glIsEnabled(GL_RASTERIZER_DISCARD), depth;
    GLint framebuffer = plain ? 0 : integer(GL_FRAMEBUFFER_BINDING), front = integer(GL_STENCIL_WRITEMASK),
        back = plain ? 0 : integer(GL_STENCIL_BACK_WRITEMASK);
    gl.glGetBooleanv(GL_DEPTH_WRITEMASK, &depth);
    GLint shown = plain ? 0 : active_ios_fbo(bound.draw);
    if (framebuffer != shown) angle.glBindFramebuffer(full ? GL_DRAW_FRAMEBUFFER : GL_FRAMEBUFFER, shown);
    if (scissor) gl.glDisable(GL_SCISSOR_TEST);
    if (discard) gl.glDisable(GL_RASTERIZER_DISCARD);
    gl.glDepthMask(GL_TRUE);
    gl.glStencilMask(~0u);
    int colour = ios_samples(s);
    GLboolean mask[4];
    GLfloat value[4];
    if (colour) {
        gl.glGetBooleanv(GL_COLOR_WRITEMASK, mask);
        gl.glGetFloatv(GL_COLOR_CLEAR_VALUE, value);
        gl.glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_TRUE);
        gl.glClearColor(0, 0, 0, 0);
    }
    gl.glClear(GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT | (colour ? GL_COLOR_BUFFER_BIT : 0));
    if (colour) {
        gl.glColorMask(mask[0], mask[1], mask[2], mask[3]);
        gl.glClearColor(value[0], value[1], value[2], value[3]);
    }
    if (plain) gl.glStencilMask(front);
    else {
        gl.glStencilMaskSeparate(GL_FRONT, front);
        gl.glStencilMaskSeparate(GL_BACK, back);
    }
    gl.glDepthMask(depth);
    if (discard) gl.glEnable(GL_RASTERIZER_DISCARD);
    if (scissor) gl.glEnable(GL_SCISSOR_TEST);
    if (framebuffer != shown) angle.glBindFramebuffer(full ? GL_DRAW_FRAMEBUFFER : GL_FRAMEBUFFER, framebuffer);
    s->cleared = 1;
}
static int select_objects(unsigned int context, unsigned int draw, unsigned int read) {
    if (context == bound.context && draw == bound.draw && read == bound.read) return 1;
    if (context > CONTEXTS || draw > SURFACES || read > SURFACES || !draw != !read) return 0;
    struct context *c = context ? &contexts[context - 1] : NULL;
    EGLSurface d = draw ? surfaces[draw - 1].handle : EGL_NO_SURFACE;
    EGLSurface r = read ? surfaces[read - 1].handle : EGL_NO_SURFACE;
    if ((c && !c->handle) || (draw && !d) || (read && !r)) return 0;
    if (!p_eglMakeCurrent(display, d, r, c ? c->handle : EGL_NO_CONTEXT)) return 0;
    bound = (struct batch){0, context, draw, read};
    current = c;
    if (c) {
        // Another context of the group may have moved a texture in use here.
        join_attachments(GL_DRAW_FRAMEBUFFER);
        join_attachments(GL_READ_FRAMEBUFFER);
        // A context starts with the size of its first surface (EGL 1.5, section
        // 3.7.3). ANGLE Metal leaves it empty.
        if (!c->seen && draw) {
            gl.glViewport(0, 0, surfaces[draw - 1].width, surfaces[draw - 1].height);
            gl.glScissor(0, 0, surfaces[draw - 1].width, surfaces[draw - 1].height);
        }
        c->seen = 1;
        if (draw) ios_prepare(&surfaces[draw - 1]);
        ios_rebind_default();
        if (draw && !surfaces[draw - 1].cleared) first_clear(&surfaces[draw - 1]);
    }
    return 1;
}

static int two(unsigned int first, unsigned int second) {
    unsigned char *o = out_reserve(8);
    if (!o) return REFUSED;
    memcpy(o, &first, 4);
    memcpy(o + 4, &second, 4);
    return 1;
}

// ES 1.1 has no shading language, and its version starts with the profile
// (OpenGL ES 1.1.12, section 6.1.4), which ANGLE leaves out.
static const char *context_string(GLenum name) {
    static char version[256];
    if (current->version != 1) return (const char *)gl.glGetString(name);
    if (name == GL_SHADING_LANGUAGE_VERSION) return "";
    const char *value = (const char *)gl.glGetString(name), *build = value ? strchr(value, '(') : NULL;
    if (name != GL_VERSION || !value) return value;
    snprintf(version, sizeof(version), "OpenGL ES-CM 1.1 %s", build ? build : "");
    return version;
}

static int make_current(void) {
    unsigned int context = in32(), draw = in32(), read = in32(), strings = in32();
    if (!in_done() || !context || context > CONTEXTS || !contexts[context - 1].handle) return refuse();
    struct batch before = bound;
    if (!select_objects(context, draw, read)) {
        EGLint status = p_eglGetError();
        if (!select_objects(before.context, before.draw, before.read)) return refuse();
        return answer(status == EGL_SUCCESS ? EGL_BAD_MATCH : status);
    }
    if (!strings) return answer(EGL_SUCCESS);
    static const GLenum names[] = {GL_VENDOR, GL_RENDERER, GL_VERSION, GL_SHADING_LANGUAGE_VERSION, GL_EXTENSIONS};
    size_t total = 4;
    for (int i = 0; i < 5; ++i) {
        const char *value = context_string(names[i]);
        if (!value || strlen(value) > 65536) return refuse();
        total += 4 + padded(strlen(value));
    }
    unsigned char *o = out_reserve(total);
    if (!o) return refuse();
    unsigned int success = EGL_SUCCESS;
    memcpy(o, &success, 4);
    o += 4;
    for (int i = 0; i < 5; ++i) {
        const char *value = context_string(names[i]);
        unsigned int size = strlen(value);
        memcpy(o, &size, 4);
        memcpy(o + 4, value, size);
        o += 4 + padded(size);
    }
    fprintf(stderr, "ANGLE: context %u %s\n", context, gl.glGetString(GL_VERSION));
    return 1;
}

static int display_command(unsigned int op) {
    switch (op) {
        case OP_CAPABILITIES: {
            if (!in_done()) return refuse();
            unsigned int caps = (ios_enabled && ios_hub_port != MACH_PORT_NULL) ? CAP_IOSURFACE : 0;
            return answer(caps);
        }
        case OP_CONFIGS: {
            if (!in_done()) return refuse();
            unsigned char *o = out_reserve(4 + config_count * sizeof(int) * CONFIG_FIELDS);
            if (!o) return refuse();
            memcpy(o, &config_count, 4);
            o += 4;
            for (int i = 0; i < config_count; ++i) {
                for (int j = 0; j < CONFIG_FIELDS; ++j, o += 4) {
                    EGLint value = 0;
                    if (!p_eglGetConfigAttrib(display, configs[i], config_fields[j], &value)) p_eglGetError();
                    memcpy(o, &value, 4);
                }
            }
            return 1;
        }
        case OP_CREATE_CONTEXT: {
            int config = in32();
            unsigned int share = in32(), version = in32(), id = 0;
            if (!in_done() || config < -1 || config >= config_count || share > CONTEXTS || version < 1 || version > 3 ||
                (share && !contexts[share - 1].handle)) return refuse();
            while (id < CONTEXTS && contexts[id].handle) ++id;
            if (id == CONTEXTS) return two(EGL_BAD_ALLOC, 0);
            // No upgrade of ES 2 to ES 3, no vertices by address, and no
            // uninitialized memory visible to the app.
            // Version 1 means 1.1, as in Android.
            EGLint attributes[] = {EGL_CONTEXT_CLIENT_VERSION, version, 0x30FB, version == 1, 0x3483, EGL_FALSE, 0x3452, EGL_FALSE,
                                   0x3453, EGL_TRUE, EGL_NONE};
            EGLContext c = p_eglCreateContext(display, config < 0 ? NULL : configs[config],
                                              share ? contexts[share - 1].handle : EGL_NO_CONTEXT, attributes);
            if (!c) return two(p_eglGetError(), 0);
            static unsigned int groups;
            contexts[id] = (struct context){.handle = c, .group = share ? contexts[share - 1].group : ++groups,
                                            .version = version};
            return two(EGL_SUCCESS, id + 1);
        }
        case OP_CREATE_SURFACE: {
            unsigned int config = in32(), id = 0;
            int width = in32(), height = in32();
            if (!in_done() || config >= (unsigned int)config_count) return refuse();
            while (id < SURFACES && surfaces[id].handle) ++id;
            if (id == SURFACES || width <= 0 || height <= 0 || width > SURFACE_LIMIT || height > SURFACE_LIMIT)
                return two(EGL_BAD_ALLOC, 0);
            EGLint size[] = {EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE};
            EGLSurface s = p_eglCreatePbufferSurface(display, configs[config], size);
            if (!s) return two(p_eglGetError(), 0);
            surfaces[id] = (struct surface){.handle = s, .config = config, .width = width, .height = height};
            return two(EGL_SUCCESS, id + 1);
        }
        case OP_MAKE_CURRENT: return make_current();
        case OP_DESTROY_CONTEXT: {
            unsigned int id = in32();
            if (!in_done() || !id || id > CONTEXTS || !contexts[id - 1].handle) return refuse();
            for (int i = 0; i < SURFACES; ++i) if (surfaces[i].ios_context == id) ios_leave_context(&surfaces[i]);
            if (bound.context == id && !select_objects(0, 0, 0)) return refuse();
            p_eglDestroyContext(display, contexts[id - 1].handle);
            detach_if(&contexts[id - 1], 0, 0, 0);
            count_moved();
            contexts[id - 1] = (struct context){0};
            return 1;
        }
        case OP_DESTROY_SURFACE: {
            unsigned int id = in32();
            if (!in_done() || !id || id > SURFACES || !surfaces[id - 1].handle) return refuse();
            ios_release_surface(&surfaces[id - 1]);
            if ((bound.draw == id || bound.read == id) && !select_objects(0, 0, 0)) return refuse();
            p_eglDestroySurface(display, surfaces[id - 1].handle);
            surfaces[id - 1] = (struct surface){0};
            return 1;
        }
        default: return refuse();
    }
}

// 1 when complete, 0 at the end of the stream, -1 when it broke.
static int transfer(int fd, void *data, size_t left, int sending) {
    char *bytes = data;
    size_t total = left;
    while (left) {
        ssize_t n = sending ? write(fd, bytes, left) : read(fd, bytes, left);
        if (n < 0 && errno == EINTR) continue;
        if (n == 0 || (n < 0 && (errno == EPIPE || errno == ECONNRESET))) return left == total && !sending ? 0 : -1;
        if (n < 0) return -1;
        bytes += n;
        left -= n;
    }
    return 1;
}

static int serve(int channel) {
    unsigned links = 0;
    unsigned long long link_time = 0;
    int status = 7, size = 1 << 20;
    // Larger than the default 8 KiB of the system. A smaller value only
    // costs more switches.
    setsockopt(channel, SOL_SOCKET, SO_SNDBUF, &size, sizeof(size));
    setsockopt(channel, SOL_SOCKET, SO_RCVBUF, &size, sizeof(size));
    if (!p_eglGetConfigs(display, configs, CONFIG_LIMIT, &config_count)) return 7;
    unsigned char *bytes = NULL;
    size_t capacity = 0;
    int greeted = 0;
    unsigned int op = 0;
    if (emit_stats) getrusage(RUSAGE_SELF, &buf_stats.ru_start);
    for (;;) {
        if (zephyr_mode == MODE_ZEPHYR_ADAPTIVE && (out_mapped || swap_line || ios_fresh)) {
            struct pollfd pfd = {.fd = channel, .events = POLLIN};
            int timeout_ms = host_idle_ms();
            int pr;
            do { pr = poll(&pfd, 1, timeout_ms); } while (pr < 0 && errno == EINTR);
            if (pr == 0) {
                out_release();
                scratch_release();
                ios_quiet();
                if (emit_stats) buf_stats.idle_releases++;
                continue;
            }
            if (pr < 0) { status = 0; break; }
        }
        struct batch batch;
        int got = transfer(channel, &batch, sizeof(batch), 0);
        // The app ends by closing, also with a request in progress.
        if (got <= 0) { status = 0; break; }
        if (batch.bytes < 8 || batch.bytes > BATCH_LIMIT || batch.bytes % 4) break;
        if (batch.bytes > capacity) {
            free(bytes);
            bytes = malloc(batch.bytes);
            capacity = bytes ? batch.bytes : 0;
            if (!bytes) break;
        }
        if (transfer(channel, bytes, batch.bytes, 0) <= 0) { status = 0; break; }
        if (batch.context && !select_objects(batch.context, batch.draw, batch.read)) break;
        if (batch.context && batch.draw) ios_wake(batch.draw);
        if (batch.context && batch.read != batch.draw) ios_wake(batch.read);
        const unsigned char *at = bytes;
        size_t left = batch.bytes;
        out_ready = 0;
        while (left) {
            unsigned int head[2];
            if (left < 8 || out_ready) goto malformed; // a reply ends the batch
            memcpy(head, at, 8);
            if (head[1] > left - 8 || head[1] % 4) goto malformed;
            in = at + 8;
            in_left = head[1];
            in_bad = 0;
            op = head[0];
            int handled;
            if (!greeted) {
                handled = op == OP_HELLO && in32() == WIRE_REVISION && in_done() && answer(WIRE_REVISION);
                greeted = handled;
            } else {
                uint64_t before = op == OP_glLinkProgram ? clock_gettime_nsec_np(CLOCK_UPTIME_RAW) : 0;
                handled = batch.context ? context_command(op) : display_command(op);
                if (before) link_time += clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - before, ++links;
            }
            if (!handled) goto malformed;
            at += 8 + head[1];
            left -= 8 + head[1];
        }
        if (out_ready) {
            unsigned int length = out_length;
            memcpy(out, &length, 4);
            if (transfer(channel, out, out_length + 4, 1) <= 0) { status = 0; break; }
            out_trim();
        }
    }
malformed:
    fprintf(stderr, "ANGLE: linked %u programs in %llu ms\n", links, link_time / 1000000);
    if (emit_stats) {
        struct rusage ru_end;
        getrusage(RUSAGE_SELF, &ru_end);
        long long ut_ms = (ru_end.ru_utime.tv_sec - buf_stats.ru_start.ru_utime.tv_sec) * 1000LL +
                          (ru_end.ru_utime.tv_usec - buf_stats.ru_start.ru_utime.tv_usec) / 1000LL;
        long long st_ms = (ru_end.ru_stime.tv_sec - buf_stats.ru_start.ru_stime.tv_sec) * 1000LL +
                          (ru_end.ru_stime.tv_usec - buf_stats.ru_start.ru_stime.tv_usec) / 1000LL;
        fprintf(stderr,
                "ANGLE_STATS: mode=%d allocs=%llu alloc_bytes=%llu reuses=%llu releases=%llu idle_releases=%llu shrink_releases=%llu alloc_us=%llu flip_us=%llu ios_swaps=%llu ios_bytes_saved=%llu ios_wait_us=%llu ios_made=%llu ios_starved=%llu ios_recycled=%llu ios_reads=%llu ios_idled=%llu ios_early=%llu minflt=%ld majflt=%ld utime_ms=%lld stime_ms=%lld\n",
                zephyr_mode, buf_stats.alloc_count, buf_stats.alloc_bytes, buf_stats.reuse_count,
                buf_stats.release_count, buf_stats.idle_releases, buf_stats.shrink_releases,
                buf_stats.alloc_ns / 1000ULL, buf_stats.flip_ns / 1000ULL,
                ios_swaps, ios_bytes_saved, ios_wait_ns / 1000ULL, ios_made, ios_starved, ios_recycled, ios_reads, ios_idled, ios_early,
                ru_end.ru_minflt - buf_stats.ru_start.ru_minflt,
                ru_end.ru_majflt - buf_stats.ru_start.ru_majflt, ut_ms, st_ms);
    }
    if (status) fprintf(stderr, "ANGLE: rejected request %u, EGL %#x\n", op, p_eglGetError());
    out_release();
    scratch_release();
    free(bytes);
    for (int i = 0; i < SURFACES; ++i) ios_release_surface(&surfaces[i]);
    if (ios_hub_port != MACH_PORT_NULL) { mach_port_deallocate(mach_task_self(), ios_hub_port); ios_hub_port = MACH_PORT_NULL; }
    if (!select_objects(0, 0, 0)) status = status ? status : 6;
    for (int i = 0; i < CONTEXTS; ++i) if (contexts[i].handle) p_eglDestroyContext(display, contexts[i].handle);
    for (int i = 0; i < SURFACES; ++i) if (surfaces[i].handle) p_eglDestroySurface(display, surfaces[i].handle);
    if (!p_eglTerminate(display) || !p_eglReleaseThread()) status = status ? status : 6;
    close(channel);
    return status;
}

static int self_test(void) {
    EGLint count = 0;
    EGLint rgba[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                    EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE};
    EGLint size[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE};
    EGLint version[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
    EGLSurface surface = EGL_NO_SURFACE;
    EGLContext context = EGL_NO_CONTEXT;
    int rc = 5;
    if (!p_eglChooseConfig(display, rgba, configs, 1, &count) || count != 1) goto done;
    surface = p_eglCreatePbufferSurface(display, configs[0], size);
    if (!surface) goto done;
    context = p_eglCreateContext(display, configs[0], EGL_NO_CONTEXT, version);
    if (!context || !p_eglMakeCurrent(display, surface, surface, context)) goto done;
    const char *renderer = (const char *)gl.glGetString(GL_RENDERER);
    unsigned char pixel[4] = {0};
    gl.glClearColor(1, 0, 1, 1);
    gl.glClear(GL_COLOR_BUFFER_BIT);
    gl.glReadPixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, pixel);
    printf("renderer=%s rgba=%u,%u,%u,%u\n", renderer ? renderer : "unknown", pixel[0], pixel[1], pixel[2], pixel[3]);
    if (renderer && strstr(renderer, "Metal") && gl.glGetError() == GL_NO_ERROR &&
        !memcmp(pixel, (unsigned char[]){255, 0, 255, 255}, 4)) rc = 0;
    if (!p_eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT)) rc = 6;
done:
    if (rc) fprintf(stderr, "EGL status %#x\n", p_eglGetError());
    if (context && !p_eglDestroyContext(display, context)) rc = 6;
    if (surface && !p_eglDestroySurface(display, surface)) rc = 6;
    if (!p_eglTerminate(display)) rc = 6;
    if (!p_eglReleaseThread()) rc = 6;
    return rc;
}

int main(int argc, char **argv) {
    // channel [directory of this app's linked programs] [--zephyr=N,W,C,STREAK,THRESH|--zephyr-eager=THRESH] [--keep-memset] [--stats]
    int channel = argc > 1 ? atoi(argv[1]) : -1;
    if (argc > 1) {
        char request = 0;
        int arg = 2;
        if (argc > 7 || channel < 3) return 7;
        if (arg < argc && argv[arg][0] != '-') {
            char real[1024];
            if (!realpath(argv[arg], real) || strcmp(real, argv[arg]) || strpbrk(real, "\"\\")) return 7;
            cache_directory = argv[arg++];
        }
        while (arg < argc) {
            if (strncmp(argv[arg], "--zephyr=", 9) == 0 && zephyr_mode == MODE_LEGACY && parse_policy(argv[arg])) {
                zephyr_mode = MODE_ZEPHYR_ADAPTIVE;
            } else if (strncmp(argv[arg], "--zephyr-eager=", 15) == 0 && zephyr_mode == MODE_LEGACY) {
                char trail = 0;
                unsigned long thresh = 0;
                if (sscanf(argv[arg], "--zephyr-eager=%lu%c", &thresh, &trail) != 1 || thresh < 4096 || thresh > (16u << 20))
                    return 7;
                qgk_policy.mapped_threshold = (size_t)thresh;
                zephyr_mode = MODE_ZEPHYR_EAGER;
            } else if (strcmp(argv[arg], "--keep-memset") == 0 && !keep_memset) {
                keep_memset = 1;
            } else if (strcmp(argv[arg], "--stats") == 0 && !emit_stats) {
                emit_stats = 1;
            } else if (strcmp(argv[arg], "--iosurface") == 0 && ios_hub_port == MACH_PORT_NULL) {
                mach_port_array_t ports = NULL;
                mach_msg_type_number_t count = 0;
                if (mach_ports_lookup(mach_task_self(), &ports, &count) != KERN_SUCCESS || !ports) return 7;
                if (count > 2 && ports[2] != MACH_PORT_NULL) ios_hub_port = ports[2];
                mach_port_t cleared[3] = { count > 0 ? ports[0] : MACH_PORT_NULL,
                                           count > 1 ? ports[1] : MACH_PORT_NULL, MACH_PORT_NULL };
                mach_ports_register(mach_task_self(), cleared, 3);
                vm_deallocate(mach_task_self(), (vm_address_t)ports, count * sizeof(mach_port_t));
                if (ios_hub_port == MACH_PORT_NULL) return 7;
            } else {
                return 7;
            }
            arg++;
        }
        signal(SIGPIPE, SIG_IGN);
        int got = transfer(channel, &request, 1, 0);
        if (!got) return 0;
        if (got != 1 || request != 'D') return 7;
    }
    // Every frame of the window in front waits for this thread, and so does the
    // Metal compiler, which works at the priority of whoever asks. At the
    // default one a busy Mac could hold the first frame for over 20 seconds.
    if (pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0)) return 5;
    int status = load();
    if (status) return status;
    if (channel < 0) return self_test();
    follow_attachments();
    if (cache_directory) open_cache();
    if (!confine()) return 8;
    return serve(channel);
}
