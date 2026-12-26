// EGL 1.4 and OpenGL ES 1.1/2.0/3.0 driver of the hosted app. Commands are
// batched per context and executed by an ANGLE provider in another process.
// Handles are guest-local. No pointer crosses the channel.
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <android/hardware_buffer.h>
#include <android/native_window.h>
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include "wire.h"
#include "ops.h"
#include "legacy.h"

// Vendor interface of libnativewindow, absent from the NDK headers.
typedef struct ANativeWindowBuffer ANativeWindowBuffer;
int ANativeWindow_dequeueBuffer(ANativeWindow *, ANativeWindowBuffer **, int *);
int ANativeWindow_queueBuffer(ANativeWindow *, ANativeWindowBuffer *, int);
int ANativeWindow_cancelBuffer(ANativeWindow *, ANativeWindowBuffer *, int);
int ANativeWindow_setUsage(ANativeWindow *, uint64_t);
int ANativeWindow_setBuffersFormat(ANativeWindow *, int32_t);
int ANativeWindow_query(const ANativeWindow *, int, int *);
AHardwareBuffer *ANativeWindowBuffer_getHardwareBuffer(ANativeWindowBuffer *);
enum { QUERY_DEFAULT_WIDTH = 6, QUERY_DEFAULT_HEIGHT = 7 };
// The start of ANativeWindow in system/window.h, up to the hook that says who
// reads the buffers. ANativeWindow_query refuses that question.
struct window_hooks {
    int magic, version;
    void *reserved[4], *references[2];
    uint32_t flags;
    int intervals[2];
    float dpi[2];
    intptr_t oem[4];
    void *deprecated[4], *query;
    int (*perform)(ANativeWindow *, int, ...);
};
_Static_assert(offsetof(struct window_hooks, perform) == 152, "system/window.h of Android on 64 bits");
enum { WINDOW_MAGIC = '_' << 24 | 'w' << 16 | 'n' << 8 | 'd', GET_CONSUMER_USAGE64 = 31 };

enum {
    ATTRIBUTES = 32,
    MAPPINGS = 8,
    BATCH_START = 64 << 10,
    TRANSFER = 256 << 10,
    CONTEXT_LOST = 0x0507,
    PROGRAM_BINARY_FORMATS = 0x87FE,
    SHADER_BINARY_FORMATS = 0x8DF9,
};

struct surface {
    unsigned int id;
    int width, height, config, current, destroyed, ios_active, ios_tried;
    ANativeWindow *window;
};

struct attribute {
    const void *pointer;
    GLint size;
    GLenum type;
    GLsizei stride;
    GLuint divisor;
    unsigned char normalized, integer, enabled, client;
};

struct mapping {
    GLenum target;
    GLintptr offset;
    GLsizeiptr length;
    GLbitfield access;
    unsigned char *bytes;
};

struct pixels {
    GLint alignment, row, image, skip_pixels, skip_rows, skip_images;
};

struct context {
    unsigned int id;
    int config, version, current, destroyed, lost_reported;
    struct surface *draw, *read;
    GLenum error;
    // struct batch followed by commands.
    unsigned char *bytes;
    size_t used, capacity;
    char *strings[5];
    char **extensions;
    int extension_count;
    // Only what is needed to know if a pointer argument is an offset.
    GLuint array, element, unpack_buffer, pack_buffer, vao, client_texture;
    struct pixels unpack, pack;
    struct attribute attributes[ATTRIBUTES];
    struct mapping mappings[MAPPINGS];
    GLuint unit, external[TEXTURE_UNITS], flat[TEXTURE_UNITS];
    struct sibling *siblings;
};

// An Android buffer that textures can take. Its contents are copied each time
// a texture is given the image, which consumers do for every new frame.
struct image {
    AHardwareBuffer *buffer;
};
// A 2D texture that was given an image. What GL writes to it goes back to the
// buffer at the next flush, before anybody else may look at it.
struct sibling {
    struct sibling *next;
    AHardwareBuffer *buffer;
    GLuint texture;
    int written, target; // a render target may be written by any later draw
};

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int channel = -1, lost, ios_capable;
static size_t reply_left;
static char display_token;
static int config_count, provider_configs, configs[CONFIG_LIMIT][CONFIG_FIELDS];
static _Thread_local EGLint error = EGL_SUCCESS;
static _Thread_local struct context *tls;

static struct context *active(void) { return tls; }

// Transport. The caller holds the lock.
static int send_all(const void *data, size_t left) {
    const char *bytes = data;
    while (left) {
        ssize_t n = TEMP_FAILURE_RETRY(send(channel, bytes, left < TRANSFER ? left : TRANSFER, MSG_NOSIGNAL));
        if (n <= 0) return 0;
        bytes += n;
        left -= n;
    }
    return 1;
}

static int receive_all(void *data, size_t left) {
    char *bytes = data;
    while (left) {
        ssize_t n = TEMP_FAILURE_RETRY(recv(channel, bytes, left < TRANSFER ? left : TRANSFER, 0));
        if (n <= 0) return 0;
        bytes += n;
        left -= n;
    }
    return 1;
}

static void lose(void) {
    if (channel >= 0) close(channel);
    channel = -1;
    reply_left = 0;
    if (!lost) fputs("EGL: provider lost\n", stderr);
    lost = 1;
}

static void receive(void *data, size_t size) {
    char discard[256];
    if (size > reply_left) size = reply_left;
    reply_left -= size;
    if (data) {
        if (!receive_all(data, size)) lose();
        return;
    }
    while (size) {
        size_t n = size < sizeof(discard) ? size : sizeof(discard);
        if (!receive_all(discard, n)) return lose();
        size -= n;
    }
}

static int flush_locked(struct context *c) {
    if (lost) return 0;
    if (c->used == sizeof(struct batch)) return 1;
    struct batch header = {c->used - sizeof(header), c->id, c->draw ? c->draw->id : 0, c->read ? c->read->id : 0};
    memcpy(c->bytes, &header, sizeof(header));
    int ok = send_all(c->bytes, c->used);
    c->used = sizeof(header);
    if (c->capacity > 1 << 20) {
        free(c->bytes);
        c->bytes = malloc(BATCH_START);
        c->capacity = BATCH_START;
    }
    if (!ok || !c->bytes) lose();
    return !lost;
}

static int flush(struct context *c) {
    pthread_mutex_lock(&lock);
    int ok = flush_locked(c);
    pthread_mutex_unlock(&lock);
    return ok;
}

static unsigned char *put(struct context *c, unsigned int op, size_t size) {
    size = padded(size);
    if (size > BATCH_LIMIT - 1024) { c->error = GL_OUT_OF_MEMORY; return NULL; }
    if (lost) return NULL;
    size_t need = size + 8;
    if (c->used + need > c->capacity && c->used > sizeof(struct batch) && !flush(c)) return NULL;
    if (c->used + need > c->capacity) {
        unsigned char *grown = realloc(c->bytes, c->used + need);
        if (!grown) { c->error = GL_OUT_OF_MEMORY; return NULL; }
        c->bytes = grown;
        c->capacity = c->used + need;
    }
    unsigned char *p = c->bytes + c->used;
    c->used += need;
    unsigned int head[2] = {op, (unsigned int)size};
    memcpy(p, head, sizeof(head));
    return p + sizeof(head);
}

static unsigned char *put32(unsigned char *p, unsigned int value) { memcpy(p, &value, 4); return p + 4; }
static unsigned char *put64(unsigned char *p, unsigned long long value) { memcpy(p, &value, 8); return p + 8; }
static unsigned char *putf(unsigned char *p, float value) { memcpy(p, &value, 4); return p + 4; }
static unsigned char *put_field(unsigned char *p, const void *data, size_t size) {
    p = put32(p, size);
    memset(p + size, 0, padded(size) - size);
    if (size) memcpy(p, data, size);
    return p + padded(size);
}

static size_t text(const char *value) { return strlen(value) + 1; }
static size_t string_size(const GLchar *const *strings, const GLint *lengths, int i) {
    return lengths && lengths[i] >= 0 ? (size_t)lengths[i] : strlen(strings[i]);
}
static size_t strings_size(GLsizei n, const GLchar *const *strings, const GLint *lengths) {
    size_t total = 0;
    for (int i = 0; i < n; ++i) total += 4 + padded(string_size(strings, lengths, i));
    return total;
}
static unsigned char *put_strings(unsigned char *p, GLsizei n, const GLchar *const *strings, const GLint *lengths) {
    for (int i = 0; i < n; ++i) p = put_field(p, strings[i], string_size(strings, lengths, i));
    return p;
}

// Sends the batch and waits for the reply of its last command. Holds the
// lock until sync_end.
static int sync_begin(struct context *c) {
    pthread_mutex_lock(&lock);
    unsigned int size;
    if (flush_locked(c)) {
        if (receive_all(&size, 4) && size <= REPLY_LIMIT) {
            reply_left = size;
            return 1;
        }
        lose();
    }
    pthread_mutex_unlock(&lock);
    return 0;
}
static void take(void *data, size_t size) {
    receive(data, size);
    receive(NULL, padded(size) - size);
}
static size_t take_values(void *data) {
    unsigned int size = 0;
    receive(&size, 4);
    if (size > VALUES_LIMIT) return 0;
    receive(data, size);
    return size;
}
static void sync_end(void) {
    receive(NULL, reply_left);
    pthread_mutex_unlock(&lock);
}

#include "guest.inc"

static void set_error(struct context *c, GLenum value) { if (!c->error) c->error = value; }

// Pixel layout, OpenGL ES 3.0.6 tables 3.2 to 3.5 and section 3.7.2.
struct layout { size_t row, stride, image, skip, total; };

static size_t pixel_size(GLenum format, GLenum type) {
    switch (type) {
        case GL_UNSIGNED_SHORT_5_6_5: case GL_UNSIGNED_SHORT_4_4_4_4: case GL_UNSIGNED_SHORT_5_5_5_1: return 2;
        case GL_UNSIGNED_INT_2_10_10_10_REV: case GL_UNSIGNED_INT_10F_11F_11F_REV:
        case GL_UNSIGNED_INT_5_9_9_9_REV: case GL_UNSIGNED_INT_24_8: return 4;
        case GL_FLOAT_32_UNSIGNED_INT_24_8_REV: return 8;
    }
    size_t channels, bytes;
    switch (format) {
        case GL_RED: case GL_RED_INTEGER: case GL_ALPHA: case GL_LUMINANCE: case GL_DEPTH_COMPONENT: channels = 1; break;
        case GL_RG: case GL_RG_INTEGER: case GL_LUMINANCE_ALPHA: channels = 2; break;
        case GL_RGB: case GL_RGB_INTEGER: case 0x8C40 /* SRGB_EXT */: channels = 3; break;
        case GL_RGBA: case GL_RGBA_INTEGER: case 0x80E1 /* BGRA_EXT */: case 0x8C42 /* SRGB_ALPHA_EXT */: channels = 4; break;
        default: return 0;
    }
    switch (type) {
        case GL_UNSIGNED_BYTE: case GL_BYTE: bytes = 1; break;
        case GL_UNSIGNED_SHORT: case GL_SHORT: case GL_HALF_FLOAT: case 0x8D61 /* HALF_FLOAT_OES */: bytes = 2; break;
        case GL_UNSIGNED_INT: case GL_INT: case GL_FLOAT: bytes = 4; break;
        default: return 0;
    }
    return channels * bytes;
}

