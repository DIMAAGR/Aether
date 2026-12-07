#include <errno.h>
#include <fcntl.h>
#include <linux/android/binder.h>
#include <stdio.h>
#include <stdint.h>
#include <sys/eventfd.h>
#include <sys/epoll.h>
#include <sys/timerfd.h>
#include <string.h>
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

static int check_context(const char *expected) {
    int fd = check_open();
    if (fd < 0) return 20;
    if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, (void *)0) != -1 || errno != EINVAL) return 21;
    struct flat_binder_object object = {.flags = FLAT_BINDER_FLAG_TXN_SECURITY_CTX};
    int result = ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &object);
    if (strcmp(expected, "hold") == 0) {
        if (result != 0 || getuid() != 1000) return 28;
        puts("binder-uapi: context=held");
        fflush(stdout);
        char command;
        if (read(STDIN_FILENO, &command, 1) != 1 || close(fd) != 0) return 29;
        puts("binder-uapi: context=released");
        return 0;
    }
    if (strcmp(expected, "allow") == 0) {
        if (result != 0 || getuid() != 1000) return 22;
        int other = check_open();
        if (other < 0) return 23;
        if (ioctl(other, BINDER_SET_CONTEXT_MGR_EXT, &object) != -1 || errno != EBUSY) return 24;
        if (close(fd) != 0 || ioctl(other, BINDER_SET_CONTEXT_MGR_EXT, &object) != 0 ||
            close(other) != 0) return 25;
    } else {
        int expected_errno = strcmp(expected, "deny") == 0 ? EACCES :
                             strcmp(expected, "busy") == 0 ? EBUSY : EIO;
        if (result != -1 || errno != expected_errno || close(fd) != 0) return 26;
    }
    printf("binder-uapi: context=%s\n", expected);
    return 0;
}

static int check_events(void) {
    _Static_assert(sizeof(struct epoll_event) == 16, "ARM64 epoll_event ABI");
    int counter = eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK);
    int queue = epoll_create1(EPOLL_CLOEXEC);
    if (counter < 0 || queue < 0) return 30;
    struct epoll_event input = {.events = EPOLLIN, .data.u64 = UINT64_C(0xfeed0123456789ab)};
    struct epoll_event output = {0};
    if (epoll_ctl(queue, EPOLL_CTL_ADD, counter, &input) != 0 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 31;
    uint64_t value = 4;
    if (write(counter, &value, sizeof(value)) != sizeof(value) ||
        write(counter, &value, sizeof(value)) != sizeof(value)) return 32;
    for (int i = 0; i < 2; ++i) {
        if (epoll_wait(queue, &output, 1, 1000) != 1 ||
            output.events != EPOLLIN || output.data.u64 != input.data.u64) return 33;
    }
    if (read(counter, &value, sizeof(value)) != sizeof(value) || value != 8 ||
        read(counter, &value, sizeof(value)) != -1 || errno != EAGAIN ||
        epoll_wait(queue, &output, 1, 0) != 0) return 34;
    value = 1;
    if (write(counter, &value, sizeof(value)) != sizeof(value) || close(counter) != 0 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 35;
    int timer = timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK | TFD_CLOEXEC);
    if (timer < 0 || epoll_ctl(queue, EPOLL_CTL_ADD, timer, &input) != 0 ||
        read(timer, &value, sizeof(value)) != -1 || errno != EAGAIN) return 36;
    struct itimerspec spec = {.it_value.tv_nsec = 20000000};
    if (timerfd_settime(timer, 0, &spec, NULL) != 0 ||
        epoll_wait(queue, &output, 1, 1000) != 1 || output.events != EPOLLIN ||
        read(timer, &value, sizeof(value)) != sizeof(value) || value != 1 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 37;
    if (close(timer) != 0 || close(queue) != 0) return 38;
    puts("binder-uapi: eventfd=counter epoll=level-and-close timerfd=one-expiration");
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "events") == 0) return check_events();
    if (argc == 2 && strcmp(argv[1], "armed") == 0) {
        puts("binder-uapi: context=waiting");
        fflush(stdout);
        char command;
        if (read(STDIN_FILENO, &command, 1) != 1) return 39;
        return check_context("allow");
    }
    if (argc == 2) return check_context(argv[1]);
    if (argc != 1) return 27;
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
