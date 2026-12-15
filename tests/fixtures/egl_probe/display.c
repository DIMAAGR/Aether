// Android 15 r1 egl_display_t::getPlatformDisplay falls back to eglGetDisplay.
// This private provider owns a single offscreen ES2 context. The
// opaque address is guest-local. No native pointer crosses the channel.
#include <EGL/egl.h>
#include <errno.h>
#include <GLES2/gl2.h>
#include "profile.h"
#include <pthread.h>
#include <stddef.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int channel = -1;
static _Thread_local EGLint error = EGL_SUCCESS;

EGLDisplay eglGetDisplay(EGLNativeDisplayType native) {
    if (native != EGL_DEFAULT_DISPLAY) return EGL_NO_DISPLAY;
    pthread_mutex_lock(&lock);
    if (channel < 0) {
        struct sockaddr_un addr = {.sun_family = AF_UNIX, .sun_path = "/dev/socket/aether_egl"};
        int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        if (fd >= 0 && connect(fd, (struct sockaddr *)&addr,
                offsetof(struct sockaddr_un, sun_path) + sizeof("/dev/socket/aether_egl")) == 0) {
            channel = fd;
        } else if (fd >= 0) {
            close(fd);
        }
    }
    char response = 0;
    if (channel >= 0) {
        if (write(channel, "D", 1) != 1 || TEMP_FAILURE_RETRY(read(channel, &response, 1)) != 1
                || response != 'D') {
            close(channel);
            channel = -1;
        }
    }
    EGLDisplay result = channel < 0 ? EGL_NO_DISPLAY : (EGLDisplay)&channel;
    pthread_mutex_unlock(&lock);
    return result;
}

// The host owns every EGL resource. Only single-use, guest-local handles
// and the four bounded driver strings are visible to this test process.
static char configs[4], context, surface;
static _Thread_local GLubyte info[4][256];
static _Thread_local struct capabilities caps;
static _Thread_local EGLint config_values[FIELD_COUNT];
static _Thread_local int current;
static _Thread_local GLenum gl_error;

static int receive_bytes(void *out, size_t left) {
    char *bytes = out;
    while (left) {
        ssize_t n = TEMP_FAILURE_RETRY(read(channel, bytes, left));
        if (n <= 0) return 0;
        left -= n;
        bytes += n;
    }
    return 1;
}

static int command(EGLDisplay display, char op) {
    if (display != (EGLDisplay)&channel) { error = EGL_BAD_DISPLAY; return 0; }
    pthread_mutex_lock(&lock);
    char reply = 0;
    if (channel < 0 || TEMP_FAILURE_RETRY(write(channel, &op, 1)) != 1 ||
        (op >= '4' && op <= '7' && !receive_bytes(config_values, sizeof(config_values))) ||
        (op == 'M' && (!receive_bytes(info, sizeof(info)) || !receive_bytes(&caps, sizeof(caps)))) || !receive_bytes(&reply, 1) ||
        (reply != op && !(op >= '0' && op <= '3' && reply == '-'))) {
        error = EGL_NOT_INITIALIZED;
        if (channel >= 0) close(channel);
        channel = -1;
        reply = 0;
    }
    pthread_mutex_unlock(&lock);
    return reply;
}

EGLBoolean eglInitialize(EGLDisplay display, EGLint *major, EGLint *minor) {
    if (!command(display, 'I')) return EGL_FALSE;
    // Cap the adapter at the pre-1.5 entry points used by this profile.
    if (major) *major = 1;
    if (minor) *minor = 4;
    return EGL_TRUE;
}

const char *eglQueryString(EGLDisplay display, EGLint name) {
    if (display != (EGLDisplay)&channel) { error = EGL_BAD_DISPLAY; return NULL; }
    switch (name) {
        case EGL_VENDOR: return "Aether ANGLE adapter";
        case EGL_VERSION: return "1.4 Aether headless probe";
        case EGL_CLIENT_APIS: return "OpenGL_ES";
        case EGL_EXTENSIONS: return "";
        default: error = EGL_BAD_PARAMETER; return NULL;
    }
}