static struct layout layout(const struct pixels *store, int volume, GLsizei width, GLsizei height, GLsizei depth,
                            GLenum format, GLenum type) {
    struct layout l = {0};
    size_t pixel = pixel_size(format, type);
    if (!pixel || width <= 0 || height <= 0 || depth <= 0) return l;
    size_t a = store->alignment;
    l.row = pixel * width;
    l.stride = (pixel * (store->row ? store->row : width) + a - 1) / a * a;
    l.image = l.stride * (volume && store->image ? store->image : height);
    l.skip = pixel * store->skip_pixels + l.stride * store->skip_rows + (volume ? l.image * store->skip_images : 0);
    l.total = l.skip + l.image * (depth - 1) + l.stride * (height - 1) + l.row;
    return l;
}

// Pixel source: 0 for none, 1 for inline bytes and 2 for a buffer offset.
static size_t source_size(struct context *c, const void *data, size_t size) {
    return 4 + (c->unpack_buffer ? 8 : 4 + padded(data ? size : 0));
}
static unsigned char *put_source(struct context *c, unsigned char *p, const void *data, size_t size) {
    if (c->unpack_buffer) return put64(put32(p, 2), (uintptr_t)data);
    return put_field(put32(p, data ? 1 : 0), data, data ? size : 0);
}

static void upload(unsigned int op, const GLint *args, int n, const void *data, size_t size) {
    struct context *c = active();
    if (!c) return;
    unsigned char *p = put(c, op, 4 * n + source_size(c, data, size));
    if (!p) return;
    for (int i = 0; i < n; ++i) p = put32(p, args[i]);
    put_source(c, p, data, size);
}
#define UPLOAD(op, data, size, ...) do { \
    GLint args[] = {__VA_ARGS__}; \
    upload(op, args, sizeof(args) / sizeof(args[0]), data, size); \
} while (0)

static struct sibling **sibling_of(struct context *c, GLuint texture) {
    struct sibling **at = &c->siblings;
    while (*at && (*at)->texture != texture) at = &(*at)->next;
    return at;
}
static void wrote_texture(GLenum target, GLint level) {
    struct sibling *s = target == GL_TEXTURE_2D && !level ? *sibling_of(tls, tls->flat[tls->unit]) : NULL;
    if (s) s->written = 1;
}
// Brings what GL wrote back to the Android buffer.
static void store_image(struct context *c, struct sibling *s) {
    if (!s->written && !s->target) return;
    s->written = 0;
    AHardwareBuffer_Desc d = {0};
    AHardwareBuffer_describe(s->buffer, &d);
    unsigned char *out = NULL, *p = put(c, OP_IMAGE_READ, 12);
    unsigned int found = 0;
    if (!p) return;
    put32(put32(put32(p, s->texture), d.width), d.height);
    if (AHardwareBuffer_lock(s->buffer, AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN, -1, NULL, (void **)&out)) out = NULL;
    size_t row = (size_t)d.width * 4;
    unsigned char *line = d.format == IMAGE_565 ? malloc(row) : NULL;
    if (sync_begin(c)) {
        receive(&found, 4);
        if (found && out && reply_left == row * d.height && (d.format != IMAGE_565 || line)) {
            for (uint32_t y = 0; y < d.height; ++y) {
                if (d.format != IMAGE_565) { receive(out + (size_t)y * d.stride * 4, row); continue; }
                receive(line, row);
                uint16_t *to = (uint16_t *)out + (size_t)y * d.stride;
                for (uint32_t x = 0; x < d.width; ++x)
                    to[x] = (line[x * 4] >> 3) << 11 | (line[x * 4 + 1] >> 2) << 5 | line[x * 4 + 2] >> 3;
            }
        } else found = 0;
        sync_end();
    }
    if (!found && !lost) fprintf(stderr, "EGL: image of texture %u was not stored\n", s->texture);
    free(line);
    if (out) AHardwareBuffer_unlock(s->buffer, NULL);
}
static void store_images(struct context *c) {
    for (struct sibling *s = c->siblings; s; s = s->next) store_image(c, s);
}
static void forget_sibling(struct context *c, GLuint texture, int store) {
    struct sibling **at = sibling_of(c, texture), *s = *at;
    if (!s) return;
    if (store) store_image(c, s);
    *at = s->next;
    AHardwareBuffer_release(s->buffer);
    free(s);
}

void glTexImage2D(GLenum target, GLint level, GLint internal, GLsizei w, GLsizei h, GLint border, GLenum format,
                  GLenum type, const void *data) {
    if (!tls) return;
    // New storage no longer belongs to the image.
    if (target == GL_TEXTURE_2D && !level) forget_sibling(tls, tls->flat[tls->unit], 1);
    UPLOAD(OP_glTexImage2D, data, layout(&tls->unpack, 0, w, h, 1, format, type).total,
           target, level, internal, w, h, border, format, type);
}
void glTexSubImage2D(GLenum target, GLint level, GLint x, GLint y, GLsizei w, GLsizei h, GLenum format, GLenum type,
                     const void *data) {
    if (!tls) return;
    UPLOAD(OP_glTexSubImage2D, data, layout(&tls->unpack, 0, w, h, 1, format, type).total,
           target, level, x, y, w, h, format, type);
    wrote_texture(target, level);
}
void glCopyTexSubImage2D(GLenum target, GLint level, GLint x, GLint y, GLint left, GLint bottom, GLsizei w, GLsizei h) {
    send_glCopyTexSubImage2D(target, level, x, y, left, bottom, w, h);
    wrote_texture(target, level);
}
void glFramebufferTexture2D(GLenum target, GLenum point, GLenum face, GLuint texture, GLint level) {
    struct sibling *s = tls && !level ? *sibling_of(tls, texture) : NULL;
    if (s) s->target = 1;
    send_glFramebufferTexture2D(target, point, face, texture, level);
}

void glActiveTexture(GLenum unit) {
    if (tls && unit >= GL_TEXTURE0 && unit < GL_TEXTURE0 + TEXTURE_UNITS) tls->unit = unit - GL_TEXTURE0;
    send_glActiveTexture(unit);
}
void glBindTexture(GLenum target, GLuint texture) {
    if (tls && target == TEXTURE_EXTERNAL) tls->external[tls->unit] = texture;
    if (tls && target == GL_TEXTURE_2D) tls->flat[tls->unit] = texture;
    send_glBindTexture(target, texture);
}
void glDeleteTextures(GLsizei n, const GLuint *textures) {
    for (GLsizei i = 0; tls && i < n; ++i) {
        if (!textures[i]) continue;
        forget_sibling(tls, textures[i], 1);
        for (int unit = 0; unit < TEXTURE_UNITS; ++unit) {
            if (tls->external[unit] == textures[i]) tls->external[unit] = 0;
            if (tls->flat[unit] == textures[i]) tls->flat[unit] = 0;
        }
    }
    send_glDeleteTextures(n, textures);
}

// The rows of a buffer that only names its picture, or NULL for ordinary
// pixels. The caller frees them. A name nobody answers for is a clear image.
static unsigned char *shared_rows(struct context *c, const unsigned char *pixels, const AHardwareBuffer_Desc *d) {
    uint64_t magic;
    unsigned int name[6]; // token, slot, generation, width and height
    if (!ios_capable || d->format == IMAGE_565 || d->stride < 8) return NULL;
    memcpy(&magic, pixels, 8);
    memcpy(name, pixels + 8, sizeof(name));
    if (magic != AETHER_IOSURFACE_MAGIC || name[4] != d->width || name[5] != d->height) return NULL;
    size_t size = (size_t)d->width * d->height * 4;
    unsigned char *rows = calloc(1, size), *p = put(c, OP_READ_IOSURFACE, 20);
    unsigned int found = 0;
    if (!p) return rows;
    put32(put32(put32(put32(put32(p, name[0]), name[1]), (name[2] & 0xffff) | name[3] << 16), d->width), d->height);
    if (sync_begin(c)) {
        receive(&found, 4);
        if (found && rows && reply_left == size) receive(rows, size);
        sync_end();
    }
    if (!found && !lost) fprintf(stderr, "EGL: a shared picture was not found\n");
    return rows;
}
static void image_target_texture(GLenum target, void *handle) {
    struct context *c = active();
    if (!c) return;
    if (target != GL_TEXTURE_2D && target != TEXTURE_EXTERNAL) return set_error(c, GL_INVALID_ENUM);
    struct image *image = handle;
    if (!image) return set_error(c, GL_INVALID_VALUE);
    store_images(c); // the buffer may be one of them
    AHardwareBuffer_Desc d = {0};
    AHardwareBuffer_describe(image->buffer, &d);
    const unsigned char *pixels = NULL;
    if (AHardwareBuffer_lock(image->buffer, AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN, -1, NULL, (void **)&pixels) || !pixels)
        return set_error(c, GL_INVALID_OPERATION);
    size_t pixel = d.format == IMAGE_565 ? 2 : 4, row = d.width * pixel;
    unsigned char *shared = shared_rows(c, pixels, &d);
    if (shared) { pixels = shared; d.stride = d.width; }
    unsigned char *p = put(c, OP_IMAGE_TEXTURE, 16 + 4 + padded(row * d.height));
    if (p) {
        p = put32(put32(put32(put32(p, target), d.width), d.height), d.format == IMAGE_565 ? IMAGE_565 : IMAGE_RGBA);
        p = put32(p, row * d.height);
        for (uint32_t y = 0; y < d.height; ++y, p += row) {
            memcpy(p, pixels + (size_t)y * d.stride * pixel, row);
            // The fourth byte of an opaque buffer is not a value.
            for (uint32_t x = 0; d.format == AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM && x < d.width; ++x) p[x * 4 + 3] = 0xff;
        }
    }
    free(shared);
    AHardwareBuffer_unlock(image->buffer, NULL);
    GLuint texture = target == GL_TEXTURE_2D ? c->flat[c->unit] : 0;
    if (!p || !texture) return;
    forget_sibling(c, texture, 0);
    struct sibling *s = malloc(sizeof(*s));
    if (!s) return set_error(c, GL_OUT_OF_MEMORY);
    AHardwareBuffer_acquire(image->buffer);
    *s = (struct sibling){.next = c->siblings, .buffer = image->buffer, .texture = texture};
    c->siblings = s;
}
// Android buffers are textures here. Consumers fall back to one.
static void image_target_renderbuffer(GLenum target, void *handle) {
    (void)target; (void)handle;
    if (tls) set_error(tls, GL_INVALID_OPERATION);
}
void glTexImage3D(GLenum target, GLint level, GLint internal, GLsizei w, GLsizei h, GLsizei d, GLint border,
                  GLenum format, GLenum type, const void *data) {
    if (!tls) return;
    UPLOAD(OP_glTexImage3D, data, layout(&tls->unpack, 1, w, h, d, format, type).total,
           target, level, internal, w, h, d, border, format, type);
}
void glTexSubImage3D(GLenum target, GLint level, GLint x, GLint y, GLint z, GLsizei w, GLsizei h, GLsizei d,
                     GLenum format, GLenum type, const void *data) {
    if (!tls) return;
    UPLOAD(OP_glTexSubImage3D, data, layout(&tls->unpack, 1, w, h, d, format, type).total,
           target, level, x, y, z, w, h, d, format, type);
}
void glCompressedTexImage2D(GLenum target, GLint level, GLenum internal, GLsizei w, GLsizei h, GLint border,
                            GLsizei size, const void *data) {
    UPLOAD(OP_glCompressedTexImage2D, data, items(size), target, level, internal, w, h, border, size);
}
void glCompressedTexSubImage2D(GLenum target, GLint level, GLint x, GLint y, GLsizei w, GLsizei h, GLenum format,
                               GLsizei size, const void *data) {
    UPLOAD(OP_glCompressedTexSubImage2D, data, items(size), target, level, x, y, w, h, format, size);
}
void glCompressedTexImage3D(GLenum target, GLint level, GLenum internal, GLsizei w, GLsizei h, GLsizei d, GLint border,
                            GLsizei size, const void *data) {
    UPLOAD(OP_glCompressedTexImage3D, data, items(size), target, level, internal, w, h, d, border, size);
}
void glCompressedTexSubImage3D(GLenum target, GLint level, GLint x, GLint y, GLint z, GLsizei w, GLsizei h, GLsizei d,
                               GLenum format, GLsizei size, const void *data) {
    UPLOAD(OP_glCompressedTexSubImage3D, data, items(size), target, level, x, y, z, w, h, d, format, size);
}

