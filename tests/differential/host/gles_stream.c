// End to end check of the GLES driver against the ANGLE provider, without
// Android: the driver source is compiled for the host with a window in memory.
#include "window/shim.h"
#include "../../fixtures/egl_probe/display.c"
#include <math.h>
#include <signal.h>
#include <spawn.h>
#include <sys/wait.h>
#include <time.h>
#undef socket
#undef connect

int test_socket_fd = -1;
static ANativeWindowBuffer *as_buffer(AHardwareBuffer *b) { return (ANativeWindowBuffer *)b; }
int ANativeWindow_dequeueBuffer(ANativeWindow *w, ANativeWindowBuffer **b, int *fence) {
    AHardwareBuffer *h = &w->buffer;
    if ((int)h->width != w->width || (int)h->height != w->height) {
        free(h->bytes);
        *h = (AHardwareBuffer){w->width, w->height, w->width + 3, w->format ? w->format : 1, NULL, 0};
        h->bytes = malloc((size_t)h->stride * h->height * 4);
    }
    memset(h->bytes, 0xee, (size_t)h->stride * h->height * 4);
    *b = as_buffer(h);
    *fence = -1;
    return 0;
}
int ANativeWindow_queueBuffer(ANativeWindow *w, ANativeWindowBuffer *b, int f) { (void)b; (void)f; ++w->queued; return 0; }
int ANativeWindow_cancelBuffer(ANativeWindow *w, ANativeWindowBuffer *b, int f) { (void)b; (void)f; ++w->cancelled; return 0; }
int ANativeWindow_setUsage(ANativeWindow *w, uint64_t usage) { (void)w; return usage == 0x33 ? 0 : -1; }
int ANativeWindow_setBuffersFormat(ANativeWindow *w, int32_t format) { w->format = format; return 0; }
int ANativeWindow_query(const ANativeWindow *w, int what, int *value) { *value = what == 6 ? w->width : w->height; return 0; }
AHardwareBuffer *ANativeWindowBuffer_getHardwareBuffer(ANativeWindowBuffer *b) { return (AHardwareBuffer *)b; }

#define CHECK(e) do { if (!(e)) { fprintf(stderr, "%s:%d: %s (egl %#x, gl %#x)\n", __FILE__, __LINE__, #e, \
    eglGetError(), glGetError()); exit(1); } } while (0)
#define NO_ERROR() do { GLenum e_ = glGetError(); if (e_) { fprintf(stderr, "%s:%d: gl %#x\n", __FILE__, __LINE__, e_); exit(1); } } while (0)

