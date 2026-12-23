// Stable-C Android 15 r1 mapper for single-plane shared CPU buffers.
// Handle words describe layout only. Binder must authenticate the allocation
// and the recipient independently. A numeric id never grants access.
#include <stddef.h>
#include <IMapper.h>
#include <sys/ioctl.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

namespace {
constexpr auto ok = AIMAPPER_ERROR_NONE;
constexpr auto bad = AIMAPPER_ERROR_BAD_BUFFER;
constexpr auto invalid = AIMAPPER_ERROR_BAD_VALUE;
constexpr auto unavailable = AIMAPPER_ERROR_UNSUPPORTED;
constexpr auto exhausted = AIMAPPER_ERROR_NO_RESOURCES;
constexpr char standard[] = "android.hardware.graphics.common.StandardMetadataType";
constexpr int RGB_565 = 4;
enum Word { FD, WIDTH, HEIGHT, STRIDE, FORMAT, USAGE, ID_LO, ID_HI, WORDS };

// All imports own a duplicate. Only the public prefix travels over Binder.
// Serialize list membership, lock counts and the last unmap. No fence waits
// or callbacks while holding the mutex. The first lock maps the pixels and
// the mapping lives until freeBuffer: mapping again for each frame would
// fault every page of it back in.
int pixel(const int *w) { return w[FORMAT] == RGB_565 ? 2 : 4; }

struct Import {
    native_handle_t handle;
    int words[WORDS];
    size_t size;
    void *mapping;
    bool writable;
    unsigned readers;
    bool writer;
    Import *next;
};
static_assert(offsetof(Import, words) == sizeof(native_handle_t));
pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;
struct Guard {
    Guard() { pthread_mutex_lock(&mutex); }
    ~Guard() { pthread_mutex_unlock(&mutex); }
};
Import *head;
Import *lookup(buffer_handle_t h) {
    for (Import *i = head; i; i = i->next)
        if (&i->handle == h) return i;
    return nullptr;
}

AIMapper_Error acquire(buffer_handle_t raw, buffer_handle_t *out) {
    *out = nullptr;
    if (raw->version != sizeof(native_handle_t) || raw->numFds != 1 ||
        raw->numInts != WORDS - 1) return bad;
    int w[WORDS];
    memcpy(w, raw->data, sizeof w);
    if (w[WIDTH] <= 0 || w[HEIGHT] <= 0 || w[STRIDE] < w[WIDTH] ||
        w[STRIDE] > 16384 || w[HEIGHT] > 16384 ||
        (w[FORMAT] != 1 && w[FORMAT] != 2 && w[FORMAT] != RGB_565) ||
        !w[USAGE] || (w[USAGE] & ~0xb33) || !(w[ID_LO] | w[ID_HI])) return bad;
    size_t size = size_t(w[STRIDE]) * w[HEIGHT] * pixel(w);
    int fd = dup(w[FD]);
    if (fd < 0) return bad;
    if (ioctl(fd, _IO('w', 4), 0) != static_cast<int>(size)) {
        close(fd);
        return bad;
    }
    auto *i = static_cast<Import *>(calloc(1, sizeof(Import)));
    if (!i) {
        close(fd);
        return exhausted;
    }
    i->handle = {sizeof(native_handle_t), 1, WORDS - 1, {}};
    memcpy(i->words, w, sizeof w);
    i->words[FD] = fd;
    i->size = size;
    Guard guard;
    i->next = head;
    head = i;
    *out = &i->handle;
    return ok;
}

AIMapper_Error release(buffer_handle_t h) {
    Guard guard;
    for (Import **p = &head; *p; p = &(*p)->next) {
        Import *i = *p;
        if (&i->handle != h) continue;
        if (i->writer || i->readers) return bad;
        if (i->mapping && munmap(i->mapping, i->size)) return exhausted;
        *p = i->next;
        close(i->words[FD]);
        free(i);
        return ok;
    }
    return bad;
}

AIMapper_Error lock(buffer_handle_t h, uint64_t usage, ARect r, int fence, void **out) {
    *out = nullptr;
    if (fence >= 0) {
        close(fence);
        return unavailable;
    }
    unsigned read = usage & 15, write = (usage >> 4) & 15;
    if (fence != -1 || !usage || usage > 0x33 || read == 1 || read > 3 || write == 1)
        return invalid;
    Guard guard;
    Import *i = lookup(h);
    if (!i) return bad;
    if ((r.left || r.right || r.top || r.bottom) &&
        (r.left < 0 || r.top < 0 || r.left >= r.right || r.top >= r.bottom ||
         r.right > i->words[WIDTH] || r.bottom > i->words[HEIGHT])) return invalid;
    if (i->writer || (write && i->readers) || i->readers == UINT32_MAX) return exhausted;
    // Only a buffer nobody holds can gain write access: readers were refused.
    if (i->mapping && write && !i->writable) {
        if (munmap(i->mapping, i->size)) return exhausted;
        i->mapping = nullptr;
    }
    if (!i->mapping) {
        void *base = mmap(nullptr, i->size, PROT_READ | (write ? PROT_WRITE : 0),
                          MAP_SHARED, i->words[FD], 0);
        if (base == MAP_FAILED) return exhausted;
        i->mapping = base;
        i->writable = write;
    }
    if (write) i->writer = true;
    else ++i->readers;
    *out = i->mapping;
    return ok;
}

AIMapper_Error unlock(buffer_handle_t h, int *fence) {
    Guard guard;
    Import *i = lookup(h);
    if (!i || !(i->writer || i->readers)) return bad;
    if (i->writer) i->writer = false;
    else --i->readers;
    *fence = -1; // synchronous CPU writes to coherent shared pages
    return ok;
}

// StandardMetadataType.aidl and IMapperMetadataTypes.h, android-15.0.0_r1.
// Encoded as int64 name length, bytes, int64 type and a little-endian scalar.
#define FIELD(n) {{standard, n}, nullptr, true, false, {}}
constexpr AIMapper_MetadataTypeDescription descriptions[] = {
    FIELD(1), FIELD(3), FIELD(4), FIELD(5), FIELD(6), FIELD(7),
    FIELD(8), FIELD(9), FIELD(10), FIELD(11), FIELD(15), FIELD(23)
};
#undef FIELD

// MetadataWriter: counts everything and writes only what fits.
struct Writer {
    uint8_t *out;
    size_t capacity, size;
    void bytes(const void *p, size_t n) {
        if (out && size + n <= capacity) memcpy(out + size, p, n);
        size += n;
    }
    void word(int64_t v) { bytes(&v, sizeof v); }
    void type(const char *name, int64_t value) {
        const size_t n = strlen(name);
        word(n);
        bytes(name, n);
        word(value);
    }
};

// One plane of 8-bit channels in RGBA byte order. AHardwareBuffer_lock reads
// it to answer bytes per pixel and per stride.
void plane(Writer &o, const int *w, size_t size) {
    constexpr char channel[] = "android.hardware.graphics.common.PlaneLayoutComponentType";
    constexpr int64_t rgba[] = {1 << 10, 1 << 11, 1 << 12, 1 << 30};
    const int channels = w[FORMAT] == 1 ? 4 : 3; // RGBX has no alpha component
    o.word(1);
    o.word(channels);
    constexpr int packed[][2] = {{11, 5}, {5, 6}, {0, 5}};
    const bool small = w[FORMAT] == RGB_565;
    for (int c = 0; c < channels; ++c) {
        o.type(channel, rgba[c]);
        o.word(small ? packed[c][0] : c * 8);
        o.word(small ? packed[c][1] : 8);
    }
    // Offset, sample bits, stride, width, height, size and subsampling.
    const int64_t layout[] = {0, pixel(w) * 8, int64_t(w[STRIDE]) * pixel(w), w[WIDTH], w[HEIGHT], int64_t(size), 1, 1};
    o.bytes(layout, sizeof layout);
}

int32_t metadata(buffer_handle_t h, int64_t type, void *out, size_t capacity) {
    Guard guard;
    auto *i = lookup(h);
    if (!i) return -bad;
    const int *w = i->words;
    uint64_t value = 0;
    size_t bytes = 8;
    switch (type) {
        case 1: value = uint32_t(w[ID_LO]) | (uint64_t(uint32_t(w[ID_HI])) << 32); break;
        case 3: value = w[WIDTH]; break;
        case 4: value = w[HEIGHT]; break;
        case 5: value = 1; break;
        case 6: value = w[FORMAT]; bytes = 4; break;
        case 7: // DRM_FORMAT_ABGR8888 / XBGR8888 / RGB565, little-endian RGBA / RGBX / 565.
            value = w[FORMAT] == 1 ? 0x34324241 : w[FORMAT] == RGB_565 ? 0x36314752 : 0x34324258;
            bytes = 4;
            break;
        case 8: value = 0; break; // linear
        case 9: value = w[USAGE]; break;
        case 10: value = i->size; break;
        case 11: value = 0; break; // protected usage rejected at import
        case 15: bytes = 0; break;
        case 23: value = w[STRIDE]; bytes = 4; break;
        default: return -unavailable;
    }
    Writer o{static_cast<uint8_t *>(out), capacity, 0};
    o.type(standard, type);
    if (type == 15) plane(o, w, i->size);
    else o.bytes(&value, bytes);
    return o.size;
}

AIMapper_Error coherent(buffer_handle_t h) {
    Guard guard;
    auto *i = lookup(h);
    if (!i || !i->mapping) return bad;
    // The CPU producer and consumer share one coherent mapping.
    __atomic_thread_fence(__ATOMIC_SEQ_CST);
    return ok;
}

AIMapper api = {AIMAPPER_VERSION_5, {
    .importBuffer = acquire,
    .freeBuffer = release,
    .getTransportSize = [](buffer_handle_t h, uint32_t *fds, uint32_t *ints) {
        Guard guard;
        if (!lookup(h)) return bad;
        *fds = 1;
        *ints = WORDS - 1;
        return ok;
    },
    .lock = lock,
    .unlock = unlock,
    .flushLockedBuffer = coherent,
    .rereadLockedBuffer = coherent,
    .getMetadata = [](buffer_handle_t h, AIMapper_MetadataType t, void *out, size_t size) {
        return strcmp(t.name, standard) ? -unavailable : metadata(h, t.value, out, size);
    },
    .getStandardMetadata = metadata,
    .setMetadata = [](buffer_handle_t, AIMapper_MetadataType, const void *, size_t) { return unavailable; },
    .setStandardMetadata = [](buffer_handle_t, int64_t, const void *, size_t) { return unavailable; },
    .listSupportedMetadataTypes = [](const AIMapper_MetadataTypeDescription **out, size_t *count) {
        *out = descriptions;
        *count = sizeof(descriptions) / sizeof(*descriptions);
        return ok;
    },
    .dumpBuffer = [](buffer_handle_t, AIMapper_DumpBufferCallback, void *) { return unavailable; },
    .dumpAllBuffers = [](AIMapper_BeginDumpBufferCallback, AIMapper_DumpBufferCallback, void *) {
        return unavailable;
    },
    .getReservedRegion = [](buffer_handle_t, void **, uint64_t *) { return unavailable; }
}};
} // namespace

extern "C" uint32_t ANDROID_HAL_MAPPER_VERSION = AIMAPPER_VERSION_5;
extern "C" AIMapper_Error AIMapper_loadIMapper(AIMapper **out) {
    *out = &api;
    return AIMAPPER_ERROR_NONE;
}
