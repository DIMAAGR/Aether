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
    BATCH_LIMIT = 64 << 20, // one texture upload
    REPLY_LIMIT = 64 << 20, // one frame or read back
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
    OP_CHOOSE, // attribute pairs -> error, count, indices
    OP_CREATE_CONTEXT, // config or -1, share, client version -> error, id
    OP_CREATE_SURFACE, // config, width, height -> error, id
    OP_MAKE_CURRENT, // context, draw, read -> error, then the strings
    OP_DESTROY_CONTEXT, // id
    OP_DESTROY_SURFACE, // id
    OP_RESIZE_SURFACE, // id, width, height
    OP_SWAP, // surface, width, height -> error, rows from top to bottom
    OP_DRAW_CLIENT, // draw with vertices in guest memory
    OP_READ_BUFFER, // target, offset, length -> ok, bytes
};

// Attributes answered without a round trip. Values are EGL names.
static const int config_fields[] = {
    0x3020, 0x3021, 0x3022, 0x3023, 0x3024, 0x3025, 0x3026, 0x3027, 0x3028, 0x3029, 0x302A, 0x302B, 0x302C,
    0x302D, 0x302E, 0x302F, 0x3031, 0x3032, 0x3033, 0x3034, 0x3035, 0x3036, 0x3037, 0x3039, 0x303A, 0x303B,
    0x303C, 0x303D, 0x303E, 0x303F, 0x3040, 0x3042, 0x3142, 0x3339};
enum { CONFIG_FIELDS = sizeof(config_fields) / sizeof(config_fields[0]) };

static inline size_t items(long long n) { return n > 0 ? (size_t)n : 0; }
static inline size_t padded(size_t n) { return (n + 3) & ~(size_t)3; }
static inline size_t field(size_t n) { return padded(n); }