extern char **environ;
static pid_t provider;
static void start(const char *path, const char *libraries) {
    int pair[2];
    CHECK(!socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
    fcntl(pair[0], F_SETFD, FD_CLOEXEC);
    test_socket_fd = pair[0];
    posix_spawn_file_actions_t actions;
    posix_spawn_file_actions_init(&actions);
    posix_spawn_file_actions_addchdir_np(&actions, libraries);
    posix_spawn_file_actions_adddup2(&actions, pair[1], 3 + pair[1]);
    char fd[16];
    snprintf(fd, sizeof(fd), "%d", 3 + pair[1]);
    char *arguments[] = {(char *)path, fd, getenv("PROGRAMS"), NULL}, *empty[] = {NULL};
    CHECK(!posix_spawn(&provider, path, &actions, NULL, arguments, empty));
    close(pair[1]);
}
static int finish(void) {
    int status = 0;
    CHECK(waitpid(provider, &status, 0) == provider);
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}

static EGLDisplay d;
static EGLConfig config;
static void open_display(void) {
    EGLint major, minor, n;
    CHECK((d = eglGetDisplay(EGL_DEFAULT_DISPLAY)));
    CHECK(eglInitialize(d, &major, &minor) && major == 1 && minor == 4);
    // The attributes Impeller asks for.
    EGLint wanted[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_DEPTH_SIZE, 24, EGL_STENCIL_SIZE, 8, EGL_NONE};
    CHECK(eglChooseConfig(d, wanted, &config, 1, &n) && n == 1);
    EGLint value;
    CHECK(eglGetConfigAttrib(d, config, EGL_NATIVE_VISUAL_ID, &value) && value == 1);
    CHECK(eglGetConfigAttrib(d, config, EGL_STENCIL_SIZE, &value) && value == 8);
    CHECK(!eglGetConfigAttrib(d, config, 0x9999, &value) && eglGetError() == EGL_BAD_ATTRIBUTE);
    CHECK(!eglGetConfigAttrib(d, (EGLConfig)77, EGL_RED_SIZE, &value) && eglGetError() == EGL_BAD_CONFIG);
}
// The choices of GLSurfaceView by default, and of apps that ask for 565.
static void check_configurations(void) {
    EGLConfig found[CONFIG_LIMIT];
    EGLint n, red, alpha, visual, depth, samples;
    EGLint plain[] = {EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 0, EGL_DEPTH_SIZE, 16,
        EGL_STENCIL_SIZE, 0, EGL_NONE};
    CHECK(eglChooseConfig(d, plain, found, CONFIG_LIMIT, &n) && n > 0);
    CHECK(eglGetConfigAttrib(d, found[0], EGL_ALPHA_SIZE, &alpha) && eglGetConfigAttrib(d, found[0], EGL_DEPTH_SIZE, &depth)
        && eglGetConfigAttrib(d, found[0], EGL_NATIVE_VISUAL_ID, &visual) && eglGetConfigAttrib(d, found[0], EGL_SAMPLES, &samples));
    CHECK(alpha == 0 && depth >= 16 && visual == 2 && samples == 0);
    EGLint small[] = {EGL_RED_SIZE, 5, EGL_GREEN_SIZE, 6, EGL_BLUE_SIZE, 5, EGL_DEPTH_SIZE, 16, EGL_SAMPLE_BUFFERS, 1,
        EGL_SAMPLES, 2, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_NONE};
    CHECK(eglChooseConfig(d, small, NULL, 0, &n) && n > 0 && eglChooseConfig(d, small, found, CONFIG_LIMIT, &n));
    CHECK(eglGetConfigAttrib(d, found[0], EGL_RED_SIZE, &red) && red == 8); // more bits first
    CHECK(eglGetConfigAttrib(d, found[n - 1], EGL_RED_SIZE, &red) && red == 5);
    CHECK(eglGetConfigAttrib(d, found[n - 1], EGL_SAMPLES, &samples) && samples >= 2);
    EGLint one[] = {EGL_CONFIG_ID, 3, EGL_RED_SIZE, 99, EGL_NONE}, none[] = {EGL_RED_SIZE, 9, EGL_NONE},
        wrong[] = {0x9999, 1, EGL_NONE};
    CHECK(eglChooseConfig(d, one, found, 1, &n) && n == 1 && eglGetConfigAttrib(d, found[0], EGL_CONFIG_ID, &red) && red == 3);
    CHECK(eglChooseConfig(d, none, found, 1, &n) && n == 0);
    CHECK(!eglChooseConfig(d, wrong, found, 1, &n) && eglGetError() == EGL_BAD_ATTRIBUTE);
}
// A surface without alpha is opaque even where the app wrote a clear pixel.
static void check_opaque(void) {
    EGLint small[] = {EGL_RED_SIZE, 5, EGL_GREEN_SIZE, 6, EGL_BLUE_SIZE, 5, EGL_NONE}, n, version[] = {EGL_NONE};
    EGLConfig found[CONFIG_LIMIT];
    CHECK(eglChooseConfig(d, small, found, CONFIG_LIMIT, &n) && n);
    ANativeWindow window = {.width = 8, .height = 4, .format = 4};
    EGLSurface s = eglCreateWindowSurface(d, found[n - 1], &window, NULL);
    EGLContext c = eglCreateContext(d, found[n - 1], EGL_NO_CONTEXT, version); // 1.1, without a version
    CHECK(s && c && window.format == 2 && eglMakeCurrent(d, s, s, c));
    glClearColor(1, 0, 0, 0);
    glClear(GL_COLOR_BUFFER_BIT);
    unsigned int pixel;
    CHECK(eglSwapBuffers(d, s));
    memcpy(&pixel, window.buffer.bytes, 4);
    CHECK(pixel == 0xff0000ffu);
    CHECK(eglMakeCurrent(d, NULL, NULL, NULL) && eglDestroySurface(d, s) && eglDestroyContext(d, c));
    free(window.buffer.bytes);
}
static EGLContext context(int version, EGLContext share) {
    EGLint attributes[] = {EGL_CONTEXT_CLIENT_VERSION, version, EGL_NONE};
    EGLContext c = eglCreateContext(d, config, share, attributes);
    CHECK(c);
    return c;
}
static GLuint shader(GLenum kind, const char *source) {
    GLuint s = glCreateShader(kind);
    // In two pieces, one with an explicit length.
    const char *parts[] = {source, source + 10};
    GLint lengths[] = {10, -1}, ok = 0;
    glShaderSource(s, 2, parts, lengths);
    glCompileShader(s);
    glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
    char log[512] = "";
    if (!ok) { glGetShaderInfoLog(s, sizeof(log), NULL, log); fprintf(stderr, "%s\n", log); exit(1); }
    return s;
}
static GLuint program(const char *vertex, const char *fragment) {
    GLuint p = glCreateProgram();
    GLint ok = 0;
    glAttachShader(p, shader(GL_VERTEX_SHADER, vertex));
    glAttachShader(p, shader(GL_FRAGMENT_SHADER, fragment));
    glBindAttribLocation(p, 0, "position");
    glLinkProgram(p);
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    CHECK(ok);
    return p;
}
static unsigned int at(const ANativeWindow *w, int x, int y) {
    unsigned int value;
    memcpy(&value, w->buffer.bytes + 4 * ((size_t)y * w->buffer.stride + x), 4);
    return value;
}
#define RED 0xff0000ffu
#define GREEN 0xff00ff00u
#define BLUE 0xffff0000u

static void check_drawing(ANativeWindow *window) {
    CHECK(strstr((char *)glGetString(GL_VERSION), "OpenGL ES 3.0"));
    GLint value = 0, extensions = 0;
    glGetIntegerv(GL_NUM_EXTENSIONS, &extensions);
    CHECK(extensions > 5 && glGetStringi(GL_EXTENSIONS, extensions - 1));
    CHECK(!strcmp((char *)glGetStringi(GL_EXTENSIONS, extensions - 1), "GL_OES_EGL_image_external_essl3"));
    CHECK(strstr((char *)glGetString(GL_EXTENSIONS), "GL_OES_EGL_image_external ") && !strstr((char *)glGetString(GL_EXTENSIONS), "ANGLE"));
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &value);
    CHECK(value >= 4096);
    float range[2] = {0};
    glGetFloatv(GL_DEPTH_RANGE, range);
    CHECK(range[1] == 1);
    int precision[2], bits;
    glGetShaderPrecisionFormat(GL_FRAGMENT_SHADER, GL_HIGH_FLOAT, precision, &bits);
    CHECK(bits >= 16);

    GLuint p = program("attribute vec2 position; uniform vec2 offset; varying vec2 uv;\n"
                       "void main() { uv = position * .5 + .5; gl_Position = vec4(position + offset, 0, 1); }",
                       "precision mediump float; varying vec2 uv; uniform sampler2D image; uniform vec4 tint;\n"
                       "void main() { gl_FragColor = texture2D(image, uv) * tint; }");
    glUseProgram(p);
    char name[32];
    GLint size;
    GLenum type;
    GLsizei length;
    glGetActiveAttrib(p, 0, sizeof(name), &length, &size, &type, name);
    CHECK(!strcmp(name, "position") && length == 8 && type == GL_FLOAT_VEC2);
    glUniform4fv(glGetUniformLocation(p, "tint"), 1, (float[]){1, 1, 1, 1});
    glUniform1i(glGetUniformLocation(p, "image"), 0);
    float tint[4] = {0};
    glGetUniformfv(p, glGetUniformLocation(p, "tint"), tint);
    CHECK(tint[3] == 1);

    // Upload with a row length and skipped pixels: only the 2x2 middle counts.
    unsigned int pixels[4 * 4];
    for (int i = 0; i < 16; ++i) pixels[i] = 0xff777777;
    pixels[5] = RED; pixels[6] = GREEN; pixels[9] = BLUE; pixels[10] = 0xffffffff;
    GLuint texture;
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glPixelStorei(GL_UNPACK_ROW_LENGTH, 4);
    glPixelStorei(GL_UNPACK_SKIP_PIXELS, 1);
    glPixelStorei(GL_UNPACK_SKIP_ROWS, 1);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 2, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    glPixelStorei(GL_UNPACK_ROW_LENGTH, 0);
    glPixelStorei(GL_UNPACK_SKIP_PIXELS, 0);
    glPixelStorei(GL_UNPACK_SKIP_ROWS, 0);
    NO_ERROR();

    const float quad[] = {-1, -1, 1, -1, -1, 1, 1, 1};
    const GLushort strip[] = {0, 1, 2, 3};
    glViewport(0, 0, window->width, window->height);
    // Buffers, then vertices and indices in guest memory. Same picture.
    for (int client = 0; client < 3; ++client) {
        GLuint buffers[2], vao = 0;
        glClearColor(0, 0, 0, 0);
        glClear(GL_COLOR_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
        if (client == 0) {
            glGenVertexArrays(1, &vao);
            glBindVertexArray(vao);
            glGenBuffers(2, buffers);
            glBindBuffer(GL_ARRAY_BUFFER, buffers[0]);
            glBufferData(GL_ARRAY_BUFFER, sizeof(quad), NULL, GL_STATIC_DRAW);
            glBufferSubData(GL_ARRAY_BUFFER, 0, 16, quad);
            void *map = glMapBufferRange(GL_ARRAY_BUFFER, 16, 16, GL_MAP_WRITE_BIT);
            CHECK(map);
            memcpy(map, quad + 4, 16);
            CHECK(glUnmapBuffer(GL_ARRAY_BUFFER));
            float *back = glMapBufferRange(GL_ARRAY_BUFFER, 0, 32, GL_MAP_READ_BIT);
            CHECK(back && !memcmp(back, quad, 32));
            CHECK(glUnmapBuffer(GL_ARRAY_BUFFER) && !glUnmapBuffer(GL_ARRAY_BUFFER));
            CHECK(glGetError() == GL_INVALID_OPERATION);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, buffers[1]);
            glBufferData(GL_ELEMENT_ARRAY_BUFFER, sizeof(strip), strip, GL_STATIC_DRAW);
            glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, NULL);
        } else {
            glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 8, quad);
            void *pointer = NULL;
            glGetVertexAttribPointerv(0, GL_VERTEX_ATTRIB_ARRAY_POINTER, &pointer);
            CHECK(pointer == quad);
        }
        glEnableVertexAttribArray(0);
        if (client == 2) glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        else glDrawElements(GL_TRIANGLE_STRIP, 4, GL_UNSIGNED_SHORT, client ? strip : NULL);
        glBindVertexArray(0);
        glBindBuffer(GL_ARRAY_BUFFER, 0);
        NO_ERROR();
        CHECK(eglSwapBuffers(d, eglGetCurrentSurface(EGL_DRAW)));
        // GL rows go up and Android rows go down.
        int right = window->width - 2, bottom = window->height - 2;
        CHECK(at(window, 1, bottom) == RED && at(window, right, bottom) == GREEN);
        CHECK(at(window, 1, 1) == BLUE && at(window, right, 1) == 0xffffffff);
        CHECK(at(window, window->width, 1) == 0xeeeeeeee); // stride padding untouched
    }
    // Many draws in a frame from the same guest memory, rewritten after each
    // one: every draw keeps the vertices it had. Each adds one step of color
    // to its band, so a draw that is lost, repeated or moved changes a sum.
    // Without indices, with them, with draws of two lengths, with all the
    // bands in place and only the indices changing, and with each draw twice as
    // long as the one before.
    for (int kind = 0; kind < 5; ++kind) {
        enum { BANDS = 8, TURNS = 100 };
        GLuint sum, picture, white;
        glGenTextures(1, &white);
        glBindTexture(GL_TEXTURE_2D, white);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, "\377\377\377\377");
        glGenTextures(1, &picture);
        glBindTexture(GL_TEXTURE_2D, picture);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, BANDS, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
        glGenFramebuffers(1, &sum);
        glBindFramebuffer(GL_FRAMEBUFFER, sum);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, picture, 0);
        CHECK(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
        glViewport(0, 0, BANDS, 1);
        glClearColor(0, 0, 0, 0);
        glClear(GL_COLOR_BUFFER_BIT);
        glEnable(GL_BLEND);
        glBlendColor(0, 0, 0, 1 / 255.f);
        glBlendFunc(GL_CONSTANT_ALPHA, GL_ONE);
        glBindTexture(GL_TEXTURE_2D, white);
        int turns = kind == 4 ? 1 : TURNS;
        float *more = calloc(6 << (10 + BANDS), 8); // the rest is empty triangles
        CHECK(more);
        for (int i = 0; i < BANDS * turns; ++i) {
            float l = -1 + 2.f * (i % BANDS) / BANDS, r = l + 2.f / BANDS, band[24] = {l, -1, r, -1, l, 1, r, -1, r, 1, l, 1};
            GLushort order[] = {0, 1, 2, 3, 4, 5};
            static float all[BANDS][12];
            if (kind == 3) {
                memcpy(all[i % BANDS], band, sizeof(all[0]));
                for (int j = 0; j < 6; ++j) order[j] += i % BANDS * 6;
            }
            memcpy(more, band, 48);
            glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, kind == 4 ? more : kind == 3 ? all[0] : band);
            if (kind == 4) glDrawArrays(GL_TRIANGLES, 0, 6 << (10 + i));
            else if (kind & 1) glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, order);
            else glDrawArrays(GL_TRIANGLES, 0, kind == 2 && i % 3 ? 12 : 6);
            memset(band, 0, sizeof(band));
            memset(order, 0, sizeof(order));
        }
        free(more);
        unsigned char seen[BANDS * 4];
        glReadPixels(0, 0, BANDS, 1, GL_RGBA, GL_UNSIGNED_BYTE, seen);
        NO_ERROR();
        for (int i = 0; i < BANDS; ++i)
            if (seen[i * 4] != turns) { fprintf(stderr, "client draws, kind %d: band %d has %d of %d\n", kind, i, seen[i * 4], turns); exit(1); }
        glDisable(GL_BLEND);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glDeleteFramebuffers(1, &sum);
        glDeleteTextures(2, (GLuint[]){picture, white});
        glBindTexture(GL_TEXTURE_2D, texture);
        glViewport(0, 0, window->width, window->height);
    }
    unsigned char padded_rows[2 * 8];
    memset(padded_rows, 0xab, sizeof(padded_rows));
    glClearColor(1, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    glReadPixels(0, 0, 1, 2, GL_RGB, GL_UNSIGNED_BYTE, padded_rows);
    glReadPixels(0, 0, 1, 2, GL_RGBA, GL_UNSIGNED_BYTE, padded_rows + 8);
    glGetError();
    CHECK(padded_rows[8] == 255 && padded_rows[11] == 255);
    CHECK(padded_rows[3] == 0xab);

    GLsync fence = glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
    CHECK(fence && glIsSync(fence));
    GLenum waited = glClientWaitSync(fence, GL_SYNC_FLUSH_COMMANDS_BIT, 1000000000);
    CHECK(waited == GL_ALREADY_SIGNALED || waited == GL_CONDITION_SATISFIED);
    glDeleteSync(fence);
    CHECK(!glIsSync(fence));
    NO_ERROR();
}

