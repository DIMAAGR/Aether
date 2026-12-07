#include <errno.h>
#include <fcntl.h>
#include <linux/android/binder.h>
#include <stdio.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>

static int check_open(void) {
    int fd = open("/dev/binder", O_RDWR | O_CLOEXEC);
    if (fd < 0) { perror("binder open"); return -1; }

    struct binder_version version = {0};
    int fd_flags = fcntl(fd, F_GETFD);
    int status_flags = fcntl(fd, F_GETFL);
    if (fd_flags != FD_CLOEXEC || status_flags < 0 || (status_flags & O_ACCMODE) != O_RDWR ||
        ioctl(fd, BINDER_VERSION, &version) != 0 ||
        version.protocol_version != BINDER_CURRENT_PROTOCOL_VERSION) {
        close(fd);
        return -1;
    }
    return fd;
}

static int check_looper(int fd) {
    if (ioctl(fd, BINDER_WRITE_READ, (void *)0) != -1 || errno != EFAULT) return 8;

    const unsigned int enter_and_fail[] = {BC_ENTER_LOOPER, BC_ACQUIRE_RESULT, 0};
    struct binder_write_read bwr = {
        .write_size = sizeof(enter_and_fail),
        .write_buffer = (binder_uintptr_t)enter_and_fail,
        .read_consumed = 16,
    };
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != -1 || errno != EINVAL ||
        bwr.write_consumed != sizeof(unsigned int) || bwr.read_consumed != 0) return 9;

    const unsigned int enter_and_exit[] = {BC_ENTER_LOOPER, BC_EXIT_LOOPER};
    bwr.write_buffer = (binder_uintptr_t)enter_and_exit;
    bwr.write_size = sizeof(enter_and_exit);
    // The earlier command is already consumed. Only EXIT should remain.
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != 0 ||
        bwr.write_consumed != sizeof(enter_and_exit)) return 10;

    bwr.write_buffer = 0;
    bwr.write_size = sizeof(unsigned int);
    bwr.write_consumed = 0;
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != -1 || errno != EFAULT ||
        bwr.write_consumed != 0) return 11;
    if (ioctl(fd, BINDER_THREAD_EXIT, 0) != 0) return 12;
    return 0;
}

static int check_mapping(int fd) {
    const size_t size = 1024 * 1024 - 2 * (size_t)sysconf(_SC_PAGESIZE);
    const int flags = MAP_PRIVATE | MAP_NORESERVE;
    if (mmap(NULL, size, PROT_READ | PROT_WRITE, flags, fd, 0) != MAP_FAILED ||
        errno != EPERM) return 13;
    void *area = mmap(NULL, size, PROT_READ, flags, fd, 0);
    if (area == MAP_FAILED) return 14;
    if (mprotect(area, size, PROT_READ | PROT_WRITE) != -1 || errno != EACCES) return 15;
    if (mmap(NULL, size, PROT_READ, flags, fd, 0) != MAP_FAILED || errno != EBUSY) return 16;
    if (munmap(area, size) != 0) return 17;
    if (mmap(NULL, size, PROT_READ, flags, fd, 0) != MAP_FAILED || errno != EBUSY) return 18;
    return 0;
}

int main(void) {
    int fd = check_open();
    if (fd < 0) return 1;
    if (ioctl(fd, BINDER_VERSION, (void *)0) != -1 || errno != EINVAL) return 2;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, (void *)0) != -1 || errno != EINVAL) return 3;
    unsigned int max_threads = 3;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, &max_threads) != 0) return 4;
    int looper = check_looper(fd);
    if (looper != 0) return looper;
    int mapping = check_mapping(fd);
    if (mapping != 0) return mapping;
    if (close(fd) != 0) return 5;
    struct binder_version version = {0};
    if (ioctl(fd, BINDER_VERSION, &version) != -1 || errno != EBADF) return 6;
    fd = check_open();
    if (fd < 0 || close(fd) != 0) return 7;
    printf("binder-uapi: protocol=%d flags=ok pointers=EINVAL closed=EBADF reopen=ok looper=ok partial=4 stream-fault=EFAULT receiver=protected duplicate=EBUSY\n",
           BINDER_CURRENT_PROTOCOL_VERSION);
    return 0;
}
