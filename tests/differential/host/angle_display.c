// Independent macOS provider check. No Android client or presentation.
// ANGLE platform constants from android-15.0.0_r1 include/EGL/eglext_angle.h.
#include <EGL/egl.h>
#include "../../fixtures/egl_probe/profile.h"
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <dlfcn.h>
#include <errno.h>
#include <stdio.h>
#include <unistd.h>
#include <stdlib.h>
#include <signal.h>
#include <string.h>

#define LOAD(lib, name) __typeof__(&name) p_##name = dlsym(lib, #name); if (!p_##name) return 2
// A worker may die after requesting a display and before reading the
// response. Distinguish withdrawal from a malformed request or host error.
static int deliver(int fd, const void *data, size_t length) {
    const unsigned char *bytes = data;
    while (length) {
        ssize_t n = write(fd, bytes, length);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0 && (errno == EPIPE || errno == ECONNRESET)) {
            fprintf(stderr, "ANGLE: client withdrew during response\n");
            return 0;
        }
        if (n <= 0) return -1;
        length -= n;
        bytes += n;
    }
    return 1;
}

int main(int argc, char **argv) {
    int channel = argc == 2 ? atoi(argv[1]) : -1;
    char request = 0;
    if (argc > 1) {
        if (argc != 2 || channel < 3) return 7;
        signal(SIGPIPE, SIG_IGN);
        ssize_t n = read(channel, &request, 1);
        if (!n) return 0;
        if (n != 1 || request != 'D') return 7;
    }
    void *gles = dlopen("./libGLESv2.dylib", RTLD_NOW | RTLD_LOCAL);
    void *egl = dlopen("./libEGL.dylib", RTLD_NOW | RTLD_LOCAL);
    if (!gles || !egl) { fprintf(stderr, "ANGLE: %s\n", dlerror()); return 1; }
    LOAD(egl, eglGetProcAddress);
    LOAD(egl, eglGetError);
    LOAD(egl, eglInitialize);
    LOAD(egl, eglChooseConfig);
    LOAD(egl, eglGetConfigAttrib);
    LOAD(egl, eglCreatePbufferSurface);
    LOAD(egl, eglCreateContext);
    LOAD(egl, eglQueryContext);
    LOAD(gles, glFlush);
    LOAD(gles, glFinish);
    LOAD(egl, eglMakeCurrent);
    LOAD(egl, eglDestroySurface);
    LOAD(egl, eglDestroyContext);
    LOAD(egl, eglTerminate);
    LOAD(egl, eglReleaseThread);
    LOAD(gles, glGetIntegerv);
    LOAD(gles, glGetShaderPrecisionFormat);
    LOAD(gles, glGetString);
    LOAD(gles, glClearColor);
    LOAD(gles, glClear);
    LOAD(gles, glReadPixels);
    LOAD(gles, glGetError);
    PFNEGLGETPLATFORMDISPLAYEXTPROC platform =
        (PFNEGLGETPLATFORMDISPLAYEXTPROC)p_eglGetProcAddress("eglGetPlatformDisplayEXT");
    if (!platform) return 3;
    EGLint options[] = {0x3203, 0x3489, EGL_NONE}; // ANGLE Metal
    EGLDisplay display = platform(0x3202, NULL, options);
    EGLint major, minor;
    if (!display || !p_eglInitialize(display, &major, &minor)) {
        fprintf(stderr, "Metal EGL unavailable: %#x\n", p_eglGetError());
        return 4;
    }
    if (channel >= 0) {
        // One bounded set of objects per worker. No guest addresses or
        // arbitrary GL arguments cross the socketpair.
        EGLConfig configs[4] = {0};
        EGLContext ctx = EGL_NO_CONTEXT;
        EGLSurface pb = EGL_NO_SURFACE;
        int initialized = 0, current = 0, result = 0;
        int selected = -1, sent = 1;
        do {
            char reply = request;
            if (request == 'D') {
                if (platform(0x3202, NULL, options) != display) { result = 7; break; }
                fprintf(stderr, "ANGLE: default Metal display acquired, EGL %d.%d\n", major, minor);
            } else if (request == 'I' && major == 1 && minor >= 4) {
                initialized = 1;
            } else if (!initialized) { result = 7; break; }
            else if (request >= '0' && request <= '3' && !ctx) {
                EGLint attr[19], n = 0;
                int index = request - '0';
                profile_attributes(request, attr);
                if (!p_eglChooseConfig(display, attr, &configs[index], 1, &n)) {
                    result = 7; break;
                }
                if (!n) { configs[index] = NULL; reply = '-'; }
            } else if (request >= '4' && request <= '7' && configs[request-'4']) {
                EGLint values[FIELD_COUNT] = {0};
                for (int i = 0; i < FIELD_COUNT; ++i) {
                    if (!p_eglGetConfigAttrib(display, configs[request-'4'], config_fields[i], &values[i])) {
                        result = 7; break;
                    }
                }
                if (result || (sent = deliver(channel, values, sizeof(values))) <= 0) break;
            } else if (request >= 'a' && request <= 'd' && !ctx && configs[request-'a']) {
                selected = request - 'a';
                // EGL_CONTEXT_OPENGL_BACKWARDS_COMPATIBLE_ANGLE disables automatic upgrades to ES3.
                EGLint attr[] = {EGL_CONTEXT_CLIENT_VERSION, 2, 0x3483, EGL_FALSE, EGL_NONE};
                ctx = p_eglCreateContext(display, configs[selected], EGL_NO_CONTEXT, attr);
                if (!ctx) { result = 7; break; }
            } else if (request == 'p' + selected && ctx && !pb) {
                EGLint attr[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE};
                pb = p_eglCreatePbufferSurface(display, configs[selected], attr);
                if (!pb) { result = 7; break; }
            } else if (request == 'M' && ctx && pb) {
                if (!p_eglMakeCurrent(display, pb, pb, ctx)) { result = 7; break; }
                current = 1;
                const GLenum fields[] = {GL_VENDOR, GL_RENDERER, GL_VERSION, GL_SHADING_LANGUAGE_VERSION};
                char text[4][256] = {{0}};
                for (int i = 0; i < 4; ++i) {
                    const char *value = (const char *)p_glGetString(fields[i]);
                    if (!value || strlen(value) >= sizeof(text[i])) { result = 7; break; }
                    memcpy(text[i], value, strlen(value));
                }
                if (result || (sent = deliver(channel, text, sizeof(text))) <= 0) break;
                struct capabilities caps = {0};
                for (int i = 0; i < LIMIT_COUNT; ++i)
                    p_glGetIntegerv(limits[i], &caps.values[i]);
                for (int i = 0; i < 2; ++i) {
                    for (int j = 0; j < 6; ++j) {
                        GLint *q = caps.precision[i][j];
                        p_glGetShaderPrecisionFormat(i ? GL_FRAGMENT_SHADER : GL_VERTEX_SHADER,
                                                     GL_LOW_FLOAT + j, q, q + 2);
                    }
                }
                if (p_glGetError() != GL_NO_ERROR) { result = 7; break; }
                if ((sent = deliver(channel, &caps, sizeof(caps))) <= 0) break;
                fprintf(stderr, "ANGLE: %s max texture size %d\n", text[2], caps.values[3]);
            } else if (request == 'V' && ctx) {
                EGLint version = 0;
                if (!p_eglQueryContext(display, ctx, EGL_CONTEXT_CLIENT_VERSION, &version) ||
                    version != 2) { result = 7; break; }
            } else if ((request == 'F' || request == 'G') && current) {
                if (request == 'F') p_glFlush();
                else p_glFinish();
                if (p_glGetError() != GL_NO_ERROR) { result = 7; break; }
            } else if (request == 'U' && current) {
                if (!p_eglMakeCurrent(display, NULL, NULL, NULL)) { result = 7; break; }
                current = 0;
            } else if (request == 'S' && pb) {
                if (!p_eglDestroySurface(display, pb)) { result = 7; break; }
                pb = NULL;
            } else if (request == 'X' && ctx) {
                if (!p_eglDestroyContext(display, ctx)) { result = 7; break; }
                ctx = NULL;
            } else { result = 7; break; }
            fprintf(stderr, "ANGLE: %c -> %c\n", request, reply);
            if ((sent = deliver(channel, &reply, 1)) <= 0) break;
        } while (read(channel, &request, 1) == 1);
        if (sent < 0) result = 7;
        if (result) fprintf(stderr, "ANGLE: rejected %#x EGL %#x\n", (unsigned char)request, p_eglGetError());
        if (current && !p_eglMakeCurrent(display, NULL, NULL, NULL)) result = 6;
        if (pb && !p_eglDestroySurface(display, pb)) result = 6;
        if (ctx && !p_eglDestroyContext(display, ctx)) result = 6;
        if (!p_eglTerminate(display) || !p_eglReleaseThread()) result = 6;
        close(channel);
        return result;
    }
    EGLConfig config;
    EGLint count = 0;
    EGLint rgba[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                    EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE};
    EGLint size[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE};
    EGLint version[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
    EGLSurface surface = EGL_NO_SURFACE;
    EGLContext context = EGL_NO_CONTEXT;
    int rc = 5;
    if (!p_eglChooseConfig(display, rgba, &config, 1, &count) || count != 1) goto done;
    surface = p_eglCreatePbufferSurface(display, config, size);
    if (!surface) goto done;
    context = p_eglCreateContext(display, config, EGL_NO_CONTEXT, version);
    if (!context || !p_eglMakeCurrent(display, surface, surface, context)) goto done;
    const char *renderer = (const char *)p_glGetString(GL_RENDERER);
    unsigned char pixel[4] = {0};
    p_glClearColor(1, 0, 1, 1);
    p_glClear(GL_COLOR_BUFFER_BIT);
    p_glReadPixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, pixel);
    printf("EGL %d.%d renderer=%s rgba=%u,%u,%u,%u\n", major, minor,
           renderer ? renderer : "unknown", pixel[0], pixel[1], pixel[2], pixel[3]);
    if (renderer && strstr(renderer, "Metal") && p_glGetError() == GL_NO_ERROR &&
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