static void check_refusals(void) {
    // An address is never forwarded: without a buffer the draw fails here.
    glBindVertexArray(0);
    GLuint vao;
    glGenVertexArrays(1, &vao);
    glBindVertexArray(vao);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, (void *)0x1234);
    CHECK(glGetError() == GL_INVALID_OPERATION);
    glDrawElements(GL_TRIANGLES, 3, GL_UNSIGNED_SHORT, (void *)0x1234);
    CHECK(glGetError() == GL_INVALID_OPERATION);
    glBindVertexArray(0);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, -1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, "xxxx");
    CHECK(glGetError() == GL_INVALID_VALUE);
    glEnable(0x1234);
    CHECK(glGetError() == GL_INVALID_ENUM);
    GLint untouched = 42;
    glGetIntegerv(0x1234, &untouched);
    CHECK(untouched == 42 && glGetError() == GL_INVALID_ENUM);
    CHECK(!eglGetProcAddress("glUnknownEXT") && eglGetProcAddress("glDiscardFramebufferEXT"));
}

static void *upload_thread(void *share) {
    EGLint one[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE};
    EGLContext c = context(3, share);
    EGLSurface s = eglCreatePbufferSurface(d, config, one);
    CHECK(s && eglMakeCurrent(d, s, s, c));
    static GLuint texture;
    unsigned int green = GREEN;
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &green);
    glFinish();
    // Destroyed while current: released with the thread.
    CHECK(eglDestroyContext(d, c) && eglDestroySurface(d, s));
    NO_ERROR();
    eglReleaseThread();
    return &texture;
}

