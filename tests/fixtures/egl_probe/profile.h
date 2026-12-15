// Fixed, pointer-free requests for the two HWUI r1 config searches.
// The host rebuilds the complete list locally, including WINDOW_BIT.
static int profile_attributes(int key, EGLint out[19]) {
    if (key < '0' || key > '3') return 0;
    int ten = key >= '2';
    int rgb = ten ? 10 : 8;
    EGLint values[] = {
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_RED_SIZE, rgb,
        EGL_GREEN_SIZE, rgb, EGL_BLUE_SIZE, rgb, EGL_ALPHA_SIZE, ten ? 2 : 8,
        EGL_DEPTH_SIZE, 0, EGL_CONFIG_CAVEAT, EGL_NONE, EGL_STENCIL_SIZE, 8,
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT | ((key & 1) ? EGL_SWAP_BEHAVIOR_PRESERVED_BIT : 0),
        EGL_NONE
    };
    int n = 0;
    for (int i = 0; i < 19; ++i) {
        if (!ten || (i != 12 && i != 13)) out[n++] = values[i];
    }
    return n;
}

// Fixed ES2 queries consumed by Android 15 r1 GrGLCaps. Both endpoints
// are little-endian ARM64. This message contains no pointers or padding.
#include <GLES2/gl2.h>
static const GLenum limits[] = {
    GL_MAX_FRAGMENT_UNIFORM_VECTORS, GL_MAX_VERTEX_ATTRIBS, GL_MAX_TEXTURE_IMAGE_UNITS,
    GL_MAX_TEXTURE_SIZE, GL_MAX_RENDERBUFFER_SIZE, GL_MAX_VERTEX_UNIFORM_VECTORS,
    GL_MAX_COMBINED_TEXTURE_IMAGE_UNITS, GL_MAX_VARYING_VECTORS
};
enum { LIMIT_COUNT = sizeof(limits) / sizeof(limits[0]) };
struct capabilities {
    GLint values[LIMIT_COUNT];
    GLint precision[2][6][3];
};
_Static_assert(sizeof(struct capabilities) == 176, "ES2 capability layout");

static const EGLint config_fields[] = {
    0x3339, // EGL_COLOR_COMPONENT_TYPE_EXT
    EGL_RED_SIZE, EGL_GREEN_SIZE, EGL_BLUE_SIZE, EGL_ALPHA_SIZE,
    EGL_DEPTH_SIZE, EGL_STENCIL_SIZE, EGL_SURFACE_TYPE, EGL_RENDERABLE_TYPE
};
enum { FIELD_COUNT = sizeof(config_fields) / sizeof(config_fields[0]) };