void glReadPixels(GLint x, GLint y, GLsizei w, GLsizei h, GLenum format, GLenum type, void *data) {
    struct context *c = active();
    if (!c) return;
    struct layout l = layout(&c->pack, 0, w, h, 1, format, type);
    if (!c->pack_buffer && l.total > REPLY_LIMIT) return set_error(c, GL_OUT_OF_MEMORY);
    unsigned char *p = put(c, OP_glReadPixels, 36);
    if (!p) return;
    GLint args[] = {x, y, w, h, format, type, c->pack_buffer != 0};
    for (int i = 0; i < 7; ++i) p = put32(p, args[i]);
    put64(p, c->pack_buffer ? (uintptr_t)data : l.total);
    if (!sync_begin(c)) return;
    // Only the rows are written: padding and skipped pixels stay as they were.
    if (reply_left == l.total && l.total && data) {
        unsigned char *out = (unsigned char *)data + l.skip;
        receive(NULL, l.skip);
        for (GLsizei i = 0; i < h; ++i, out += l.stride) {
            receive(out, l.row);
            if (i + 1 < h) receive(NULL, l.stride - l.row);
        }
    }
    sync_end();
}

void glPixelStorei(GLenum name, GLint value) {
    struct context *c = active();
    if (!c) return;
    send_glPixelStorei(name, value);
    if (value < 0) return;
    int alignment = value == 1 || value == 2 || value == 4 || value == 8;
    switch (name) {
        case GL_UNPACK_ALIGNMENT: if (alignment) c->unpack.alignment = value; break;
        case GL_UNPACK_ROW_LENGTH: c->unpack.row = value; break;
        case GL_UNPACK_IMAGE_HEIGHT: c->unpack.image = value; break;
        case GL_UNPACK_SKIP_PIXELS: c->unpack.skip_pixels = value; break;
        case GL_UNPACK_SKIP_ROWS: c->unpack.skip_rows = value; break;
        case GL_UNPACK_SKIP_IMAGES: c->unpack.skip_images = value; break;
        case GL_PACK_ALIGNMENT: if (alignment) c->pack.alignment = value; break;
        case GL_PACK_ROW_LENGTH: c->pack.row = value; break;
        case GL_PACK_SKIP_PIXELS: c->pack.skip_pixels = value; break;
        case GL_PACK_SKIP_ROWS: c->pack.skip_rows = value; break;
    }
}

void glBindBuffer(GLenum target, GLuint buffer) {
    struct context *c = active();
    if (!c) return;
    send_glBindBuffer(target, buffer);
    switch (target) {
        case GL_ARRAY_BUFFER: c->array = buffer; break;
        case GL_ELEMENT_ARRAY_BUFFER: if (!c->vao) c->element = buffer; break;
        case GL_PIXEL_UNPACK_BUFFER: c->unpack_buffer = buffer; break;
        case GL_PIXEL_PACK_BUFFER: c->pack_buffer = buffer; break;
    }
}
void glDeleteBuffers(GLsizei n, const GLuint *buffers) {
    struct context *c = active();
    if (!c) return;
    send_glDeleteBuffers(n, buffers);
    for (GLsizei i = 0; i < n; ++i) {
        if (!buffers[i]) continue;
        if (c->array == buffers[i]) c->array = 0;
        if (!c->vao && c->element == buffers[i]) c->element = 0;
        if (c->unpack_buffer == buffers[i]) c->unpack_buffer = 0;
        if (c->pack_buffer == buffers[i]) c->pack_buffer = 0;
    }
}
void glBindVertexArray(GLuint array) {
    struct context *c = active();
    if (!c) return;
    send_glBindVertexArray(array);
    c->vao = array;
}
void glDeleteVertexArrays(GLsizei n, const GLuint *arrays) {
    struct context *c = active();
    if (!c) return;
    send_glDeleteVertexArrays(n, arrays);
    for (GLsizei i = 0; i < n; ++i) if (arrays[i] && c->vao == arrays[i]) c->vao = 0;
}

// Client arrays exist only in the default vertex array object.
static struct attribute *attribute(struct context *c, GLuint index) {
    return !c->vao && index < ATTRIBUTES ? &c->attributes[index] : NULL;
}
void glEnableVertexAttribArray(GLuint index) {
    struct context *c = active();
    if (!c) return;
    send_glEnableVertexAttribArray(index);
    struct attribute *a = attribute(c, index);
    if (a) a->enabled = 1;
}
void glDisableVertexAttribArray(GLuint index) {
    struct context *c = active();
    if (!c) return;
    send_glDisableVertexAttribArray(index);
    struct attribute *a = attribute(c, index);
    if (a) a->enabled = 0;
}
void glVertexAttribDivisor(GLuint index, GLuint divisor) {
    struct context *c = active();
    if (!c) return;
    send_glVertexAttribDivisor(index, divisor);
    struct attribute *a = attribute(c, index);
    if (a) a->divisor = divisor;
}
static void attribute_pointer(unsigned int op, GLuint index, GLint size, GLenum type, GLboolean normalized,
                              GLsizei stride, const void *pointer) {
    struct context *c = active();
    if (!c) return;
    struct attribute *a = attribute(c, index);
    if (a) a->client = !c->array && pointer;
    if (a && a->client) {
        // The provider sees it only with a draw, together with the vertices.
        if (size < 1 || size > 4 || stride < 0) return set_error(c, GL_INVALID_VALUE);
        a->pointer = pointer;
        a->size = size;
        a->type = type;
        a->stride = stride;
        a->normalized = normalized;
        a->integer = op == OP_glVertexAttribIPointer;
        return;
    }
    unsigned char *p = put(c, op, 28);
    if (!p) return;
    GLint args[] = {index, size, type, normalized, stride};
    for (int i = 0; i < 5; ++i) p = put32(p, args[i]);
    put64(p, (uintptr_t)pointer);
}
void glVertexAttribPointer(GLuint index, GLint size, GLenum type, GLboolean normalized, GLsizei stride,
                           const void *pointer) {
    attribute_pointer(OP_glVertexAttribPointer, index, size, type, normalized, stride, pointer);
}
void glVertexAttribIPointer(GLuint index, GLint size, GLenum type, GLsizei stride, const void *pointer) {
    attribute_pointer(OP_glVertexAttribIPointer, index, size, type, 0, stride, pointer);
}
static void ask_pointer(struct context *c, unsigned int op, GLuint index, GLenum name, void **out) {
    unsigned char *p = put(c, op, 8);
    if (!p) return;
    put32(put32(p, index), name);
    if (!sync_begin(c)) return;
    if (reply_left == 8) receive(out, 8);
    sync_end();
}
void glGetVertexAttribPointerv(GLuint index, GLenum name, void **out) {
    struct context *c = active();
    if (!c) return;
    struct attribute *a = attribute(c, index);
    if (a && a->client && name == GL_VERTEX_ATTRIB_ARRAY_POINTER) { *out = (void *)a->pointer; return; }
    ask_pointer(c, OP_glGetVertexAttribPointerv, index, name, out);
}

// OpenGL ES 1.1 arrays, in the slots of wire.h.
static int array_slot(struct context *c, GLenum array) {
    switch (array) {
        case 0x8074: case 0x808E: return ARRAY_VERTEX;
        case 0x8075: case 0x808F: return ARRAY_NORMAL;
        case 0x8076: case 0x8090: return ARRAY_COLOR;
        case 0x8078: case 0x8092: return ARRAY_TEXTURE + c->client_texture;
        case 0x8B9C: case 0x898C: return ARRAY_POINT_SIZE;
        default: return -1;
    }
}
static void client_state(GLenum array, int enabled) {
    struct context *c = active();
    if (!c) return;
    if (enabled) send_glEnableClientState(array);
    else send_glDisableClientState(array);
    int slot = array_slot(c, array);
    if (slot >= 0) c->attributes[slot].enabled = enabled;
}
void glEnableClientState(GLenum array) { client_state(array, 1); }
void glDisableClientState(GLenum array) { client_state(array, 0); }
void glClientActiveTexture(GLenum texture) {
    struct context *c = active();
    if (!c) return;
    // More units than the ones offered would share an array.
    if (texture < GL_TEXTURE0 || texture >= GL_TEXTURE0 + ARRAY_UNITS) return set_error(c, GL_INVALID_ENUM);
    send_glClientActiveTexture(texture);
    c->client_texture = texture - GL_TEXTURE0;
}
void glVertexPointer(GLint size, GLenum type, GLsizei stride, const void *pointer) {
    attribute_pointer(OP_ARRAY_POINTER, ARRAY_VERTEX, size, type, 0, stride, pointer);
}
void glNormalPointer(GLenum type, GLsizei stride, const void *pointer) {
    attribute_pointer(OP_ARRAY_POINTER, ARRAY_NORMAL, 3, type, 0, stride, pointer);
}
void glColorPointer(GLint size, GLenum type, GLsizei stride, const void *pointer) {
    attribute_pointer(OP_ARRAY_POINTER, ARRAY_COLOR, size, type, 0, stride, pointer);
}
void glTexCoordPointer(GLint size, GLenum type, GLsizei stride, const void *pointer) {
    if (tls) attribute_pointer(OP_ARRAY_POINTER, ARRAY_TEXTURE + tls->client_texture, size, type, 0, stride, pointer);
}
void glPointSizePointerOES(GLenum type, GLsizei stride, const void *pointer) {
    attribute_pointer(OP_ARRAY_POINTER, ARRAY_POINT_SIZE, 1, type, 0, stride, pointer);
}
void glGetPointerv(GLenum name, void **out) {
    struct context *c = active();
    if (!c) return;
    int slot = array_slot(c, name);
    if (slot >= 0 && c->attributes[slot].client) { *out = (void *)c->attributes[slot].pointer; return; }
    ask_pointer(c, OP_glGetPointerv, 0, name, out);
}

static size_t type_size(GLenum type) {
    switch (type) {
        case GL_BYTE: case GL_UNSIGNED_BYTE: return 1;
        case GL_SHORT: case GL_UNSIGNED_SHORT: case GL_HALF_FLOAT: case 0x8D61: return 2;
        case GL_INT: case GL_UNSIGNED_INT: case GL_FLOAT: case GL_FIXED: return 4;
        default: return 0;
    }
}
static size_t element_size(const struct attribute *a) {
    return a->type == GL_INT_2_10_10_10_REV || a->type == GL_UNSIGNED_INT_2_10_10_10_REV ? 4 : a->size * type_size(a->type);
}