// The offscreen layers of Impeller: a multisampled target, resolved into a
// texture with a blit, discarded, and sampled by the window. The same objects
// serve every frame, so each one must show the new content.
static void check_layers(EGLSurface surface, ANativeWindow *window) {
    static const float quad[] = {-1, -1, 1, -1, -1, 1, 1, 1};
    enum { LAYERS = 3, SIDE = 16 };
    GLuint p = program("attribute vec2 position; varying vec2 uv;\n"
                       "void main() { uv = position * .5 + .5; gl_Position = vec4(position, 0, 1); }",
                       "precision mediump float; varying vec2 uv; uniform sampler2D image;\n"
                       "void main() { gl_FragColor = texture2D(image, uv); }");
    GLuint q = program("attribute vec2 position;\nvoid main() { gl_Position = vec4(position, 0, 1); }",
                       "precision mediump float; uniform vec4 tint;\nvoid main() { gl_FragColor = tint; }");
    GLuint color[LAYERS], depth[LAYERS], texture[LAYERS], from[LAYERS], to[LAYERS], vertices;
    glGenBuffers(1, &vertices);
    glBindBuffer(GL_ARRAY_BUFFER, vertices);
    glBufferData(GL_ARRAY_BUFFER, sizeof(quad), quad, GL_STATIC_DRAW);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, NULL);
    glEnableVertexAttribArray(0);
    glGenRenderbuffers(LAYERS, color);
    glGenRenderbuffers(LAYERS, depth);
    glGenTextures(LAYERS, texture);
    glGenFramebuffers(LAYERS, from);
    glGenFramebuffers(LAYERS, to);
    for (int i = 0; i < LAYERS; ++i) {
        glBindRenderbuffer(GL_RENDERBUFFER, color[i]);
        glRenderbufferStorageMultisample(GL_RENDERBUFFER, 4, GL_RGBA8, SIDE, SIDE);
        glBindRenderbuffer(GL_RENDERBUFFER, depth[i]);
        glRenderbufferStorageMultisample(GL_RENDERBUFFER, 4, GL_DEPTH24_STENCIL8, SIDE, SIDE);
        glBindTexture(GL_TEXTURE_2D, texture[i]);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, SIDE, SIDE, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glBindFramebuffer(GL_FRAMEBUFFER, from[i]);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, color[i]);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, depth[i]);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, depth[i]);
        CHECK(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
        glBindFramebuffer(GL_FRAMEBUFFER, to[i]);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture[i], 0);
        CHECK(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
    }
    static const unsigned int colors[] = {RED, GREEN, BLUE};
    for (int frame = 0; frame < 6; ++frame) {
        for (int i = 0; i < LAYERS; ++i) {
            int c = (frame + i) % 3;
            glBindFramebuffer(GL_FRAMEBUFFER, from[i]);
            glViewport(0, 0, SIDE, SIDE);
            glClearColor(0, 0, 0, 0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            glUseProgram(q);
            glUniform4f(glGetUniformLocation(q, "tint"), c == 0, c == 1, c == 2, 1);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
            glBindFramebuffer(GL_READ_FRAMEBUFFER, from[i]);
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, to[i]);
            glBlitFramebuffer(0, 0, SIDE, SIDE, 0, 0, SIDE, SIDE, GL_COLOR_BUFFER_BIT, GL_NEAREST);
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, 0);
            glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
            glBindFramebuffer(GL_FRAMEBUFFER, from[i]);
            GLenum gone[] = {GL_COLOR_ATTACHMENT0, GL_DEPTH_ATTACHMENT, GL_STENCIL_ATTACHMENT};
            glInvalidateFramebuffer(GL_FRAMEBUFFER, 3, gone);
        }
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glClear(GL_COLOR_BUFFER_BIT);
        glUseProgram(p);
        for (int i = 0; i < LAYERS; ++i) {
            glViewport(i * SIDE, 0, SIDE, SIDE);
            glBindTexture(GL_TEXTURE_2D, texture[i]);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        }
        CHECK(eglSwapBuffers(d, surface));
        for (int i = 0; i < LAYERS; ++i) {
            unsigned int got = at(window, i * SIDE + 8, window->height - 8), want = colors[(frame + i) % 3];
            if (got == want) continue;
            fprintf(stderr, "frame %d layer %d: %#x, not %#x\n", frame, i, got, want);
            exit(1);
        }
    }
    // The same with the framebuffer bound during the change, with a name used
    // again after its texture is gone, and with an array layer.
    for (int round = 0; round < 3; ++round) {
        GLenum kind = round == 2 ? GL_TEXTURE_2D_ARRAY : GL_TEXTURE_2D;
        unsigned int pixel = 0;
        glDeleteTextures(1, texture);
        glGenTextures(1, texture);
        glBindTexture(kind, texture[0]);
        if (round == 2) glTexImage3D(kind, 0, GL_RGBA8, SIDE, SIDE, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
        else glTexImage2D(kind, 0, GL_RGBA, SIDE, SIDE, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
        glBindFramebuffer(GL_FRAMEBUFFER, to[0]);
        if (round == 2) glFramebufferTextureLayer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, texture[0], 0, 1);
        else glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, kind, texture[0], 0);
        for (int step = 0; step < 3; ++step) {
            glClearColor(step == 0, step == 1, step == 2, 1);
            glClear(GL_COLOR_BUFFER_BIT);
            glReadPixels(3, 3, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &pixel);
            CHECK(pixel == colors[step]);
            glTexParameteri(kind, GL_TEXTURE_MAX_LEVEL, step);
            NO_ERROR();
        }
        GLint level = 0;
        glGetTexParameteriv(kind, GL_TEXTURE_MAX_LEVEL, &level);
        CHECK(level == 2);
    }
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glClearColor(0, 0, 1, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(eglSwapBuffers(d, surface));
    NO_ERROR();
}

