// The part of the Android window interface used by the GLES driver, in host
// memory, so that the driver runs unmodified against the real provider.
#pragma once
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/un.h>

#define TEMP_FAILURE_RETRY(e) ({ __typeof__(e) r_; do r_ = (e); while (r_ == -1 && errno == EINTR); r_; })
#define SOCK_CLOEXEC 0
#define socket(family, type, protocol) test_socket()
#define connect(fd, address, length) ((void)(address), 0)
extern int test_socket_fd;
static inline int test_socket(void) { int fd = test_socket_fd; test_socket_fd = -1; return fd; }

typedef struct AHardwareBuffer { uint32_t width, height, stride, format; unsigned char *bytes; int references; } AHardwareBuffer;
typedef struct { uint32_t width, height, layers, format; uint64_t usage; uint32_t stride; } AHardwareBuffer_Desc;
// The hooks come first, as in system/window.h. Left empty, nobody composes it.
typedef struct ANativeWindow { uint64_t hooks[20]; int width, height, format, queued, cancelled, references; AHardwareBuffer buffer; } ANativeWindow;
enum { AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM = 1, AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM = 2,
       AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN = 3, AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN = 0x30,
       AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE = 0x100, AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY = 0x800 };
static inline void ANativeWindow_acquire(ANativeWindow *w) { ++w->references; }
static inline void ANativeWindow_release(ANativeWindow *w) { --w->references; }
static inline void AHardwareBuffer_describe(const AHardwareBuffer *b, AHardwareBuffer_Desc *d) {
    *d = (AHardwareBuffer_Desc){b->width, b->height, 1, b->format, 0x33, b->stride};
}
static inline int AHardwareBuffer_lock(AHardwareBuffer *b, uint64_t usage, int32_t fence, const void *rect, void **out) {
    (void)usage; (void)fence; (void)rect;
    *out = b->bytes;
    return 0;
}
static inline void AHardwareBuffer_acquire(AHardwareBuffer *b) { ++b->references; }
static inline void AHardwareBuffer_release(AHardwareBuffer *b) { --b->references; }
static inline int AHardwareBuffer_unlock(AHardwareBuffer *b, int32_t *fence) { (void)b; (void)fence; return 0; }
