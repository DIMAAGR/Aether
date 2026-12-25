// Private stream between the Android GLES driver and its ANGLE provider.
// Both ends come from the same build: WIRE_REVISION is checked before any
// other request. No pointer crosses the stream in either direction.
//
// Batch: struct batch, then commands. Command: op, payload bytes, payload
// padded to 4. Only the last command of a batch may have a reply, which is a
// byte count and that many bytes. A malformed batch ends the provider.
#pragma once
#include <stddef.h>
#include <string.h>

enum {
    BATCH_LIMIT = (64 << 20) + 4096, // one texture upload
    REPLY_LIMIT = (64 << 20) + 4, // one SURFACE_LIMIT square RGBA frame or read back, plus status word
    VALUES_LIMIT = 4096, // one state query
    SURFACE_LIMIT = 4096, // pixels on a side
    CONFIG_LIMIT = 64,
};

struct batch {
    unsigned int bytes, context, draw, read;
};

// EGL requests use context 0 in the batch header.
enum {
    OP_HELLO = 1, // revision -> major, minor
    OP_CONFIGS, // -> count, count * CONFIG_FIELDS
    OP_CREATE_CONTEXT, // config or -1, share, client version -> error, id
    OP_CREATE_SURFACE, // config, width, height -> error, id
    OP_MAKE_CURRENT, // context, draw, read -> error, then the strings
    OP_DESTROY_CONTEXT, // id
    OP_DESTROY_SURFACE, // id
    OP_RESIZE_SURFACE, // id, width, height
    OP_SWAP, // surface, width, height -> error, rows from top to bottom
    OP_DRAW_CLIENT, // draw with vertices in guest memory
    OP_READ_BUFFER, // target, offset, length -> ok, bytes
    OP_ARRAY_POINTER, // ES 1: one of the slots below, as glVertexAttribPointer
    OP_IMAGE_TEXTURE, // target, width, height, Android format, rows without padding: the bound texture takes them
    OP_IMAGE_READ, // 2D texture, width, height -> ok, RGBA rows
    OP_CAPABILITIES, // -> bitmask (CAP_IOSURFACE)
    OP_ENABLE_IOSURFACE, // surface, opaque -> status: success, or the surface stays with OP_SWAP
    // surface, width, height, opaque and the name that the dequeued buffer had
    // (token low and high, slot | generation << 16, or zeros) -> status, name.
    // That buffer came back, so nobody reads its slot any more. A status other
    // than success leaves the frame where it was, for OP_SWAP.
    OP_SWAP_IOSURFACE,
    OP_READ_IOSURFACE, // name, width, height -> ok, RGBA rows from top to bottom
};

enum { CAP_IOSURFACE = 1 };
#define AETHER_IOSURFACE_MAGIC 0x494f53465a303421ULL

// Attributes answered without a round trip. Values are EGL names.
static const int config_fields[] = {
    0x3020, 0x3021, 0x3022, 0x3023, 0x3024, 0x3025, 0x3026, 0x3027, 0x3028, 0x3029, 0x302A, 0x302B, 0x302C,
    0x302D, 0x302E, 0x302F, 0x3031, 0x3032, 0x3033, 0x3034, 0x3035, 0x3036, 0x3037, 0x3039, 0x303A, 0x303B,
    0x303C, 0x303D, 0x303E, 0x303F, 0x3040, 0x3042, 0x3142, 0x3339};
enum { CONFIG_FIELDS = sizeof(config_fields) / sizeof(config_fields[0]) };

// OpenGL ES 1.1 has named arrays instead of numbered attributes. Texture
// coordinates have one array per unit.
enum { ARRAY_VERTEX, ARRAY_NORMAL, ARRAY_COLOR, ARRAY_POINT_SIZE, ARRAY_TEXTURE, ARRAY_UNITS = 8,
       ARRAY_SLOTS = ARRAY_TEXTURE + ARRAY_UNITS };

// GL_OES_EGL_image_external. ANGLE on Metal has no such target.
// AHARDWAREBUFFER_FORMAT_R5G6B5_UNORM. Every other image travels as RGBA 8888.
enum { IMAGE_RGBA = 1, IMAGE_565 = 4 };

enum { TEXTURE_EXTERNAL = 0x8D65, TEXTURE_BINDING_EXTERNAL = 0x8D67, TEXTURE_UNITS = 32 };

// Values of a parameter, OpenGL ES 1.1.12 tables 6.9 to 6.16. ANGLE refuses a
// name that is not here before it reads the first one.
static inline size_t values(unsigned int name) {
    switch (name) {
        case 0x1200: case 0x1201: case 0x1202: case 0x1203: // ambient, diffuse, specular, position
        case 0x1600: case 0x1602: case 0x0B53: case 0x0B66: // emission, both, light model, fog color
        case 0x2201: case 0x8B9D: return 4; // environment color, crop rectangle
        case 0x1204: case 0x8129: return 3; // spot direction, point attenuation
        default: return 1;
    }
}

static inline size_t items(long long n) { return n > 0 ? (size_t)n : 0; }
static inline size_t padded(size_t n) { return (n + 3) & ~(size_t)3; }
static inline size_t field(size_t n) { return padded(n); }