// A shape filled as Impeller fills a path: triangles that wind both ways count in
// the stencil, then a box is drawn where the count is not zero. A left half that
// was counted twice, once each way, stays empty.
static void check_stencil(EGLSurface surface, ANativeWindow *window) {
    static const GLfloat shape[] = {-1, -1, 1, -1, 1, 1, -1, 1, 0, -1, 0, 1};
    static const unsigned short count[] = {0, 1, 2, 0, 2, 3, /* back */ 0, 5, 4, 0, 3, 5}, cover[] = {0, 1, 2, 0, 2, 3};
    static const int sizes[][2] = {{1080, 2400}, {1080, 1400}, {1080, 2400}, {600, 2400}, {64, 20}};
    GLuint p = program("#version 300 es\nin vec2 p;\nvoid main() { gl_Position = vec4(p, 0, 1); }\n",
        "#version 300 es\nprecision mediump float;\nuniform vec4 tint;\nout vec4 color;\nvoid main() { color = tint; }\n");
    GLuint vertices, indices;
    int before[] = {window->width, window->height}, wrong = 0;
    EGLContext c = eglGetCurrentContext();
    EGLSurface first = surface;
    ANativeWindow *original = window, other = {.width = 90, .height = 50};
    glUseProgram(p);
    glGenBuffers(1, &vertices);
    glBindBuffer(GL_ARRAY_BUFFER, vertices);
    glBufferData(GL_ARRAY_BUFFER, sizeof(shape), shape, GL_STATIC_DRAW);
    glGenBuffers(1, &indices);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, indices);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, sizeof(count) + sizeof(cover), NULL, GL_STATIC_DRAW);
    glBufferSubData(GL_ELEMENT_ARRAY_BUFFER, 0, sizeof(count), count);
    glBufferSubData(GL_ELEMENT_ARRAY_BUFFER, sizeof(count), sizeof(cover), cover);
    GLint place = glGetAttribLocation(p, "p"), tint = glGetUniformLocation(p, "tint");
    glVertexAttribPointer(place, 2, GL_FLOAT, GL_FALSE, 0, NULL);
    glEnableVertexAttribArray(place);
    for (int i = 0; i < 6; ++i) {
        // Last, a new surface: its first frame counts too.
        if (i == 5) {
            CHECK((surface = eglCreateWindowSurface(d, config, window = &other, NULL)) && eglMakeCurrent(d, surface, surface, c));
        } else window->width = sizes[i][0];
        if (i < 5) window->height = sizes[i][1];
        for (int frame = 0; frame < 4; ++frame) {
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            glDisable(GL_STENCIL_TEST);
            glDepthMask(GL_TRUE);
            glStencilMaskSeparate(GL_FRONT, 0xffffffff);
            glStencilMaskSeparate(GL_BACK, 0xffffffff);
            glClearColor(0, 0, 1, 1);
            glClearDepthf(0);
            glClearStencil(0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            glViewport(0, 0, window->width, window->height);
            glEnable(GL_STENCIL_TEST);
            glStencilOpSeparate(GL_FRONT, GL_KEEP, GL_KEEP, GL_INCR_WRAP);
            glStencilOpSeparate(GL_BACK, GL_KEEP, GL_KEEP, GL_DECR_WRAP);
            glStencilFuncSeparate(GL_FRONT, GL_ALWAYS, 0, 0xffffffff);
            glStencilFuncSeparate(GL_BACK, GL_ALWAYS, 0, 0xffffffff);
            glColorMask(0, 0, 0, 0);
            glDrawElements(GL_TRIANGLES, 12, GL_UNSIGNED_SHORT, NULL);
            glColorMask(1, 1, 1, 1);
            glStencilOpSeparate(GL_FRONT_AND_BACK, GL_KEEP, GL_KEEP, GL_REPLACE);
            glStencilFuncSeparate(GL_FRONT_AND_BACK, GL_NOTEQUAL, 0, 0xffffffff);
            glUniform4f(tint, 0, 1, 0, 1);
            glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, (void *)sizeof(count));
            NO_ERROR();
            CHECK(eglSwapBuffers(d, surface));
            if (i < 5 && !frame) continue; // drawn before the window's new size reached the surface
            unsigned int left = at(window, 3, 9), right = at(window, window->buffer.width - 4, 9);
            if (left != BLUE || right != GREEN) {
                fprintf(stderr, "stencil %dx%d frame %d: left %#x right %#x\n", window->width, window->height, frame, left, right);
                wrong = 1;
            }
        }
    }
    CHECK(!wrong);
    glDisable(GL_STENCIL_TEST);
    // The state of the app stays when its surface changes.
    GLint value = 0;
    GLboolean depth = 1;
    GLuint framebuffer;
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
    glStencilMaskSeparate(GL_FRONT, 3);
    glStencilMaskSeparate(GL_BACK, 5);
    glDepthMask(GL_FALSE);
    glEnable(GL_SCISSOR_TEST);
    glEnable(GL_RASTERIZER_DISCARD);
    other.width = 70;
    CHECK(eglSwapBuffers(d, surface) && eglSwapBuffers(d, surface) && other.buffer.width == 70);
    glGetIntegerv(GL_STENCIL_WRITEMASK, &value);
    CHECK(value == 3);
    glGetIntegerv(GL_STENCIL_BACK_WRITEMASK, &value);
    CHECK(value == 5);
    glGetIntegerv(GL_FRAMEBUFFER_BINDING, &value);
    CHECK(value == (GLint)framebuffer);
    glGetBooleanv(GL_DEPTH_WRITEMASK, &depth);
    CHECK(!depth && glIsEnabled(GL_SCISSOR_TEST) && glIsEnabled(GL_RASTERIZER_DISCARD));
    glStencilMask(~0u);
    glDepthMask(GL_TRUE);
    glDisable(GL_SCISSOR_TEST);
    glDisable(GL_RASTERIZER_DISCARD);
    glDeleteFramebuffers(1, &framebuffer);
    NO_ERROR();
    CHECK(eglMakeCurrent(d, first, first, c) && eglDestroySurface(d, surface));
    free(other.buffer.bytes);
    original->width = before[0];
    original->height = before[1];
    CHECK(eglSwapBuffers(d, first));
}