EGLBoolean eglChooseConfig(EGLDisplay display, const EGLint *attrs, EGLConfig *out,
                           EGLint capacity, EGLint *count) {
    if (!attrs || !out || capacity != 1 || !count) { error = EGL_BAD_PARAMETER; return EGL_FALSE; }
    for (int i = 0; i < 4; ++i) {
        EGLint expected[19];
        int n = profile_attributes('0' + i, expected);
        int j = 0;
        while (j < n && attrs[j] == expected[j]) ++j;
        if (j != n) continue;
        int reply = command(display, '0' + i);
        if (!reply) return EGL_FALSE;
        *count = reply == '-' ? 0 : 1;
        if (*count) *out = (EGLConfig)&configs[i];
        return EGL_TRUE;
    }
    error = EGL_BAD_ATTRIBUTE;
    return EGL_FALSE;
}

EGLBoolean eglGetConfigAttrib(EGLDisplay display, EGLConfig config, EGLint name, EGLint *out) {
    for (int i = 0; i < 4; ++i) {
        if (config != (EGLConfig)&configs[i]) continue;
        for (int j = 0; j < FIELD_COUNT; ++j) {
            if (name == config_fields[j]) {
                if (!command(display, '4' + i)) return EGL_FALSE;
                *out = config_values[j];
                return EGL_TRUE;
            }
        }
        error = EGL_BAD_ATTRIBUTE;
        return EGL_FALSE;
    }
    error = EGL_BAD_CONFIG;
    return EGL_FALSE;
}

EGLContext eglCreateContext(EGLDisplay display, EGLConfig config, EGLContext share,
                            const EGLint *attrs) {
    if (share || !attrs || attrs[0] != EGL_CONTEXT_CLIENT_VERSION ||
        attrs[1] != 2 || attrs[2] != EGL_NONE) { error = EGL_BAD_MATCH; return NULL; }
    for (int i = 0; i < 4; ++i) {
        if (config == (EGLConfig)&configs[i])
            return command(display, 'a' + i) ? (EGLContext)&context : NULL;
    }
    error = EGL_BAD_CONFIG;
    return NULL;
}

EGLSurface eglCreatePbufferSurface(EGLDisplay display, EGLConfig config, const EGLint *attrs) {
    if (!attrs || attrs[0] != EGL_WIDTH || attrs[1] != 1 || attrs[2] != EGL_HEIGHT ||
        attrs[3] != 1 || attrs[4] != EGL_NONE) { error = EGL_BAD_ATTRIBUTE; return NULL; }
    for (int i = 0; i < 4; ++i) {
        if (config == (EGLConfig)&configs[i])
            return command(display, 'p' + i) ? (EGLSurface)&surface : NULL;
    }
    error = EGL_BAD_CONFIG;
    return NULL;
}

EGLBoolean eglMakeCurrent(EGLDisplay display, EGLSurface draw, EGLSurface read, EGLContext ctx) {
    if (!ctx && !draw && !read) {
        if (!command(display, 'U')) return EGL_FALSE;
        current = 0;
        return EGL_TRUE;
    }
    if (ctx != (EGLContext)&context || read != draw || draw != (EGLSurface)&surface) {
        error = EGL_BAD_MATCH;
        return EGL_FALSE;
    }
    if (!command(display, 'M')) return EGL_FALSE;
    current = 1;
    return EGL_TRUE;
}

const GLubyte *glGetString(GLenum name) {
    if (!current) { gl_error = GL_INVALID_OPERATION; return NULL; }
    switch (name) {
        case GL_VENDOR: return info[0];
        case GL_RENDERER: return info[1];
        case GL_VERSION: return info[2];
        case GL_SHADING_LANGUAGE_VERSION: return info[3];
        case GL_EXTENSIONS: return (const GLubyte *)"";
        default: gl_error = GL_INVALID_ENUM; return NULL;
    }
}

