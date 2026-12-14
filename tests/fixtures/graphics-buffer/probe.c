// CPU producer usage from Surface::lock plus the BLAST consumer flags.
#include <android/hardware_buffer.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/socket.h>
#include <unistd.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr, "line %d: %s\n", __LINE__, #expr); return 1; } } while (0)

int main(void) {
    const uint64_t cpu = AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN |
                         AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN;
    AHardwareBuffer_Desc desc = {
        .width = 67, .height = 13, .layers = 1,
        .format = AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM,
        .usage = cpu | AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY |
                 AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE,
    };
    AHardwareBuffer_Desc invalid = desc;
    invalid.usage |= AHARDWAREBUFFER_USAGE_PROTECTED_CONTENT;
    CHECK(!AHardwareBuffer_isSupported(&invalid));
    AHardwareBuffer *producer = NULL, *consumer = NULL;
    CHECK(AHardwareBuffer_allocate(&invalid, &producer) != 0 && producer == NULL);
    CHECK(AHardwareBuffer_isSupported(&desc));
    CHECK(!AHardwareBuffer_allocate(&desc, &producer));
    AHardwareBuffer_Desc actual = {0};
    AHardwareBuffer_describe(producer, &actual);
    CHECK(actual.stride >= desc.width && actual.width == desc.width &&
          actual.height == desc.height && actual.format == desc.format &&
          actual.layers == desc.layers && actual.usage == desc.usage);
    uint64_t original, imported;
    CHECK(!AHardwareBuffer_getId(producer, &original));
    void *pixels = NULL;
    CHECK(!AHardwareBuffer_lock(producer, cpu, -1, NULL, &pixels) && pixels);
    const size_t last = (desc.height - 1) * actual.stride + desc.width - 1;
    ((uint32_t *)pixels)[0] = 0x12345678;
    ((uint32_t *)pixels)[last] = 0x90abcdef;
    CHECK(!AHardwareBuffer_unlock(producer, NULL));
    int pair[2];
    CHECK(!socketpair(AF_UNIX, SOCK_SEQPACKET, 0, pair));
    CHECK(!AHardwareBuffer_sendHandleToUnixSocket(producer, pair[0]));
    CHECK(!AHardwareBuffer_recvHandleFromUnixSocket(pair[1], &consumer));
    close(pair[0]);
    close(pair[1]);
    AHardwareBuffer_release(producer);
    CHECK(!AHardwareBuffer_getId(consumer, &imported) && imported == original);
    pixels = NULL;
    CHECK(!AHardwareBuffer_lock(consumer, AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN,
                                -1, NULL, &pixels) && pixels);
    CHECK(((uint32_t *)pixels)[0] == 0x12345678 && ((uint32_t *)pixels)[last] == 0x90abcdef);
    CHECK(!AHardwareBuffer_unlock(consumer, NULL));
    AHardwareBuffer_release(consumer);
    printf("RGBA 67x13 stride=%u usage=%#llx protected+cpu=denied id=stable pixels=ok\n",
           actual.stride, (unsigned long long)actual.usage);
    return 0;
}