// OpenGL ES 1.1: matrices, named arrays, one texture and the state queries.
static void check_fixed_function(EGLSurface surface, ANativeWindow *window) {
    enum { MODELVIEW = 0x1700, PROJECTION, MODELVIEW_MATRIX = 0x0BA6, VERTEX_ARRAY = 0x8074, COLOR_ARRAY = 0x8076,
           TEXCOORD_ARRAY = 0x8078, LIGHT0 = 0x4000, LIGHT_POSITION = 0x1203, FRONT = 0x0404, CLIENT_TEXTURE = 0x84E1 };
    EGLContext c = context(1, EGL_NO_CONTEXT);
    CHECK(eglMakeCurrent(d, surface, surface, c));
    CHECK(strstr((char *)glGetString(GL_VERSION), "OpenGL ES-CM 1.1") && glGetString(GL_EXTENSIONS));
    int w = window->width, h = window->height;
    glViewport(0, 0, w, h);
    glMatrixMode(PROJECTION);
    glLoadIdentity();
    glOrthof(0, w, 0, h, -1, 1);
    glMatrixMode(MODELVIEW);
    glLoadIdentity();
    glClearColor(0, 0, 1, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    NO_ERROR();

    // Left half red, from memory of the app with a stride, bottom to top.
    struct { GLfloat x, y; GLubyte color[4]; } corners[] = {
        {0, 0, {255, 0, 0, 255}}, {w / 2, 0, {255, 0, 0, 255}}, {0, h, {255, 0, 0, 255}}, {w / 2, h, {255, 0, 0, 255}}};
    glEnableClientState(VERTEX_ARRAY);
    glEnableClientState(COLOR_ARRAY);
    glVertexPointer(2, GL_FLOAT, sizeof(corners[0]), &corners[0].x);
    glColorPointer(4, GL_UNSIGNED_BYTE, sizeof(corners[0]), corners[0].color);
    void *pointer = NULL;
    glGetPointerv(0x8090, &pointer);
    CHECK(pointer == corners[0].color);
    glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    glDisableClientState(COLOR_ARRAY);
    NO_ERROR();
    CHECK(eglSwapBuffers(d, surface) && at(window, 2, 2) == RED && at(window, w - 2, 2) == BLUE);

    // Indexed, textured and moved to the right half. The unit of the app stays.
    GLuint texture, names[2];
    unsigned int texel = GREEN;
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexParameterf(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &texel);
    glEnable(GL_TEXTURE_2D);
    GLfloat coordinates[] = {0, 0, 1, 0, 0, 1, 1, 1};
    GLushort order[] = {0, 1, 2, 2, 1, 3};
    glEnableClientState(TEXCOORD_ARRAY);
    glTexCoordPointer(2, GL_FLOAT, 0, coordinates);
    glClientActiveTexture(GL_TEXTURE1);
    glColor4f(1, 1, 1, 1);
    glPushMatrix();
    glTranslatef(w / 2, 0, 0);
    GLfloat matrix[16] = {0};
    GLfixed fixed[16] = {0};
    glGetFloatv(MODELVIEW_MATRIX, matrix);
    glGetFixedv(MODELVIEW_MATRIX, fixed);
    CHECK(matrix[0] == 1 && matrix[12] == w / 2 && fixed[0] == 65536 && fixed[12] == w / 2 * 65536);
    glClear(GL_COLOR_BUFFER_BIT);
    glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, order);
    glPopMatrix();
    GLint unit = 0;
    glGetIntegerv(CLIENT_TEXTURE, &unit);
    CHECK(unit == GL_TEXTURE1);
    glClientActiveTexture(GL_TEXTURE0);
    glDisableClientState(TEXCOORD_ARRAY);
    glDisable(GL_TEXTURE_2D);
    NO_ERROR();
    CHECK(eglSwapBuffers(d, surface) && at(window, 2, 2) == BLUE && at(window, w - 2, 2) == GREEN);

    // The same corners in buffers, after eight bytes that are not a corner.
    glGenBuffers(2, names);
    glBindBuffer(GL_ARRAY_BUFFER, names[0]);
    glBufferData(GL_ARRAY_BUFFER, 8 + sizeof(corners), NULL, GL_STATIC_DRAW);
    glBufferSubData(GL_ARRAY_BUFFER, 8, sizeof(corners), corners);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, names[1]);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, sizeof(order), order, GL_STATIC_DRAW);
    glVertexPointer(2, GL_FLOAT, sizeof(corners[0]), (void *)8);
    glGetPointerv(0x808E, &pointer);
    CHECK(pointer == (void *)8);
    glColor4f(0, 1, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, NULL);
    NO_ERROR();
    CHECK(eglSwapBuffers(d, surface) && at(window, 2, 2) == GREEN && at(window, w - 2, 2) == BLUE);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);

    // Parameters with more than one value, in both directions.
    GLfloat position[] = {1, 2, 3, 1}, found[5] = {0, 0, 0, 0, 9}, plane[] = {0, 1, 0, -2};
    glLightfv(LIGHT0, LIGHT_POSITION, position);
    glGetLightfv(LIGHT0, LIGHT_POSITION, found);
    CHECK(!memcmp(found, position, sizeof(position)) && found[4] == 9);
    glClipPlanef(0x3000, plane);
    glGetClipPlanef(0x3000, found);
    CHECK(!memcmp(found, plane, sizeof(plane)) && found[4] == 9);
    glMaterialfv(0x0408, 0x1602, position);
    glGetMaterialfv(FRONT, 0x1201, found);
    CHECK(!memcmp(found, position, sizeof(position)) && found[4] == 9);
    glShadeModel(0x1D00);
    glFogf(0x0B62, 0.5f);
    NO_ERROR();
    // Refused by name, and more units than there are arrays.
    glMatrixMode(0x1234);
    CHECK(glGetError() == GL_INVALID_ENUM);
    glLightfv(LIGHT0, 0x1234, position);
    CHECK(glGetError() == GL_INVALID_ENUM);
    glClientActiveTexture(GL_TEXTURE0 + ARRAY_UNITS);
    CHECK(glGetError() == GL_INVALID_ENUM);
    CHECK(glGetError() == GL_NO_ERROR);
    CHECK(eglMakeCurrent(d, NULL, NULL, NULL) && eglDestroyContext(d, c));
}

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}
static int ascending(const void *a, const void *b) { double x = *(double *)a - *(double *)b; return (x > 0) - (x < 0); }
static void measure(EGLSurface surface, int frames) {
    double *times = malloc(frames * sizeof(double)), begin = now();
    GLint value;
    for (int i = 0; i < 1000; ++i) glGetIntegerv(GL_MAX_TEXTURE_SIZE, &value);
    double query = now() - begin;
    for (int i = 0; i < frames; ++i) {
        glClearColor(i % 7 / 7.f, 0, 0, 1);
        glClear(GL_COLOR_BUFFER_BIT);
        begin = now();
        CHECK(eglSwapBuffers(d, surface));
        times[i] = now() - begin;
    }
    qsort(times, frames, sizeof(double), ascending);
    printf("swap ms p50=%.2f p95=%.2f p99=%.2f, query us=%.1f\n", times[frames / 2], times[frames * 95 / 100],
           times[frames * 99 / 100], query);
    free(times);
}

