#include <errno.h>
#include <fcntl.h>
#include <linux/android/binder.h>
#include <stdio.h>
#include <sys/ioctl.h>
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

int main(void) {
    int fd = check_open();
    if (fd < 0) return 1;
    if (ioctl(fd, BINDER_VERSION, (void *)0) != -1 || errno != EINVAL) return 2;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, (void *)0) != -1 || errno != EINVAL) return 3;
    unsigned int max_threads = 3;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, &max_threads) != 0) return 4;
    if (close(fd) != 0) return 5;
    struct binder_version version = {0};
    if (ioctl(fd, BINDER_VERSION, &version) != -1 || errno != EBADF) return 6;
    fd = check_open();
    if (fd < 0 || close(fd) != 0) return 7;
    printf("binder-uapi: protocol=%d flags=ok pointers=EINVAL closed=EBADF reopen=ok\n",
           BINDER_CURRENT_PROTOCOL_VERSION);
    return 0;
}