static void draw(int elements, GLenum mode, GLint first, GLsizei n, GLenum type, const void *indices, GLsizei instances) {
    struct context *c = active();
    if (!c) return;
    int client = 0, inline_indices = elements && !c->vao && !c->element;
    for (int i = 0; !c->vao && i < ATTRIBUTES; ++i) client += c->attributes[i].enabled && c->attributes[i].client;
    if (!client && !inline_indices) {
        unsigned char *p = put(c, elements ? OP_glDrawElementsInstanced : OP_glDrawArraysInstanced, elements ? 24 : 16);
        if (!p) return;
        p = put32(put32(p, mode), elements ? (GLint)n : first);
        if (elements) p = put64(put32(p, type), (uintptr_t)indices);
        else p = put32(p, n);
        put32(p, instances);
        return;
    }
    if (n < 0 || first < 0) return set_error(c, GL_INVALID_VALUE);
    if (n == 0 || instances == 0) return;
    size_t index = type_size(type), vertices = (size_t)first + n;
    if (elements) {
        if (type != GL_UNSIGNED_BYTE && type != GL_UNSIGNED_SHORT && type != GL_UNSIGNED_INT)
            return set_error(c, GL_INVALID_ENUM);
        if (!inline_indices || !indices) {
            // The vertex range is only known to the provider.
            fputs("GLES: client vertices with an index buffer are not supported\n", stderr);
            return set_error(c, GL_INVALID_OPERATION);
        }
        vertices = 0;
        for (GLsizei i = 0; i < n; ++i) {
            size_t v = index == 1 ? ((const GLubyte *)indices)[i]
                : index == 2 ? ((const GLushort *)indices)[i] : ((const GLuint *)indices)[i];
            if (v == (index == 4 ? 0xffffffffu : (1u << 8 * index) - 1)) continue; // may be a primitive restart
            if (v + 1 > vertices) vertices = v + 1;
        }
    }
    size_t sizes[ATTRIBUTES] = {0}, total = 32 + (elements ? padded(index * n) : 0);
    for (int i = 0; i < ATTRIBUTES; ++i) {
        const struct attribute *a = &c->attributes[i];
        if (!a->enabled || !a->client) continue;
        size_t bytes = element_size(a), used = a->divisor ? (instances + a->divisor - 1) / a->divisor : vertices;
        if (!bytes) return set_error(c, GL_INVALID_ENUM);
        sizes[i] = used ? (used - 1) * (a->stride ? (size_t)a->stride : bytes) + bytes : 0;
        total += 24 + padded(sizes[i]);
    }
    unsigned char *p = put(c, OP_DRAW_CLIENT, total);
    if (!p) return;
    GLint args[] = {elements, mode, first, n, type, instances};
    for (int i = 0; i < 6; ++i) p = put32(p, args[i]);
    p = put_field(p, indices, elements ? index * n : 0);
    p = put32(p, client);
    for (int i = 0; i < ATTRIBUTES; ++i) {
        const struct attribute *a = &c->attributes[i];
        if (!a->enabled || !a->client) continue;
        GLint values[] = {i, a->size, a->type, a->normalized | a->integer << 1, a->stride};
        for (int j = 0; j < 5; ++j) p = put32(p, values[j]);
        p = put_field(p, a->pointer, sizes[i]);
    }
}
// An instance count of 1 is the plain draw.
void glDrawArrays(GLenum mode, GLint first, GLsizei n) { draw(0, mode, first, n, 0, NULL, 1); }
void glDrawArraysInstanced(GLenum mode, GLint first, GLsizei n, GLsizei instances) {
    draw(0, mode, first, n, 0, NULL, instances);
}
void glDrawElements(GLenum mode, GLsizei n, GLenum type, const void *indices) { draw(1, mode, 0, n, type, indices, 1); }
void glDrawRangeElements(GLenum mode, GLuint start, GLuint end, GLsizei n, GLenum type, const void *indices) {
    if (tls && end < start) return set_error(tls, GL_INVALID_VALUE);
    draw(1, mode, 0, n, type, indices, 1);
}
void glDrawElementsInstanced(GLenum mode, GLsizei n, GLenum type, const void *indices, GLsizei instances) {
    draw(1, mode, 0, n, type, indices, instances);
}

static struct mapping *mapping(struct context *c, GLenum target) {
    for (int i = 0; i < MAPPINGS; ++i) if (c->mappings[i].bytes && c->mappings[i].target == target) return &c->mappings[i];
    return NULL;
}
void *glMapBufferRange(GLenum target, GLintptr offset, GLsizeiptr length, GLbitfield access) {
    struct context *c = active();
    if (!c) return NULL;
    struct mapping *slot = NULL;
    for (int i = 0; i < MAPPINGS && !slot; ++i) if (!c->mappings[i].bytes) slot = &c->mappings[i];
    if (mapping(c, target) || !(access & (GL_MAP_READ_BIT | GL_MAP_WRITE_BIT)) || length == 0) {
        set_error(c, GL_INVALID_OPERATION);
        return NULL;
    }
    if (offset < 0 || length < 0) { set_error(c, GL_INVALID_VALUE); return NULL; }
    unsigned char *bytes = slot && length <= REPLY_LIMIT ? calloc(1, length) : NULL;
    if (!bytes) { set_error(c, GL_OUT_OF_MEMORY); return NULL; }
    // The provider also validates the range, so it is asked even when the
    // previous content is not needed.
    int fetch = !(access & (GL_MAP_INVALIDATE_RANGE_BIT | GL_MAP_INVALIDATE_BUFFER_BIT));
    unsigned char *p = put(c, OP_READ_BUFFER, 24);
    unsigned int ok = 0;
    if (p) {
        put32(put64(put64(put32(p, target), offset), length), fetch);
        if (sync_begin(c)) {
            receive(&ok, 4);
            if (ok && fetch) receive(bytes, length);
            sync_end();
        }
    }
    if (!ok) { free(bytes); return NULL; }
    *slot = (struct mapping){target, offset, length, access, bytes};
    return bytes;
}
static void write_mapping(struct context *c, const struct mapping *m, GLintptr offset, GLsizeiptr length) {
    (void)c;
    glBufferSubData(m->target, m->offset + offset, length, m->bytes + offset);
}
void glFlushMappedBufferRange(GLenum target, GLintptr offset, GLsizeiptr length) {
    struct context *c = active();
    if (!c) return;
    struct mapping *m = mapping(c, target);
    if (!m || !(m->access & GL_MAP_FLUSH_EXPLICIT_BIT)) return set_error(c, GL_INVALID_OPERATION);
    if (offset < 0 || length < 0 || offset > m->length || length > m->length - offset)
        return set_error(c, GL_INVALID_VALUE);
    write_mapping(c, m, offset, length);
}
GLboolean glUnmapBuffer(GLenum target) {
    struct context *c = active();
    if (!c) return GL_FALSE;
    struct mapping *m = mapping(c, target);
    if (!m) { set_error(c, GL_INVALID_OPERATION); return GL_FALSE; }
    if (m->access & GL_MAP_WRITE_BIT && !(m->access & GL_MAP_FLUSH_EXPLICIT_BIT)) write_mapping(c, m, 0, m->length);
    free(m->bytes);
    m->bytes = NULL;
    return GL_TRUE;
}
void glGetBufferPointerv(GLenum target, GLenum name, void **out) {
    struct context *c = active();
    if (!c) return;
    if (name != GL_BUFFER_MAP_POINTER) return set_error(c, GL_INVALID_ENUM);
    struct mapping *m = mapping(c, target);
    *out = m ? m->bytes : NULL;
}

// Synchronous calls with only scalars. The reply is one word.
static unsigned int ask(unsigned int op, const unsigned int *args, int n) {
    struct context *c = active();
    unsigned int result = 0;
    unsigned char *p = c ? put(c, op, 4 * n) : NULL;
    if (!p) return 0;
    for (int i = 0; i < n; ++i) p = put32(p, args[i]);
    if (!sync_begin(c)) return 0;
    receive(&result, 4);
    sync_end();
    return result;
}
GLenum glGetError(void) {
    struct context *c = active();
    if (!c) return GL_NO_ERROR;
    GLenum value = c->error;
    c->error = GL_NO_ERROR;
    if (value) return value;
    if (lost) {
        // Reported once, so a loop that drains errors ends.
        value = c->lost_reported ? GL_NO_ERROR : CONTEXT_LOST;
        c->lost_reported = 1;
        return value;
    }
    return ask(OP_glGetError, NULL, 0);
}
GLenum glCheckFramebufferStatus(GLenum target) { return ask(OP_glCheckFramebufferStatus, &target, 1); }
void glFlush(void) {
    struct context *c = active();
    if (c) store_images(c);
    if (c && put(c, OP_glFlush, 0)) flush(c);
}
void glFinish(void) {
    if (tls) store_images(tls);
    ask(OP_glFinish, NULL, 0);
}

GLsync glFenceSync(GLenum condition, GLbitfield flags) {
    if (tls) store_images(tls);
    return (GLsync)(uintptr_t)ask(OP_glFenceSync, (unsigned int[]){condition, flags}, 2);
}
GLboolean glIsSync(GLsync sync) { return ask(OP_glIsSync, (unsigned int[]){(uintptr_t)sync}, 1); }
void glDeleteSync(GLsync sync) {
    unsigned char *p = tls && sync ? put(tls, OP_glDeleteSync, 4) : NULL;
    if (p) put32(p, (uintptr_t)sync);
}
void glWaitSync(GLsync sync, GLbitfield flags, GLuint64 timeout) {
    unsigned char *p = tls ? put(tls, OP_glWaitSync, 16) : NULL;
    if (p) put64(put32(put32(p, (uintptr_t)sync), flags), timeout);
}
GLenum glClientWaitSync(GLsync sync, GLbitfield flags, GLuint64 timeout) {
    // The provider serves every context: each wait there is short.
    const GLuint64 slice = 2000000;
    for (;;) {
        unsigned int step = timeout < slice ? timeout : slice;
        GLenum result = ask(OP_glClientWaitSync, (unsigned int[]){(uintptr_t)sync, flags, step}, 3);
        if (!result) return GL_WAIT_FAILED;
        if (result != GL_TIMEOUT_EXPIRED || timeout <= slice) return result;
        if (timeout != GL_TIMEOUT_IGNORED) timeout -= step;
    }
}
void glGetSynciv(GLsync sync, GLenum name, GLsizei size, GLsizei *length, GLint *values) {
    if (!tls) return;
    if (size < 0) return set_error(tls, GL_INVALID_VALUE);
    unsigned int value = ask(OP_glGetSynciv, (unsigned int[]){(uintptr_t)sync, name}, 2);
    if (length) *length = value && size ? 1 : 0;
    if (value && size) *values = value;
}

// No binary format is offered, so no guest blob reaches the shader cache.
void glGetProgramBinary(GLuint program, GLsizei size, GLsizei *length, GLenum *format, void *binary) {
    (void)program; (void)size; (void)format; (void)binary;
    if (length) *length = 0;
    if (tls) set_error(tls, GL_INVALID_OPERATION);
}
void glProgramBinary(GLuint program, GLenum format, const void *binary, GLsizei length) {
    (void)program; (void)format; (void)binary; (void)length;
    if (tls) set_error(tls, GL_INVALID_ENUM);
}
void glShaderBinary(GLsizei n, const GLuint *shaders, GLenum format, const void *binary, GLsizei length) {
    (void)n; (void)shaders; (void)format; (void)binary; (void)length;
    if (tls) set_error(tls, GL_INVALID_ENUM);
}

