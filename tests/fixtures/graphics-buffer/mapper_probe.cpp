// Exercise the candidate directly, without changing the device's HAL or VINTF.
#include <stddef.h>
#include <IMapper.h>
#include <sys/ioctl.h>
#include <sys/random.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <sys/stat.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr, "line %d: %s\n", __LINE__, #expr); return 1; } } while (0)

int main(int argc, char **argv) {
    CHECK(argc == 2);
    void *lib = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!lib) fprintf(stderr, "%s\n", dlerror());
    CHECK(lib);
    auto load = reinterpret_cast<decltype(&AIMapper_loadIMapper)>(dlsym(lib, "AIMapper_loadIMapper"));
    AIMapper *api = nullptr;
    CHECK(load && !load(&api) && api && api->version == AIMAPPER_VERSION_5);
    auto &m = api->v5;
    const int width = 67, height = 13, stride = 68;
    const size_t last = (height - 1) * stride + width - 1;
    int boot = open("/proc/sys/kernel/random/boot_id", O_RDONLY | O_CLOEXEC);
    CHECK(boot >= 0);
    char device[sizeof("/dev/ashmem") + 36] = "/dev/ashmem";
    CHECK(read(boot, device + strlen(device), 36) == 36);
    CHECK(close(boot) == 0);

    int fd = open(device, O_RDWR | O_CLOEXEC);
    CHECK(fd >= 0);
    CHECK(!ioctl(fd, _IOW('w', 3, size_t), size_t(stride * height * 4)));
    struct { native_handle_t h; int data[8]; } raw = {
        {sizeof(native_handle_t), 1, 7, {}}, {fd, width, height, stride, 1, 0x933, 0, 0}
    };
    uint64_t id = 0;
    CHECK(getrandom(&id, sizeof id, 0) == sizeof id && id);
    memcpy(raw.data + 6, &id, sizeof id);
    buffer_handle_t a = nullptr, b = nullptr;
    raw.data[5] |= 0x4000;
    CHECK(m.importBuffer(&raw.h, &a) == AIMAPPER_ERROR_BAD_BUFFER && !a);
    raw.data[5] = 0x933;
    ++raw.data[2];
    CHECK(m.importBuffer(&raw.h, &a) == AIMAPPER_ERROR_BAD_BUFFER && !a);
    --raw.data[2];
    CHECK(!m.importBuffer(&raw.h, &a));
    close(fd);
    CHECK(!m.importBuffer(a, &b) && a != b && a->data[0] != b->data[0]);
    uint32_t fds, ints;
    CHECK(!m.getTransportSize(b, &fds, &ints) && fds == 1 && ints == 7);
    void *p = nullptr;
    CHECK(m.lock(a, 0x100, {}, -1, &p) == AIMAPPER_ERROR_BAD_VALUE);
    CHECK(m.lock(a, 3, {0, 0, width+1, height}, -1, &p) == AIMAPPER_ERROR_BAD_VALUE);
    int fence = dup(a->data[0]);
    CHECK(fence >= 0 && m.lock(a, 3, {}, fence, &p) == AIMAPPER_ERROR_UNSUPPORTED);
    CHECK(fcntl(fence, F_GETFD) == -1 && errno == EBADF);
    CHECK(!m.lock(a, 0x33, {}, -1, &p) && p);
    static_cast<uint32_t *>(p)[0] = 0x12345678;
    static_cast<uint32_t *>(p)[last] = 0x90abcdef;
    CHECK(m.freeBuffer(a) == AIMAPPER_ERROR_BAD_BUFFER);
    CHECK(!m.unlock(a, &fence) && fence == -1 && !m.freeBuffer(a));
    CHECK(!m.lock(b, 3, {}, -1, &p) && p);
    void *second = nullptr;
    CHECK(!m.lock(b, 3, {}, -1, &second) && p == second);
    CHECK(!m.unlock(b, &fence));
    CHECK(static_cast<uint32_t *>(p)[0] == 0x12345678 &&
          static_cast<uint32_t *>(p)[last] == 0x90abcdef);
    CHECK(!m.unlock(b, &fence) && m.unlock(b, &fence) == AIMAPPER_ERROR_BAD_BUFFER);
    // A buffer read first can be written later, and the pixels survive it.
    CHECK(!m.lock(b, 0x33, {}, -1, &p) && p && static_cast<uint32_t *>(p)[0] == 0x12345678);
    static_cast<uint32_t *>(p)[1] = 0x0badcafe;
    CHECK(m.lock(b, 3, {}, -1, &second) == AIMAPPER_ERROR_NO_RESOURCES);
    CHECK(m.freeBuffer(b) == AIMAPPER_ERROR_BAD_BUFFER && !m.unlock(b, &fence));
    CHECK(!m.lock(b, 3, {}, -1, &p) && static_cast<uint32_t *>(p)[1] == 0x0badcafe && !m.unlock(b, &fence));
    const char name[] = "android.hardware.graphics.common.StandardMetadataType";
    const int expected = 16 + sizeof(name) - 1 + 8;
    uint8_t blob[expected] = {};
    CHECK(m.getStandardMetadata(b, 1, nullptr, 0) == expected);
    CHECK(m.getStandardMetadata(b, 1, blob, expected) == expected);
    CHECK(!memcmp(blob + 8, name, sizeof(name)-1) && !memcmp(blob + expected - 8, &id, 8));
    // One RGBA plane, 32 bits per sample, with the real stride.
    const char channel[] = "android.hardware.graphics.common.PlaneLayoutComponentType";
    const size_t component = 8 + sizeof(channel) - 1 + 8 + 16, head = 16 + sizeof(name) - 1;
    const size_t whole = head + 16 + 4 * component + 64;
    uint8_t planes[1024];
    memset(planes, 0xaa, sizeof planes);
    CHECK(m.getStandardMetadata(b, 15, nullptr, 0) == int32_t(whole));
    CHECK(m.getStandardMetadata(b, 15, planes, sizeof planes) == int32_t(whole) && planes[whole] == 0xaa);
    int64_t counts[2], tail[8], alpha[3];
    memcpy(counts, planes + head, sizeof counts);
    memcpy(alpha, planes + head + 16 + 4 * component - 24, sizeof alpha);
    memcpy(tail, planes + whole - 64, sizeof tail);
    CHECK(counts[0] == 1 && counts[1] == 4 && alpha[0] == 1 << 30 && alpha[1] == 24 && alpha[2] == 8);
    CHECK(tail[0] == 0 && tail[1] == 32 && tail[2] == stride * 4 && tail[3] == width && tail[4] == height &&
          tail[5] == stride * height * 4 && tail[6] == 1 && tail[7] == 1);
    // A short buffer is never overrun, and an unknown field stays refused.
    memset(planes, 0xaa, sizeof planes);
    CHECK(m.getStandardMetadata(b, 15, planes, whole - 1) == int32_t(whole) && planes[whole - 1] == 0xaa);
    CHECK(m.getStandardMetadata(b, 17, nullptr, 0) == -AIMAPPER_ERROR_UNSUPPORTED);
    CHECK(!m.freeBuffer(b));
    puts("mapper v5 RGBA 67x13 stride=68 protected+cpu=denied id=stable pixels=ok");
    return dlclose(lib);
}
