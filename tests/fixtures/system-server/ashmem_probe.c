#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>

#define ASHMEM_SET_NAME _IOW('w', 1, char[256])
#define ASHMEM_GET_NAME _IOR('w', 2, char[256])
#define ASHMEM_SET_SIZE _IOW('w', 3, size_t)
#define ASHMEM_GET_SIZE _IO('w', 4)
#define ASHMEM_SET_PROT_MASK _IOW('w', 5, unsigned long)

#define CHECK(condition) do { \
    if (!(condition)) { \
        fprintf(stderr, "ashmem: %s (errno=%d)\n", #condition, errno); \
        return 1; \
    } \
} while (0)

int main(void) {
    const size_t size = 16384;
    int boot = open("/proc/sys/kernel/random/boot_id", O_RDONLY | O_CLOEXEC);
    CHECK(boot >= 0);
    char device[sizeof("/dev/ashmem") + 36] = "/dev/ashmem";
    CHECK(read(boot, device + strlen(device), 36) == 36);
    CHECK(close(boot) == 0);

    int fd = open(device, O_RDWR | O_CLOEXEC);
    CHECK(fd >= 0);
    char name[256] = "aether-memory-int-array";
    char observed[256] = {0};
    CHECK(ioctl(fd, ASHMEM_SET_NAME, name) == 0);
    CHECK(ioctl(fd, ASHMEM_GET_NAME, observed) == 0 && strcmp(name, observed) == 0);
    CHECK(ioctl(fd, ASHMEM_SET_SIZE, size) == 0);
    CHECK(ioctl(fd, ASHMEM_GET_SIZE) == (int)size);

    unsigned char *writable = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    CHECK(writable != MAP_FAILED);
    CHECK(ioctl(fd, ASHMEM_SET_SIZE, size * 2) == -1 && errno == EINVAL);
    CHECK(ioctl(fd, ASHMEM_SET_PROT_MASK, (unsigned long)PROT_READ) == 0);
    CHECK(ioctl(fd, ASHMEM_SET_PROT_MASK, (unsigned long)(PROT_READ | PROT_WRITE)) == -1
          && errno == EINVAL);
    CHECK(mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0) == MAP_FAILED
          && errno == EPERM);
    const unsigned char *reader = mmap(NULL, size, PROT_READ, MAP_SHARED, fd, 0);
    CHECK(reader != MAP_FAILED);
    CHECK(mprotect((void *)reader, size, PROT_READ | PROT_WRITE) == -1 && errno == EACCES);
    CHECK(close(fd) == 0);

    writable[17] = 42;
    CHECK(reader[17] == 42);
    CHECK(munmap((void *)reader, size) == 0);
    CHECK(munmap(writable, size) == 0);
    puts("ashmem: shared aliases, lifetime after close, size and protection denials");
    return 0;
}