void glGetIntegerv(GLenum name, GLint *out) {
    if (!tls) return;
    switch (name) {
        case GL_NUM_EXTENSIONS: *out = tls->extension_count; return;
        case TEXTURE_BINDING_EXTERNAL: *out = tls->external[tls->unit]; return;
        case PROGRAM_BINARY_FORMATS: case SHADER_BINARY_FORMATS: *out = 0; return;
        case 0x87FF: case 0x8DF8: return; // the empty format lists
        default: send_glGetIntegerv(name, out);
    }
}
void glGetFixedv(GLenum name, GLfixed *out) {
    struct context *c = active();
    unsigned char *p = c ? put(c, OP_glGetFloatv, 4) : NULL;
    if (!p) return;
    put32(p, name);
    if (!sync_begin(c)) return;
    float found[VALUES_LIMIT / 4];
    size_t count = take_values(found) / 4;
    sync_end();
    for (size_t i = 0; i < count; ++i) {
        // 16.16, held at the ends of the range.
        double fixed = (double)found[i] * 65536;
        out[i] = fixed > 2147483647.0 ? 2147483647 : fixed < -2147483648.0 ? -2147483647 - 1 : (GLfixed)fixed;
    }
}
const GLubyte *glGetString(GLenum name) {
    if (!tls) return NULL;
    switch (name) {
        case GL_VENDOR: return (GLubyte *)tls->strings[0];
        case GL_RENDERER: return (GLubyte *)tls->strings[1];
        case GL_VERSION: return (GLubyte *)tls->strings[2];
        case GL_SHADING_LANGUAGE_VERSION: return (GLubyte *)tls->strings[3];
        case GL_EXTENSIONS: return (GLubyte *)tls->strings[4];
        default: set_error(tls, GL_INVALID_ENUM); return NULL;
    }
}
const GLubyte *glGetStringi(GLenum name, GLuint index) {
    if (!tls) return NULL;
    if (name != GL_EXTENSIONS) set_error(tls, GL_INVALID_ENUM);
    else if (index >= (GLuint)tls->extension_count) set_error(tls, GL_INVALID_VALUE);
    else return (GLubyte *)tls->extensions[index];
    return NULL;
}

// Extensions that add no entry point, or whose entry points are listed below.
static const char *const offered[] = {
    "GL_EXT_blend_minmax", "GL_EXT_color_buffer_float", "GL_EXT_color_buffer_half_float",
    "GL_EXT_discard_framebuffer", "GL_EXT_float_blend", "GL_EXT_frag_depth", "GL_EXT_read_format_bgra", "GL_EXT_sRGB",
    "GL_EXT_shader_texture_lod", "GL_EXT_texture_filter_anisotropic", "GL_EXT_texture_format_BGRA8888",
    "GL_EXT_texture_norm16", "GL_EXT_texture_rg", "GL_KHR_texture_compression_astc_ldr",
    "GL_OES_EGL_image", "GL_OES_compressed_ETC1_RGB8_texture", "GL_OES_depth24", "GL_OES_depth_texture", "GL_OES_element_index_uint",
    "GL_OES_fbo_render_mipmap", "GL_OES_packed_depth_stencil", "GL_OES_rgb8_rgba8", "GL_OES_standard_derivatives",
    "GL_OES_surfaceless_context", "GL_OES_texture_float", "GL_OES_texture_float_linear", "GL_OES_texture_half_float",
    "GL_OES_texture_half_float_linear", "GL_OES_texture_npot", "GL_OES_vertex_array_object"};

// Provided here and in the provider, not by ANGLE. ES 3 shaders have their own name.
static const char *const added[] = {"GL_OES_EGL_image_external", "GL_OES_EGL_image_external_essl3"};

static void keep_offered(struct context *c) {
    char *save = NULL, *copy = c->strings[4];
    if (!copy) return;
    size_t length = strlen(copy) + strlen(added[0]) + strlen(added[1]) + 2;
    char *out = c->strings[4] = calloc(1, length + 1);
    c->extensions = calloc(sizeof(offered) / sizeof(offered[0]) + 2, sizeof(char *));
    if (!out) { c->strings[4] = copy; *copy = 0; return; }
    if (!c->extensions) { free(copy); return; }
    for (char *name = strtok_r(copy, " ", &save); name; name = strtok_r(NULL, " ", &save)) {
        for (size_t i = 0; i < sizeof(offered) / sizeof(offered[0]); ++i) {
            if (strcmp(name, offered[i])) continue;
            strlcat(out, name, length + 1);
            strlcat(out, " ", length + 1);
            c->extensions[c->extension_count++] = (char *)offered[i];
        }
    }
    for (int i = 0; i < c->version - 1; ++i) {
        strlcat(out, added[i], length + 1);
        strlcat(out, " ", length + 1);
        c->extensions[c->extension_count++] = (char *)added[i];
    }
    free(copy);
}

static void discard_framebuffer(GLenum target, GLsizei n, const GLenum *attachments) {
    glInvalidateFramebuffer(target, n, attachments);
}

// EGL. Requests outside a context use a private batch.
static unsigned char *request(struct context *r, unsigned int op, size_t size) {
    *r = (struct context){.bytes = malloc(size + 64), .used = sizeof(struct batch), .capacity = size + 64};
    unsigned char *p = r->bytes ? put(r, op, size) : NULL;
    if (!p) {
        free(r->bytes);
        r->bytes = NULL;
    }
    return p;
}
// Returns the first word of the reply with the lock held, or fails.
static int submit(struct context *r, unsigned int *word) {
    int ok = sync_begin(r);
    free(r->bytes);
    if (!ok) { error = EGL_CONTEXT_LOST; return 0; }
    *word = 0;
    receive(word, 4);
    return 1;
}
static int valid(EGLDisplay display) {
    if (display != (EGLDisplay)&display_token) error = EGL_BAD_DISPLAY;
    else if (!config_count) error = EGL_NOT_INITIALIZED;
    else return 1;
    return 0;
}
static int config_index(EGLConfig config) {
    uintptr_t index = (uintptr_t)config;
    if (index >= 1 && index <= (uintptr_t)config_count) return (int)index - 1;
    error = EGL_BAD_CONFIG;
    return -1;
}
static EGLConfig config_handle(int index) { return (EGLConfig)(uintptr_t)(index + 1); }

EGLDisplay eglGetDisplay(EGLNativeDisplayType native) {
    if (native != EGL_DEFAULT_DISPLAY) return EGL_NO_DISPLAY;
    pthread_mutex_lock(&lock);
    if (channel < 0 && !lost) {
        struct sockaddr_un address = {.sun_family = AF_UNIX, .sun_path = "/dev/socket/aether_egl"};
        channel = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        if (channel < 0 || connect(channel, (struct sockaddr *)&address,
                offsetof(struct sockaddr_un, sun_path) + sizeof("/dev/socket/aether_egl"))) lose();
        else {
            // The supervisor starts the provider on this byte.
            struct { struct batch batch; unsigned int op, size, revision; } hello =
                {{12, 0, 0, 0}, OP_HELLO, 4, WIRE_REVISION};
            unsigned int reply[2] = {0};
            if (!send_all("D", 1) || !send_all(&hello, sizeof(hello)) || !receive_all(reply, 8) ||
                reply[0] != 4 || reply[1] != WIRE_REVISION) lose();
            else {
                struct { struct batch batch; unsigned int op, size; } caps_req =
                    {{8, 0, 0, 0}, OP_CAPABILITIES, 0};
                unsigned int caps_rep[2] = {0};
                if (send_all(&caps_req, sizeof(caps_req)) && receive_all(caps_rep, 8) && caps_rep[0] == 4)
                    ios_capable = (caps_rep[1] & CAP_IOSURFACE) != 0;
                else lose();
            }
        }
    }
    int ready = channel >= 0;
    pthread_mutex_unlock(&lock);
    return ready ? (EGLDisplay)&display_token : EGL_NO_DISPLAY;
}

// ANGLE on Metal draws only in RGBA 8888. Android devices also have the two
// formats without alpha, and GLSurfaceView accepts no other by default. They
// are drawn in the same way, and the frame reaches the window without alpha.
enum { FORMATS = 3 };
static void describe_config(int *config, const int *source, int index, int format) {
    static const struct { int red, green, blue, alpha, visual; } formats[FORMATS] = {
        {8, 8, 8, 8, 1}, {8, 8, 8, 0, 2}, {5, 6, 5, 0, 4}}; // HAL_PIXEL_FORMAT
    int red = formats[format].red, green = formats[format].green, blue = formats[format].blue, alpha = formats[format].alpha;
    for (int j = 0; j < CONFIG_FIELDS; ++j) {
        int value = source[j];
        switch (config_fields[j]) {
            case EGL_RED_SIZE: value = red; break;
            case EGL_GREEN_SIZE: value = green; break;
            case EGL_BLUE_SIZE: value = blue; break;
            case EGL_ALPHA_SIZE: value = alpha; break;
            case EGL_BUFFER_SIZE: value = red + green + blue + alpha; break;
            case EGL_NATIVE_VISUAL_ID: value = formats[format].visual; break;
            case EGL_CONFIG_ID: value = index + 1; break;
        }
        config[j] = value;
    }
}
static int provider_config(int config) { return config < 0 ? config : config % provider_configs; }

EGLBoolean eglInitialize(EGLDisplay display, EGLint *major, EGLint *minor) {
    if (display != (EGLDisplay)&display_token) { error = EGL_BAD_DISPLAY; return EGL_FALSE; }
    if (!config_count) {
        struct context r;
        unsigned int n;
        request(&r, OP_CONFIGS, 0);
        if (!submit(&r, &n)) { error = EGL_NOT_INITIALIZED; return EGL_FALSE; }
        if (n && n <= CONFIG_LIMIT / FORMATS) {
            receive(configs, n * sizeof(configs[0]));
            for (unsigned int i = n * FORMATS; i--;) describe_config(configs[i], configs[i % n], i, i / n);
            provider_configs = n;
            config_count = n * FORMATS;
        }
        sync_end();
        if (!config_count) { error = EGL_NOT_INITIALIZED; return EGL_FALSE; }
    }
    if (major) *major = 1;
    if (minor) *minor = 4;
    return EGL_TRUE;
}

const char *eglQueryString(EGLDisplay display, EGLint name) {
    if (display != (EGLDisplay)&display_token) { error = EGL_BAD_DISPLAY; return NULL; }
    switch (name) {
        case EGL_VENDOR: return "Aether ANGLE adapter";
        case EGL_VERSION: return "1.4 Aether";
        case EGL_CLIENT_APIS: return "OpenGL_ES";
        case EGL_EXTENSIONS: return "EGL_KHR_create_context EGL_KHR_surfaceless_context EGL_KHR_no_config_context "
                                    "EGL_KHR_image_base EGL_ANDROID_image_native_buffer "
                                    "EGL_KHR_fence_sync EGL_KHR_wait_sync ";
        default: error = EGL_BAD_PARAMETER; return NULL;
    }
}

EGLBoolean eglGetConfigs(EGLDisplay display, EGLConfig *out, EGLint capacity, EGLint *n) {
    if (!valid(display)) return EGL_FALSE;
    if (!n) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    *n = out && capacity < config_count ? (EGLint)items(capacity) : config_count;
    for (int i = 0; out && i < *n; ++i) out[i] = config_handle(i);
    return EGL_TRUE;
}

static int config_value(int config, EGLint name, EGLint *out) {
    for (int i = 0; i < CONFIG_FIELDS; ++i) {
        if (config_fields[i] == name) { *out = configs[config][i]; return 1; }
    }
    error = EGL_BAD_ATTRIBUTE;
    return 0;
}