void glGetIntegerv(GLenum name, GLint *out) {
    if (!current) { gl_error = GL_INVALID_OPERATION; return; }
    for (int i = 0; i < LIMIT_COUNT; ++i) {
        if (name == limits[i]) { *out = caps.values[i]; return; }
    }
    gl_error = GL_INVALID_ENUM;
}

void glGetShaderPrecisionFormat(GLenum stage, GLenum kind, GLint *range, GLint *precision) {
    if (!current) { gl_error = GL_INVALID_OPERATION; return; }
    if ((stage != GL_VERTEX_SHADER && stage != GL_FRAGMENT_SHADER) ||
        kind < GL_LOW_FLOAT || kind > GL_HIGH_INT) { gl_error = GL_INVALID_ENUM; return; }
    GLint *q = caps.precision[stage == GL_FRAGMENT_SHADER][kind - GL_LOW_FLOAT];
    range[0] = q[0];
    range[1] = q[1];
    *precision = q[2];
}

GLenum glGetError(void) {
    GLenum status = gl_error;
    gl_error = GL_NO_ERROR;
    return status;
}

EGLBoolean eglDestroyContext(EGLDisplay display, EGLContext ctx) {
    if (ctx != (EGLContext)&context) { error = EGL_BAD_CONTEXT; return EGL_FALSE; }
    return command(display, 'X') != 0;
}

EGLBoolean eglDestroySurface(EGLDisplay display, EGLSurface pb) {
    if (pb != (EGLSurface)&surface) { error = EGL_BAD_SURFACE; return EGL_FALSE; }
    return command(display, 'S') != 0;
}

EGLint eglGetError(void) {
    EGLint status = error;
    error = EGL_SUCCESS;
    return status;
}

__eglMustCastToProperFunctionPointerType eglGetProcAddress(const char *name) {
    (void)name;
    return NULL;
}

// The Metal configuration supports native macOS windows. An Android
// ANativeWindow cannot be used with that configuration across the socket.
// libEGL owns connect/disconnect and rolls back on EGL_NO_SURFACE.
EGLSurface eglCreateWindowSurface(EGLDisplay display, EGLConfig config,
                                  EGLNativeWindowType window, const EGLint *attrs) {
    (void)attrs;
    if (display != (EGLDisplay)&channel) error = EGL_BAD_DISPLAY;
    else if (!window) error = EGL_BAD_NATIVE_WINDOW;
    else {
        error = EGL_BAD_CONFIG;
        for (int i = 0; i < 4; ++i) {
            if (config == (EGLConfig)&configs[i]) {
                static const char msg[] = "EGL: Android window incompatible with offscreen Metal profile\n";
                (void)write(STDERR_FILENO, msg, sizeof(msg) - 1);
                error = EGL_BAD_MATCH;
                break;
            }
        }
    }
    return EGL_NO_SURFACE;
}

EGLBoolean eglTerminate(EGLDisplay display) {
    if (display != (EGLDisplay)&channel) { error = EGL_BAD_DISPLAY; return EGL_FALSE; }
    pthread_mutex_lock(&lock);
    if (channel >= 0) close(channel); // EOF releases all remaining objects in the provider.
    channel = -1;
    current = 0;
    pthread_mutex_unlock(&lock);
    return EGL_TRUE;
}

EGLBoolean eglQueryContext(EGLDisplay display, EGLContext ctx, EGLint attribute, EGLint *value) {
    if (ctx != (EGLContext)&context) { error = EGL_BAD_CONTEXT; return EGL_FALSE; }
    if (attribute != EGL_CONTEXT_CLIENT_VERSION) { error = EGL_BAD_ATTRIBUTE; return EGL_FALSE; }
    // V requires a successful query returning exactly ES 2 from this context.
    if (!command(display, 'V')) return EGL_FALSE;
    *value = 2;
    return EGL_TRUE;
}

void glFlush(void) {
    if (!current || !command((EGLDisplay)&channel, 'F')) gl_error = GL_INVALID_OPERATION;
}

void glFinish(void) {
    if (!current || !command((EGLDisplay)&channel, 'G')) gl_error = GL_INVALID_OPERATION;
}