// usage: gles_stream PROVIDER LIBRARIES [frames]
// A frame of another producer, sampled as TextureView and PixelCopy do. The
// 2D texture of the same unit is another one and stays bound.
// What GL writes to a texture that is an Android buffer returns to the buffer.
static void check_stored(void) {
    typedef void (*target_call)(GLenum, void *);
    PFNEGLCREATEIMAGEKHRPROC create = (PFNEGLCREATEIMAGEKHRPROC)eglGetProcAddress("eglCreateImageKHR");
    PFNEGLDESTROYIMAGEKHRPROC destroy = (PFNEGLDESTROYIMAGEKHRPROC)eglGetProcAddress("eglDestroyImageKHR");
    target_call aim = (target_call)eglGetProcAddress("glEGLImageTargetTexture2DOES");
    PFNEGLCREATESYNCKHRPROC fence = (PFNEGLCREATESYNCKHRPROC)eglGetProcAddress("eglCreateSyncKHR");
    PFNEGLCLIENTWAITSYNCKHRPROC wait = (PFNEGLCLIENTWAITSYNCKHRPROC)eglGetProcAddress("eglClientWaitSyncKHR");
    PFNEGLDESTROYSYNCKHRPROC forget = (PFNEGLDESTROYSYNCKHRPROC)eglGetProcAddress("eglDestroySyncKHR");
    CHECK(fence && wait && forget && strstr(eglQueryString(d, EGL_EXTENSIONS), "EGL_KHR_fence_sync"));
    CHECK(!fence(d, 0x1234, NULL) && eglGetError() == EGL_BAD_ATTRIBUTE);
    CHECK(!wait(d, EGL_NO_SYNC_KHR, 0, 0) && eglGetError() == EGL_BAD_PARAMETER);
    unsigned int pixels[6] = {RED, GREEN, 0xeeeeeeee, RED, GREEN, 0xeeeeeeee}, blue = BLUE, found = 0;
    unsigned short small[8] = {0xf800, 0x07e0, 0x1234, 0x1234, 0xf800, 0x07e0, 0x1234, 0x1234}, one = 0x3a5b;
    AHardwareBuffer buffers[] = {
        {.width = 2, .height = 2, .stride = 3, .format = 1, .bytes = (unsigned char *)pixels},
        {.width = 2, .height = 2, .stride = 4, .format = 4, .bytes = (unsigned char *)small}};
    GLuint names[2], framebuffer;
    GLint was = 0;
    GLfloat clear[4];
    glGetFloatv(GL_COLOR_CLEAR_VALUE, clear);
    glGenTextures(2, names);
    glGenFramebuffers(1, &framebuffer);
    glGetIntegerv(GL_FRAMEBUFFER_BINDING, &was);
    for (int i = 0; i < 2; ++i) {
        EGLImageKHR image = create(d, EGL_NO_CONTEXT, EGL_NATIVE_BUFFER_ANDROID, as_buffer(&buffers[i]), NULL);
        glBindTexture(GL_TEXTURE_2D, names[i]);
        aim(GL_TEXTURE_2D, image);
        CHECK(destroy(d, image) && buffers[i].references == 1); // the texture keeps it
        glPixelStorei(GL_UNPACK_ALIGNMENT, 2);
        if (i) glTexSubImage2D(GL_TEXTURE_2D, 0, 1, 1, 1, 1, GL_RGB, GL_UNSIGNED_SHORT_5_6_5, &one);
        else glTexSubImage2D(GL_TEXTURE_2D, 0, 1, 1, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &blue);
        glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
        NO_ERROR();
    }
    EGLSyncKHR sync = fence(d, EGL_SYNC_FENCE_KHR, NULL);
    CHECK(sync && wait(d, sync, 0, EGL_FOREVER_KHR) == EGL_CONDITION_SATISFIED_KHR && forget(d, sync));
    CHECK(pixels[0] == RED && pixels[1] == GREEN && pixels[3] == RED && pixels[4] == BLUE && pixels[5] == 0xeeeeeeee);
    CHECK(small[0] == 0xf800 && small[1] == 0x07e0 && small[4] == 0xf800 && small[5] == one && small[6] == 0x1234);
    // Drawn, and stored by the flush alone.
    glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, names[0], 0);
    CHECK(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
    glClearColor(0, 1, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    glFlush();
    CHECK(pixels[0] == GREEN && pixels[4] == GREEN && pixels[2] == 0xeeeeeeee);
    glReadPixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &found);
    CHECK(found == GREEN);
    glClearColor(1, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    glBindFramebuffer(GL_FRAMEBUFFER, was);
    glDeleteFramebuffers(1, &framebuffer);
    glDeleteTextures(2, names); // the last chance to store
    CHECK(pixels[0] == RED && pixels[4] == RED && !buffers[0].references && !buffers[1].references);
    glClearColor(clear[0], clear[1], clear[2], clear[3]);
    NO_ERROR();
}

static void check_external(EGLSurface surface, ANativeWindow *window, int version) {
    typedef void (*target_call)(GLenum, void *);
    PFNEGLCREATEIMAGEKHRPROC create = (PFNEGLCREATEIMAGEKHRPROC)eglGetProcAddress("eglCreateImageKHR");
    PFNEGLDESTROYIMAGEKHRPROC destroy = (PFNEGLDESTROYIMAGEKHRPROC)eglGetProcAddress("eglDestroyImageKHR");
    target_call aim = (target_call)eglGetProcAddress("glEGLImageTargetTexture2DOES");
    CHECK(create && destroy && aim && strstr(eglQueryString(d, EGL_EXTENSIONS), "EGL_ANDROID_image_native_buffer"));
    unsigned int pixels[6] = {RED, GREEN, 0xeeeeeeee, RED, GREEN, 0xeeeeeeee}, blue = BLUE;
    AHardwareBuffer buffer = {.width = 2, .height = 2, .stride = 3, .format = 1, .bytes = (unsigned char *)pixels};
    CHECK(!create(d, EGL_NO_CONTEXT, 0x30B1, as_buffer(&buffer), NULL) && eglGetError() == EGL_BAD_PARAMETER);
    CHECK(!create(d, eglGetCurrentContext(), EGL_NATIVE_BUFFER_ANDROID, as_buffer(&buffer), NULL));
    CHECK(eglGetError() == EGL_BAD_CONTEXT);
    EGLImageKHR image = create(d, EGL_NO_CONTEXT, EGL_NATIVE_BUFFER_ANDROID, as_buffer(&buffer), NULL);
    CHECK(image && buffer.references == 1);

    GLuint names[2];
    GLint found = 0;
    glGenTextures(2, names);
    glActiveTexture(GL_TEXTURE1);
    aim(TEXTURE_EXTERNAL, image);
    CHECK(glGetError() == GL_INVALID_OPERATION); // nothing is bound
    glBindTexture(GL_TEXTURE_2D, names[0]);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &blue);
    glBindTexture(TEXTURE_EXTERNAL, names[1]);
    glTexParameteri(TEXTURE_EXTERNAL, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 8);
    aim(TEXTURE_EXTERNAL, image);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
    glGetIntegerv(TEXTURE_BINDING_EXTERNAL, &found);
    CHECK(found == (GLint)names[1]);
    glGetIntegerv(GL_TEXTURE_BINDING_2D, &found);
    CHECK(found == (GLint)names[0]);
    NO_ERROR();

    static const char *vertex[] = {
        "attribute vec2 position; varying vec2 uv;\nvoid main() { uv = position * .5 + .5; gl_Position = vec4(position, 0, 1); }",
        "#version 300 es\nin vec2 position; out vec2 uv;\nvoid main() { uv = position * .5 + .5; gl_Position = vec4(position, 0, 1); }"};
    static const char *fragment[2][2] = {
        {"#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 uv;\n"
         "uniform samplerExternalOES frame;\nvec4 look(samplerExternalOES s) { return texture2D(s, uv); }\n"
         "void main() { gl_FragColor = look(frame); }",
         "precision mediump float; varying vec2 uv; uniform sampler2D frame;\nvoid main() { gl_FragColor = texture2D(frame, uv); }"},
        {"#version 300 es\n  #  extension GL_OES_EGL_image_external_essl3 : enable\nprecision mediump float; in vec2 uv; out vec4 color;\n"
         "uniform mediump samplerExternalOES frame;\nvoid main() { color = texture(frame, uv); }",
         "#version 300 es\nprecision mediump float; in vec2 uv; out vec4 color; uniform sampler2D frame;\n"
         "void main() { color = texture(frame, uv); }"}};
    const float quad[] = {-1, -1, 1, -1, -1, 1, 1, 1};
    GLuint programs[2];
    glBindBuffer(GL_ARRAY_BUFFER, 0);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 8, quad);
    glEnableVertexAttribArray(0);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glViewport(0, 0, window->width, window->height);
    for (int i = 0; i < 2; ++i) {
        programs[i] = program(vertex[version - 2], fragment[version - 2][i]);
        glUseProgram(programs[i]);
        glUniform1i(glGetUniformLocation(programs[i], "frame"), 1);
    }
    int right = window->width - 2;
    // External, then the 2D texture without binding it again, then a new frame.
    for (int step = 0; step < 3; ++step) {
        if (step == 2) {
            pixels[0] = pixels[3] = 0x00ff0000; // no alpha in an opaque buffer
            buffer.format = 2;
            aim(TEXTURE_EXTERNAL, image);
        }
        glUseProgram(programs[step == 1]);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
        NO_ERROR();
        CHECK(eglSwapBuffers(d, surface));
        CHECK(at(window, 1, 1) == (step ? BLUE : RED) && at(window, right, 1) == (step == 1 ? BLUE : GREEN));
    }
    CHECK(destroy(d, image) && !buffer.references);
    glDeleteTextures(2, names);
    glGetIntegerv(TEXTURE_BINDING_EXTERNAL, &found);
    CHECK(!found);
    glActiveTexture(GL_TEXTURE0);
    NO_ERROR();
}