// EGL 1.4, table 3.4: how eglChooseConfig compares each attribute, and with
// what when the app does not name it.
enum rule { AT_LEAST, EXACT, MASK, IGNORED };
static const struct criterion { EGLint name, standard; enum rule rule; } criteria[] = {
    {EGL_BUFFER_SIZE, 0, AT_LEAST}, {EGL_RED_SIZE, 0, AT_LEAST}, {EGL_GREEN_SIZE, 0, AT_LEAST},
    {EGL_BLUE_SIZE, 0, AT_LEAST}, {EGL_ALPHA_SIZE, 0, AT_LEAST}, {EGL_DEPTH_SIZE, 0, AT_LEAST},
    {EGL_STENCIL_SIZE, 0, AT_LEAST}, {EGL_SAMPLES, 0, AT_LEAST}, {EGL_SAMPLE_BUFFERS, 0, AT_LEAST},
    {EGL_LUMINANCE_SIZE, 0, AT_LEAST}, {EGL_ALPHA_MASK_SIZE, 0, AT_LEAST},
    {EGL_CONFIG_CAVEAT, EGL_DONT_CARE, EXACT}, {EGL_LEVEL, 0, EXACT}, {EGL_NATIVE_RENDERABLE, EGL_DONT_CARE, EXACT},
    {EGL_NATIVE_VISUAL_TYPE, EGL_DONT_CARE, EXACT}, {EGL_TRANSPARENT_TYPE, EGL_NONE, EXACT},
    {EGL_BIND_TO_TEXTURE_RGB, EGL_DONT_CARE, EXACT}, {EGL_BIND_TO_TEXTURE_RGBA, EGL_DONT_CARE, EXACT},
    {EGL_MIN_SWAP_INTERVAL, EGL_DONT_CARE, EXACT}, {EGL_MAX_SWAP_INTERVAL, EGL_DONT_CARE, EXACT},
    {EGL_COLOR_BUFFER_TYPE, EGL_RGB_BUFFER, EXACT}, {0x3142 /* RECORDABLE_ANDROID */, EGL_DONT_CARE, EXACT},
    {0x3339 /* COLOR_COMPONENT_TYPE_EXT */, 0x333A, EXACT},
    {EGL_SURFACE_TYPE, EGL_WINDOW_BIT, MASK}, {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES_BIT, MASK}, {EGL_CONFORMANT, 0, MASK},
    {EGL_CONFIG_ID, EGL_DONT_CARE, EXACT}, {EGL_NATIVE_VISUAL_ID, 0, IGNORED}, {EGL_MAX_PBUFFER_WIDTH, 0, IGNORED},
    {EGL_MAX_PBUFFER_HEIGHT, 0, IGNORED}, {EGL_MAX_PBUFFER_PIXELS, 0, IGNORED}, {EGL_TRANSPARENT_RED_VALUE, 0, IGNORED},
    {EGL_TRANSPARENT_GREEN_VALUE, 0, IGNORED}, {EGL_TRANSPARENT_BLUE_VALUE, 0, IGNORED}};
enum { CRITERIA = sizeof(criteria) / sizeof(criteria[0]) };

static EGLint value_of(int config, EGLint name) {
    EGLint value = 0;
    for (int i = 0; i < CONFIG_FIELDS; ++i) if (config_fields[i] == name) value = configs[config][i];
    return value;
}
static EGLint wanted(const EGLint *values, EGLint name) {
    for (int i = 0; i < CRITERIA; ++i) if (criteria[i].name == name) return values[i];
    return 0;
}
static int matches(int config, const EGLint *values) {
    EGLint id = wanted(values, EGL_CONFIG_ID);
    if (id != EGL_DONT_CARE) return value_of(config, EGL_CONFIG_ID) == id; // the others are ignored
    for (int i = 0; i < CRITERIA; ++i) {
        EGLint has = value_of(config, criteria[i].name), asked = values[i];
        if (asked == EGL_DONT_CARE || criteria[i].rule == IGNORED) continue;
        if (criteria[i].rule == AT_LEAST ? has < asked : criteria[i].rule == MASK ? (has & asked) != asked : has != asked)
            return 0;
    }
    return 1;
}
// Section 3.4.1.2: more bits of the colors asked for, then less of the rest.
static int before(int a, int b, const EGLint *values) {
    static const EGLint colors[] = {EGL_RED_SIZE, EGL_GREEN_SIZE, EGL_BLUE_SIZE, EGL_ALPHA_SIZE};
    static const EGLint smaller[] = {EGL_BUFFER_SIZE, EGL_SAMPLE_BUFFERS, EGL_SAMPLES, EGL_DEPTH_SIZE, EGL_STENCIL_SIZE,
        EGL_ALPHA_MASK_SIZE, EGL_NATIVE_VISUAL_TYPE, EGL_CONFIG_ID};
    // EGL_NONE, EGL_SLOW_CONFIG and EGL_NON_CONFORMANT_CONFIG are in this order.
    EGLint caveat = value_of(a, EGL_CONFIG_CAVEAT) - value_of(b, EGL_CONFIG_CAVEAT), bits = 0;
    if (caveat) return caveat < 0;
    for (int i = 0; i < 4; ++i) {
        EGLint asked = wanted(values, colors[i]);
        if (asked && asked != EGL_DONT_CARE) bits += value_of(a, colors[i]) - value_of(b, colors[i]);
    }
    if (bits) return bits > 0;
    for (size_t i = 0; i < sizeof(smaller) / sizeof(smaller[0]); ++i) {
        EGLint difference = value_of(a, smaller[i]) - value_of(b, smaller[i]);
        if (difference) return difference < 0;
    }
    return 0;
}

EGLBoolean eglChooseConfig(EGLDisplay display, const EGLint *attributes, EGLConfig *out, EGLint capacity, EGLint *n) {
    if (!valid(display)) return EGL_FALSE;
    if (!n) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    EGLint values[CRITERIA];
    for (int i = 0; i < CRITERIA; ++i) values[i] = criteria[i].standard;
    for (const EGLint *a = attributes; a && *a != EGL_NONE; a += 2) {
        int i = 0;
        while (i < CRITERIA && criteria[i].name != a[0]) ++i;
        if (i == CRITERIA) { error = EGL_BAD_ATTRIBUTE; return EGL_FALSE; }
        values[i] = a[1];
    }
    int found[CONFIG_LIMIT], count = 0;
    for (int config = 0; config < config_count; ++config) {
        if (!matches(config, values)) continue;
        int at = count++;
        for (; at && before(config, found[at - 1], values); --at) found[at] = found[at - 1];
        found[at] = config;
    }
    if (out && count > (int)items(capacity)) count = items(capacity);
    for (int i = 0; out && i < count; ++i) out[i] = config_handle(found[i]);
    *n = count;
    return EGL_TRUE;
}

EGLBoolean eglGetConfigAttrib(EGLDisplay display, EGLConfig config, EGLint name, EGLint *out) {
    if (!valid(display)) return EGL_FALSE;
    int index = config_index(config);
    if (index < 0) return EGL_FALSE;
    if (!out) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    return config_value(index, name, out);
}

EGLContext eglCreateContext(EGLDisplay display, EGLConfig config, EGLContext share, const EGLint *attributes) {
    if (!valid(display)) return EGL_NO_CONTEXT;
    int index = config ? config_index(config) : -1, version = 1;
    if (config && index < 0) return EGL_NO_CONTEXT;
    for (const EGLint *a = attributes; a && *a != EGL_NONE; a += 2) {
        if (a[0] == EGL_CONTEXT_CLIENT_VERSION) version = a[1];
        else if ((a[0] == 0x30FB /* minor version */ || a[0] == 0x30FC /* flags */) && a[1] == 0) continue;
        else { error = a[0] == 0x30FB ? EGL_BAD_MATCH : EGL_BAD_ATTRIBUTE; return EGL_NO_CONTEXT; }
    }
    if (version < 1 || version > 3) { error = EGL_BAD_CONFIG; return EGL_NO_CONTEXT; }
    struct context *c = calloc(1, sizeof(*c)), r;
    unsigned char *bytes = malloc(BATCH_START), *p = request(&r, OP_CREATE_CONTEXT, 12);
    if (!c || !bytes || !p) { free(c); free(bytes); free(r.bytes); error = EGL_BAD_ALLOC; return EGL_NO_CONTEXT; }
    put32(put32(put32(p, provider_config(index)), share ? ((struct context *)share)->id : 0), version);
    unsigned int status = EGL_CONTEXT_LOST, id = 0;
    if (submit(&r, &status)) {
        receive(&id, 4);
        sync_end();
    }
    if (status != EGL_SUCCESS || !id) { free(c); free(bytes); error = status; return EGL_NO_CONTEXT; }
    c->id = id;
    c->config = index;
    c->version = version;
    c->bytes = bytes;
    c->used = sizeof(struct batch);
    c->capacity = BATCH_START;
    c->unpack.alignment = c->pack.alignment = 4;
    return c;
}

static struct surface *create_surface(int config, int width, int height, ANativeWindow *window) {
    struct surface *s = calloc(1, sizeof(*s));
    struct context r;
    unsigned char *p = request(&r, OP_CREATE_SURFACE, 12);
    if (!s || !p) { free(s); free(r.bytes); error = EGL_BAD_ALLOC; return NULL; }
    put32(put32(put32(p, provider_config(config)), width), height);
    unsigned int status = EGL_CONTEXT_LOST, id = 0;
    if (submit(&r, &status)) {
        receive(&id, 4);
        sync_end();
    }
    if (status != EGL_SUCCESS || !id) { free(s); error = status; return NULL; }
    *s = (struct surface){.id = id, .width = width, .height = height, .config = config, .window = window};
    return s;
}

EGLSurface eglCreatePbufferSurface(EGLDisplay display, EGLConfig config, const EGLint *attributes) {
    if (!valid(display)) return EGL_NO_SURFACE;
    int index = config_index(config), width = 0, height = 0;
    if (index < 0) return EGL_NO_SURFACE;
    for (const EGLint *a = attributes; a && *a != EGL_NONE; a += 2) {
        if (a[0] == EGL_WIDTH) width = a[1];
        else if (a[0] == EGL_HEIGHT) height = a[1];
        else if (!((a[0] == EGL_TEXTURE_FORMAT || a[0] == EGL_TEXTURE_TARGET) && a[1] == EGL_NO_TEXTURE)
                 && !((a[0] == EGL_LARGEST_PBUFFER || a[0] == EGL_MIPMAP_TEXTURE) && !a[1])) {
            error = EGL_BAD_ATTRIBUTE;
            return EGL_NO_SURFACE;
        }
    }
    if (width < 0 || height < 0) { error = EGL_BAD_PARAMETER; return EGL_NO_SURFACE; }
    // An empty pbuffer is legal and is never read.
    return create_surface(index, width ? width : 1, height ? height : 1, NULL);
}

EGLSurface eglCreateWindowSurface(EGLDisplay display, EGLConfig config, EGLNativeWindowType window,
                                  const EGLint *attributes) {
    if (!valid(display)) return EGL_NO_SURFACE;
    int index = config_index(config), width = 0, height = 0;
    if (index < 0) return EGL_NO_SURFACE;
    if (!window) { error = EGL_BAD_NATIVE_WINDOW; return EGL_NO_SURFACE; }
    for (const EGLint *a = attributes; a && *a != EGL_NONE; a += 2) {
        if (a[0] != EGL_RENDER_BUFFER || a[1] != EGL_BACK_BUFFER) { error = EGL_BAD_ATTRIBUTE; return EGL_NO_SURFACE; }
    }
    if (ANativeWindow_query(window, QUERY_DEFAULT_WIDTH, &width) || ANativeWindow_query(window, QUERY_DEFAULT_HEIGHT, &height)
        || width <= 0 || height <= 0
        || ANativeWindow_setUsage(window, AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN | AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN)) {
        error = EGL_BAD_NATIVE_WINDOW;
        return EGL_NO_SURFACE;
    }
    // EGL chose a 565 window for a 565 configuration. The frames have 8 bits.
    if (!value_of(index, EGL_ALPHA_SIZE) && ANativeWindow_setBuffersFormat(window, AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM)) {
        error = EGL_BAD_NATIVE_WINDOW;
        return EGL_NO_SURFACE;
    }
    struct surface *s = create_surface(index, width, height, window);
    if (s) ANativeWindow_acquire(window);
    return s;
}
EGLSurface eglCreatePixmapSurface(EGLDisplay display, EGLConfig config, EGLNativePixmapType pixmap, const EGLint *a) {
    (void)config; (void)pixmap; (void)a;
    if (valid(display)) error = EGL_BAD_NATIVE_PIXMAP;
    return EGL_NO_SURFACE;
}
EGLSurface eglCreatePbufferFromClientBuffer(EGLDisplay display, EGLenum type, EGLClientBuffer buffer, EGLConfig config,
                                            const EGLint *a) {
    (void)type; (void)buffer; (void)config; (void)a;
    if (valid(display)) error = EGL_BAD_PARAMETER;
    return EGL_NO_SURFACE;
}

