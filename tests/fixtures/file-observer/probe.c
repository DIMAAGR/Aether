#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <sys/epoll.h>
#include <sys/inotify.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define CHECK(expr) do { if (!(expr)) { perror(#expr); return __LINE__; } } while (0)

int main(int argc, char **argv) {
    CHECK(argc == 2);
    CHECK(inotify_init1(1) == -1 && errno == EINVAL);
    int fd = inotify_init1(IN_CLOEXEC | IN_NONBLOCK);
    CHECK(fd >= 0 && fcntl(fd, F_GETFD) == FD_CLOEXEC);
    CHECK((fcntl(fd, F_GETFL) & (O_ACCMODE | O_NONBLOCK)) == O_NONBLOCK);
    struct inotify_event events[3];
    CHECK(read(fd, events, sizeof(events)) == -1 && errno == EAGAIN);
    int ep = epoll_create1(EPOLL_CLOEXEC);
    CHECK(ep >= 0);
    struct epoll_event ready = {.events = EPOLLIN, .data.u64 = 123};
    CHECK(epoll_ctl(ep, EPOLL_CTL_ADD, fd, &ready) == 0);
    CHECK(epoll_wait(ep, &ready, 1, 0) == 0);
    int wd = inotify_add_watch(fd, argv[1], IN_OPEN);
    CHECK(wd > 0);
    CHECK(inotify_add_watch(fd, argv[1], IN_MASK_ADD | IN_CLOSE_NOWRITE) == wd);
    int file = open(argv[1], O_RDONLY | O_CLOEXEC);
    CHECK(file >= 0 && close(file) == 0);
    struct pollfd p = {.fd = fd, .events = POLLIN};
    CHECK(poll(&p, 1, 0) == 1 && p.revents == POLLIN);
    CHECK(epoll_wait(ep, &ready, 1, 0) == 1 && ready.data.u64 == 123);
    CHECK(read(fd, events, sizeof(events[0]) - 1) == -1 && errno == EINVAL);
    int bytes;
    CHECK(ioctl(fd, FIONREAD, &bytes) == 0 && bytes == 2 * (int)sizeof(*events));
    CHECK(inotify_rm_watch(fd, wd) == 0);
    CHECK(inotify_rm_watch(fd, wd) == -1 && errno == EINVAL);
    CHECK(read(fd, events, sizeof(events)) == sizeof(events));
    const unsigned masks[] = {IN_OPEN, IN_CLOSE_NOWRITE, IN_IGNORED};
    for (int i = 0; i < 3; ++i) {
        CHECK(events[i].wd == wd && events[i].mask == masks[i]);
        CHECK(events[i].cookie == 0 && events[i].len == 0);
    }
    CHECK(poll(&p, 1, 0) == 0 && epoll_wait(ep, &ready, 1, 0) == 0);
    CHECK(close(fd) == 0 && close(ep) == 0);
    puts("file-observer: open close_nowrite ignored ordered poll epoll cloexec nonblock");
    return 0;
}