int main(int argc, char **argv) {
    CHECK(argc >= 3);
    start(argv[1], argv[2]);
    open_display();
    check_configurations();
    check_opaque();
    int frames = argc > 3 ? atoi(argv[3]) : 0;
    ANativeWindow window = {.width = frames ? 1080 : 40, .height = frames ? 2400 : 30};
    EGLContext c = context(3, EGL_NO_CONTEXT);
    EGLSurface s = eglCreateWindowSurface(d, config, &window, NULL);
    CHECK(s && window.references == 1 && eglMakeCurrent(d, s, s, c));
    if (frames) {
        measure(s, frames);
        return 0;
    }
    check_drawing(&window);
    check_refusals();
    // The next frame has the new size of the window.
    window.width = 64;
    window.height = 20;
    glClearColor(0, 0, 1, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(eglSwapBuffers(d, s));
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(eglSwapBuffers(d, s) && at(&window, 63, 19) == BLUE && at(&window, 0, 0) == BLUE);

    check_layers(s, &window);
    check_stencil(s, &window);
    check_external(s, &window, 3);
    check_stored();
    glClear(GL_COLOR_BUFFER_BIT);
    pthread_t thread;
    void *texture;
    CHECK(!pthread_create(&thread, NULL, upload_thread, c) && !pthread_join(thread, &texture));
    GLuint framebuffer;
    unsigned int pixel = 0;
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, *(GLuint *)texture, 0);
    CHECK(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
    glReadPixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &pixel);
    CHECK(pixel == GREEN);
    // A swap shows the window surface even with another framebuffer bound.
    CHECK(eglSwapBuffers(d, s) && at(&window, 5, 5) == BLUE);
    GLint still = 0;
    glGetIntegerv(GL_FRAMEBUFFER_BINDING, &still);
    CHECK(still == (GLint)framebuffer);
    NO_ERROR();

    // ES 2 stays ES 2.
    EGLContext old = context(2, EGL_NO_CONTEXT);
    CHECK(eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, old));
    CHECK(strstr((char *)glGetString(GL_VERSION), "OpenGL ES 2.0"));
    // Its frames reach the window too, with its own framebuffer still bound.
    CHECK(eglMakeCurrent(d, s, s, old));
    glClearColor(0, 1, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, framebuffer);
    CHECK(eglSwapBuffers(d, s) && at(&window, 5, 5) == GREEN);
    glGetIntegerv(GL_FRAMEBUFFER_BINDING, &still);
    CHECK(still == (GLint)framebuffer);
    NO_ERROR();
    check_external(s, &window, 2);
    check_stored();
    check_fixed_function(s, &window);
    CHECK(eglMakeCurrent(d, s, s, c));
    // A context of ES 3 has no matrices.
    glMatrixMode(0x1700);
    CHECK(glGetError() == GL_INVALID_OPERATION);

    // A full SURFACE_LIMIT square frame plus its status word fits in REPLY_LIMIT.
    ANativeWindow max_window = {.width = SURFACE_LIMIT, .height = SURFACE_LIMIT};
    EGLSurface max_surface = eglCreateWindowSurface(d, config, &max_window, NULL);
    CHECK(max_surface && eglMakeCurrent(d, max_surface, max_surface, c));
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glDisable(GL_SCISSOR_TEST);
    glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_TRUE);
    glClearColor(0, 0, 1, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(eglSwapBuffers(d, max_surface));
    CHECK(at(&max_window, 0, 0) == BLUE);
    CHECK(at(&max_window, SURFACE_LIMIT - 1, SURFACE_LIMIT - 1) == BLUE);
    free(max_window.buffer.bytes);
    max_window.buffer.bytes = NULL;
    CHECK(eglMakeCurrent(d, s, s, c) && eglDestroySurface(d, max_surface));

    // Provider killed: the frame fails, errors end and nothing crashes.
    kill(provider, SIGKILL);
    CHECK(finish() == 128 + SIGKILL);
    int queued = window.queued;
    glClear(GL_COLOR_BUFFER_BIT);
    CHECK(!eglSwapBuffers(d, s) && eglGetError() == EGL_CONTEXT_LOST);
    CHECK(window.queued == queued);
    CHECK(glGetError() == CONTEXT_LOST && glGetError() == GL_NO_ERROR);
    CHECK(eglMakeCurrent(d, NULL, NULL, NULL) && eglDestroySurface(d, s) && eglDestroyContext(d, c));
    CHECK(window.references == 0);
    CHECK(!eglGetDisplay(EGL_DEFAULT_DISPLAY));
    puts("gles stream: ok");
    return 0;
}