static void destroy(unsigned int op, unsigned int id) {
    struct context r;
    unsigned char *p = request(&r, op, 4);
    if (!p) { free(r.bytes); return; }
    put32(p, id);
    flush(&r);
    free(r.bytes);
}
static void release_surface(struct surface *s) {
    if (!s || s->current || !s->destroyed) return;
    destroy(OP_DESTROY_SURFACE, s->id);
    if (s->window) ANativeWindow_release(s->window);
    free(s);
}
static void release_context(struct context *c) {
    if (!c || c->current || !c->destroyed) return;
    destroy(OP_DESTROY_CONTEXT, c->id);
    while (c->siblings) forget_sibling(c, c->siblings->texture, 0);
    for (int i = 0; i < 5; ++i) free(c->strings[i]);
    for (int i = 0; i < MAPPINGS; ++i) free(c->mappings[i].bytes);
    free(c->extensions);
    free(c->bytes);
    free(c);
}
static void unbind(void) {
    struct context *c = tls;
    if (!c) return;
    store_images(c);
    flush(c);
    struct surface *draw = c->draw, *read = c->read;
    if (draw) --draw->current;
    if (read) --read->current;
    c->draw = c->read = NULL;
    c->current = 0;
    tls = NULL;
    release_surface(draw);
    if (read != draw) release_surface(read);
    release_context(c);
}

// Only the compositor of the host knows a picture by its name, and only while
// its surface lives. So only the queue of a window gets names: BLASTBufferQueue
// declares these two bits and nothing else. The ImageReader behind
// Bitmap.createBitmap(Picture) also declares the overlay, and its bitmap is
// read after the surface is gone.
static int composed(ANativeWindow *window) {
    const struct window_hooks *hooks = (const void *)window;
    uint64_t usage = 0;
    if (hooks->magic != WINDOW_MAGIC || hooks->version < (int)sizeof *hooks) return 0;
    return !hooks->perform(window, GET_CONSUMER_USAGE64, &usage) &&
        usage == (AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY | AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE);
}

EGLBoolean eglMakeCurrent(EGLDisplay display, EGLSurface draw_handle, EGLSurface read_handle, EGLContext handle) {
    if (display != (EGLDisplay)&display_token) { error = EGL_BAD_DISPLAY; return EGL_FALSE; }
    struct surface *draw = draw_handle, *read = read_handle;
    struct context *c = handle;
    if (!c) {
        if (draw || read) { error = EGL_BAD_MATCH; return EGL_FALSE; }
        unbind();
        return EGL_TRUE;
    }
    if (!draw != !read) { error = EGL_BAD_MATCH; return EGL_FALSE; }
    if (c == tls && c->draw == draw && c->read == read) return EGL_TRUE;
    if (c != tls && c->current) { error = EGL_BAD_ACCESS; return EGL_FALSE; }
    if (tls) store_images(tls);
    if (tls && !flush(tls)) { error = EGL_CONTEXT_LOST; return EGL_FALSE; }
    struct context r;
    int strings = !c->strings[0];
    unsigned char *p = request(&r, OP_MAKE_CURRENT, 16);
    if (!p) { free(r.bytes); error = lost ? EGL_CONTEXT_LOST : EGL_BAD_ALLOC; return EGL_FALSE; }
    put32(put32(put32(put32(p, c->id), draw ? draw->id : 0), read ? read->id : 0), strings);
    unsigned int status;
    if (!submit(&r, &status)) return EGL_FALSE;
    for (int i = 0; strings && status == EGL_SUCCESS && i < 5; ++i) {
        unsigned int size = 0;
        receive(&size, 4);
        c->strings[i] = calloc(1, size <= 65536 ? size + 1 : 1);
        if (c->strings[i] && size <= 65536) take(c->strings[i], size);
        if (!c->strings[i]) status = EGL_BAD_ALLOC;
    }
    sync_end();
    if (status != EGL_SUCCESS) { error = status; return EGL_FALSE; }
    if (strings) keep_offered(c);
    if (draw) ++draw->current;
    if (read) ++read->current;
    if (tls == c) {
        struct surface *old_draw = c->draw, *old_read = c->read;
        if (old_draw) --old_draw->current;
        if (old_read) --old_read->current;
        release_surface(old_draw);
        if (old_read != old_draw) release_surface(old_read);
    } else {
        unbind();
    }
    c->draw = draw;
    c->read = read;
    c->current = 1;
    tls = c;
    if (ios_capable && c->version >= 2 && draw && draw->window && !draw->ios_tried) {
        draw->ios_tried = 1;
        if (!composed(draw->window)) return EGL_TRUE;
        unsigned char *ep = put(c, OP_ENABLE_IOSURFACE, 8);
        if (ep) {
            put32(put32(ep, draw->id), !value_of(draw->config, EGL_ALPHA_SIZE));
            unsigned int enable_status = EGL_BAD_MATCH;
            if (sync_begin(c)) {
                receive(&enable_status, 4);
                sync_end();
                if (enable_status == EGL_SUCCESS) draw->ios_active = 1;
            }
        }
    }
    return EGL_TRUE;
}

static int window_failed(const char *step, int status) {
    fprintf(stderr, "EGL: window %s failed %d\n", step, status);
    error = EGL_BAD_NATIVE_WINDOW;
    return 0;
}
// Copies the frame to the next window buffer. Only this thread uses it.
static int fill(struct context *c, struct surface *s, ANativeWindowBuffer *buffer, AHardwareBuffer *hardware, int fence) {
    int result;
    AHardwareBuffer_Desc d = {0};
    AHardwareBuffer_describe(hardware, &d);
    unsigned char *out = NULL;
    // The lock takes ownership of the fence.
    if (d.format != AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM && d.format != AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM) {
        ANativeWindow_cancelBuffer(s->window, buffer, fence);
        return window_failed("format", (int)d.format);
    }
    result = AHardwareBuffer_lock(hardware, AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN, fence, NULL, (void **)&out);
    if (result || !out) {
        ANativeWindow_cancelBuffer(s->window, buffer, -1);
        return window_failed("lock", result);
    }
    unsigned int width = (int)d.width < s->width ? (int)d.width : s->width;
    unsigned int height = (int)d.height < s->height ? (int)d.height : s->height;
    unsigned int status = EGL_CONTEXT_LOST;
    int did_ios = 0;
    if (s->ios_active) {
        // This buffer is back, so its last picture has no reader left. That
        // also counts when the frame itself has to go as pixels.
        unsigned int name[4] = {0};
        uint64_t magic;
        memcpy(&magic, out, 8);
        if (magic == AETHER_IOSURFACE_MAGIC && d.stride >= 8) memcpy(name, out + 8, 16);
        unsigned char *p = put(c, OP_SWAP_IOSURFACE, 28);
        if (p) {
            int whole = d.width == (unsigned int)s->width && d.height == (unsigned int)s->height;
            p = put32(put32(put32(put32(p, s->id), whole ? width : 1), height), !value_of(s->config, EGL_ALPHA_SIZE));
            put32(put32(put32(p, name[0]), name[1]), (name[2] & 0xffff) | name[3] << 16);
            if (sync_begin(c)) {
                unsigned int reply[4] = {EGL_CONTEXT_LOST};
                if (reply_left == sizeof(reply)) receive(reply, sizeof(reply));
                sync_end();
                if (!lost && reply[0] == EGL_SUCCESS) {
                    const unsigned int tag[6] = {reply[1], reply[2], reply[3] & 0xffff, reply[3] >> 16, width, height};
                    magic = AETHER_IOSURFACE_MAGIC;
                    memcpy(out, &magic, 8);
                    memcpy(out + 8, tag, sizeof(tag));
                    status = EGL_SUCCESS;
                    did_ios = 1;
                }
            }
        }
    }
    if (!did_ios && !lost) {
        unsigned char *sp = put(c, OP_SWAP, 12);
        if (sp) {
            put32(put32(put32(sp, s->id), width), height);
            if (sync_begin(c)) {
                receive(&status, 4);
                if (status == EGL_SUCCESS && reply_left == (size_t)width * height * 4) {
                    if (d.stride == width) receive(out, reply_left);
                    else for (unsigned int y = 0; y < height; ++y) receive(out + (size_t)y * d.stride * 4, width * 4);
                    // Blending leaves values in the alpha that this surface does not have.
                    for (unsigned int y = 0; !value_of(s->config, EGL_ALPHA_SIZE) && y < height; ++y)
                        for (unsigned int x = 0; x < width; ++x) out[((size_t)y * d.stride + x) * 4 + 3] = 0xff;
                }
                sync_end();
                if (lost) status = EGL_CONTEXT_LOST;
            }
        }
    }
    AHardwareBuffer_unlock(hardware, NULL);
    if (status != EGL_SUCCESS) {
        ANativeWindow_cancelBuffer(s->window, buffer, -1);
        error = status;
        return 0;
    }
    result = ANativeWindow_queueBuffer(s->window, buffer, -1);
    if (result) return window_failed("queue", result);
    // The next frame follows the size the window has now.
    int w = 0, h = 0;
    unsigned char *p = NULL;
    if (!ANativeWindow_query(s->window, QUERY_DEFAULT_WIDTH, &w) && !ANativeWindow_query(s->window, QUERY_DEFAULT_HEIGHT, &h)
        && w > 0 && h > 0 && (w != s->width || h != s->height) && (p = put(c, OP_RESIZE_SURFACE, 12))) {
        put32(put32(put32(p, s->id), w), h);
        s->width = w;
        s->height = h;
    }
    return 1;
}
static int present(struct context *c, struct surface *s) {
    ANativeWindowBuffer *buffer = NULL;
    int fence = -1;
    int result = ANativeWindow_dequeueBuffer(s->window, &buffer, &fence);
    if (result || !buffer) return window_failed("dequeue", result);
    // An app that closes frees the buffers of its window from another thread
    // (Surface::freeAllBuffers), this one too. Our reference keeps it alive.
    AHardwareBuffer *hardware = ANativeWindowBuffer_getHardwareBuffer(buffer);
    AHardwareBuffer_acquire(hardware);
    int shown = fill(c, s, buffer, hardware, fence);
    AHardwareBuffer_release(hardware);
    return shown;
}
EGLBoolean eglSwapBuffers(EGLDisplay display, EGLSurface handle) {
    if (!valid(display)) return EGL_FALSE;
    struct surface *s = handle;
    if (!s || !tls || tls->draw != s) { error = EGL_BAD_SURFACE; return EGL_FALSE; }
    if (lost) { error = EGL_CONTEXT_LOST; return EGL_FALSE; }
    store_images(tls);
    if (!s->window) { flush(tls); return EGL_TRUE; } // no effect on a pbuffer
    return present(tls, s) ? EGL_TRUE : EGL_FALSE;
}

EGLBoolean eglDestroyContext(EGLDisplay display, EGLContext handle) {
    if (!valid(display)) return EGL_FALSE;
    if (!handle) { error = EGL_BAD_CONTEXT; return EGL_FALSE; }
    ((struct context *)handle)->destroyed = 1;
    release_context(handle);
    return EGL_TRUE;
}
EGLBoolean eglDestroySurface(EGLDisplay display, EGLSurface handle) {
    if (!valid(display)) return EGL_FALSE;
    if (!handle) { error = EGL_BAD_SURFACE; return EGL_FALSE; }
    ((struct surface *)handle)->destroyed = 1;
    release_surface(handle);
    return EGL_TRUE;
}

EGLBoolean eglQueryContext(EGLDisplay display, EGLContext handle, EGLint name, EGLint *out) {
    if (!valid(display)) return EGL_FALSE;
    struct context *c = handle;
    if (!c) { error = EGL_BAD_CONTEXT; return EGL_FALSE; }
    switch (name) {
        case EGL_CONTEXT_CLIENT_VERSION: *out = c->version; return EGL_TRUE;
        case EGL_CONTEXT_CLIENT_TYPE: *out = EGL_OPENGL_ES_API; return EGL_TRUE;
        case EGL_CONFIG_ID: *out = c->config + 1; return EGL_TRUE;
        case EGL_RENDER_BUFFER: *out = c->draw ? EGL_BACK_BUFFER : EGL_NONE; return EGL_TRUE;
        default: error = EGL_BAD_ATTRIBUTE; return EGL_FALSE;
    }
}
EGLBoolean eglQuerySurface(EGLDisplay display, EGLSurface handle, EGLint name, EGLint *out) {
    if (!valid(display)) return EGL_FALSE;
    struct surface *s = handle;
    if (!s) { error = EGL_BAD_SURFACE; return EGL_FALSE; }
    switch (name) {
        case EGL_WIDTH: *out = s->width; return EGL_TRUE;
        case EGL_HEIGHT: *out = s->height; return EGL_TRUE;
        case EGL_CONFIG_ID: *out = s->config + 1; return EGL_TRUE;
        case EGL_RENDER_BUFFER: *out = EGL_BACK_BUFFER; return EGL_TRUE;
        case EGL_SWAP_BEHAVIOR: *out = EGL_BUFFER_DESTROYED; return EGL_TRUE;
        case EGL_MULTISAMPLE_RESOLVE: *out = EGL_MULTISAMPLE_RESOLVE_DEFAULT; return EGL_TRUE;
        case EGL_TEXTURE_FORMAT: case EGL_TEXTURE_TARGET: *out = EGL_NO_TEXTURE; return EGL_TRUE;
        case EGL_MIPMAP_TEXTURE: case EGL_MIPMAP_LEVEL: case EGL_LARGEST_PBUFFER: *out = 0; return EGL_TRUE;
        case EGL_HORIZONTAL_RESOLUTION: case EGL_VERTICAL_RESOLUTION: case EGL_PIXEL_ASPECT_RATIO:
            *out = EGL_UNKNOWN; return EGL_TRUE;
        default: error = EGL_BAD_ATTRIBUTE; return EGL_FALSE;
    }
}
EGLBoolean eglSurfaceAttrib(EGLDisplay display, EGLSurface handle, EGLint name, EGLint value) {
    if (!valid(display)) return EGL_FALSE;
    if (!handle) error = EGL_BAD_SURFACE;
    else if (name == EGL_SWAP_BEHAVIOR && value == EGL_BUFFER_DESTROYED) return EGL_TRUE;
    else error = name == EGL_SWAP_BEHAVIOR ? EGL_BAD_MATCH : EGL_BAD_ATTRIBUTE;
    return EGL_FALSE;
}
EGLBoolean eglBindTexImage(EGLDisplay display, EGLSurface surface, EGLint buffer) {
    (void)surface; (void)buffer;
    if (valid(display)) error = EGL_BAD_MATCH;
    return EGL_FALSE;
}
EGLBoolean eglReleaseTexImage(EGLDisplay display, EGLSurface surface, EGLint buffer) {
    return eglBindTexImage(display, surface, buffer);
}
EGLBoolean eglCopyBuffers(EGLDisplay display, EGLSurface surface, EGLNativePixmapType pixmap) {
    (void)surface; (void)pixmap;
    if (valid(display)) error = EGL_BAD_NATIVE_PIXMAP;
    return EGL_FALSE;
}
// Frames are paced by the free buffers of the window.
EGLBoolean eglSwapInterval(EGLDisplay display, EGLint interval) { (void)interval; return valid(display); }
EGLBoolean eglWaitGL(void) { if (tls) glFinish(); return EGL_TRUE; }
EGLBoolean eglWaitClient(void) { return eglWaitGL(); }
EGLBoolean eglWaitNative(EGLint engine) {
    if (engine == EGL_CORE_NATIVE_ENGINE) return EGL_TRUE;
    error = EGL_BAD_PARAMETER;
    return EGL_FALSE;
}
EGLBoolean eglBindAPI(EGLenum api) {
    if (api == EGL_OPENGL_ES_API) return EGL_TRUE;
    error = EGL_BAD_PARAMETER;
    return EGL_FALSE;
}
EGLenum eglQueryAPI(void) { return EGL_OPENGL_ES_API; }
EGLContext eglGetCurrentContext(void) { return tls; }
EGLSurface eglGetCurrentSurface(EGLint which) {
    return !tls ? EGL_NO_SURFACE : which == EGL_READ ? tls->read : tls->draw;
}
EGLDisplay eglGetCurrentDisplay(void) { return tls ? (EGLDisplay)&display_token : EGL_NO_DISPLAY; }
EGLBoolean eglReleaseThread(void) { unbind(); error = EGL_SUCCESS; return EGL_TRUE; }
// Resources belong to handles that may still be current on other threads.
// The provider releases what is left when the process ends.
EGLBoolean eglTerminate(EGLDisplay display) {
    if (display != (EGLDisplay)&display_token) { error = EGL_BAD_DISPLAY; return EGL_FALSE; }
    return EGL_TRUE;
}
EGLint eglGetError(void) {
    EGLint value = error;
    error = EGL_SUCCESS;
    return value;
}

static EGLImageKHR create_image(EGLDisplay display, EGLContext context, EGLenum target, EGLClientBuffer buffer,
                                const EGLint *attributes) {
    (void)attributes; // the only one, EGL_IMAGE_PRESERVED, holds for a copy
    if (!valid(display)) return EGL_NO_IMAGE_KHR;
    if (target != EGL_NATIVE_BUFFER_ANDROID || !buffer) { error = EGL_BAD_PARAMETER; return EGL_NO_IMAGE_KHR; }
    if (context != EGL_NO_CONTEXT) { error = EGL_BAD_CONTEXT; return EGL_NO_IMAGE_KHR; }
    AHardwareBuffer *hardware = ANativeWindowBuffer_getHardwareBuffer((ANativeWindowBuffer *)buffer);
    AHardwareBuffer_Desc d = {0};
    AHardwareBuffer_describe(hardware, &d);
    if ((d.format != AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM && d.format != AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM &&
         d.format != IMAGE_565) ||
        d.layers != 1) {
        fprintf(stderr, "EGL: no image from format %u with %u layers\n", d.format, d.layers);
        error = EGL_BAD_PARAMETER;
        return EGL_NO_IMAGE_KHR;
    }
    struct image *image = malloc(sizeof(*image));
    if (!image) { error = EGL_BAD_ALLOC; return EGL_NO_IMAGE_KHR; }
    AHardwareBuffer_acquire(hardware);
    image->buffer = hardware;
    return image;
}
static EGLBoolean destroy_image(EGLDisplay display, EGLImageKHR handle) {
    if (!valid(display)) return EGL_FALSE;
    struct image *image = handle;
    if (!image) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    AHardwareBuffer_release(image->buffer);
    free(image);
    return EGL_TRUE;
}

// EGL_KHR_fence_sync over a finish: when the call returns the work is done, so
// the fence is born signaled and waiting for it never needs a context.
struct fence { int kept; };
static EGLSyncKHR create_sync(EGLDisplay display, EGLenum type, const EGLint *attributes) {
    if (!valid(display)) return EGL_NO_SYNC_KHR;
    if (type != EGL_SYNC_FENCE_KHR || (attributes && attributes[0] != EGL_NONE)) {
        error = EGL_BAD_ATTRIBUTE;
        return EGL_NO_SYNC_KHR;
    }
    if (!tls) { error = EGL_BAD_MATCH; return EGL_NO_SYNC_KHR; }
    struct fence *fence = calloc(1, sizeof(*fence));
    if (!fence) { error = EGL_BAD_ALLOC; return EGL_NO_SYNC_KHR; }
    glFinish();
    return fence;
}
static int valid_sync(EGLDisplay display, EGLSyncKHR sync) {
    if (!valid(display)) return 0;
    if (!sync) error = EGL_BAD_PARAMETER;
    return sync != NULL;
}
static EGLBoolean destroy_sync(EGLDisplay display, EGLSyncKHR sync) {
    if (!valid_sync(display, sync)) return EGL_FALSE;
    free(sync);
    return EGL_TRUE;
}
static EGLint client_wait_sync(EGLDisplay display, EGLSyncKHR sync, EGLint flags, EGLTimeKHR timeout) {
    (void)flags; (void)timeout;
    return valid_sync(display, sync) ? EGL_CONDITION_SATISFIED_KHR : EGL_FALSE;
}
static EGLint wait_sync(EGLDisplay display, EGLSyncKHR sync, EGLint flags) {
    if (!valid_sync(display, sync)) return EGL_FALSE;
    if (!tls) { error = EGL_BAD_MATCH; return EGL_FALSE; }
    if (flags) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    return EGL_TRUE;
}
static EGLBoolean get_sync(EGLDisplay display, EGLSyncKHR sync, EGLint name, EGLint *value) {
    if (!valid_sync(display, sync)) return EGL_FALSE;
    switch (name) {
        case EGL_SYNC_TYPE_KHR: *value = EGL_SYNC_FENCE_KHR; return EGL_TRUE;
        case EGL_SYNC_STATUS_KHR: *value = EGL_SIGNALED_KHR; return EGL_TRUE;
        case EGL_SYNC_CONDITION_KHR: *value = EGL_SYNC_PRIOR_COMMANDS_COMPLETE_KHR; return EGL_TRUE;
        default: error = EGL_BAD_ATTRIBUTE; return EGL_FALSE;
    }
}

typedef __eglMustCastToProperFunctionPointerType procedure;
static const struct { const char *name; procedure address; } procedures[] = {
#define GL_FUNCTION(name) {#name, (procedure)name},
#include "functions.inc"
#undef GL_FUNCTION
    {"eglCreateImageKHR", (procedure)create_image},
    {"eglDestroyImageKHR", (procedure)destroy_image},
    {"eglCreateSyncKHR", (procedure)create_sync},
    {"eglDestroySyncKHR", (procedure)destroy_sync},
    {"eglClientWaitSyncKHR", (procedure)client_wait_sync},
    {"eglWaitSyncKHR", (procedure)wait_sync},
    {"eglGetSyncAttribKHR", (procedure)get_sync},
    {"glEGLImageTargetTexture2DOES", (procedure)image_target_texture},
    {"glEGLImageTargetRenderbufferStorageOES", (procedure)image_target_renderbuffer},
    {"glDiscardFramebufferEXT", (procedure)discard_framebuffer},
    {"glBindVertexArrayOES", (procedure)glBindVertexArray},
    {"glDeleteVertexArraysOES", (procedure)glDeleteVertexArrays},
    {"glGenVertexArraysOES", (procedure)glGenVertexArrays},
    {"glIsVertexArrayOES", (procedure)glIsVertexArray},
};
procedure eglGetProcAddress(const char *name) {
    for (size_t i = 0; name && i < sizeof(procedures) / sizeof(procedures[0]); ++i)
        if (!strcmp(name, procedures[i].name)) return procedures[i].address;
    return NULL;
}
