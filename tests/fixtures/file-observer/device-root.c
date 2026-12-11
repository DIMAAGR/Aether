#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>

static int failed(const char *operation) {
    perror(operation);
    return 1;
}

static int wake_pipe(void) {
    int ends[2];
    if (pipe2(ends, O_CLOEXEC)) return failed("create wake pipe");
    int epoll = epoll_create1(EPOLL_CLOEXEC);
    if (epoll < 0) return failed("create wake epoll");
    for (size_t i = 0; i < 2; ++i) {
        if (fcntl(ends[i], F_SETFL, O_NONBLOCK) ||
            fcntl(ends[i], F_GETFL) != (O_NONBLOCK | (i ? O_WRONLY : O_RDONLY))) {
            return failed("set wake pipe nonblocking");
        }
    }
    char data = 0;
    if (read(ends[0], &data, 1) != -1 || errno != EAGAIN) {
        return failed("empty nonblocking wake pipe");
    }
    struct epoll_event event = {.events = EPOLLIN, .data.u64 = 71};
    if (epoll_ctl(epoll, EPOLL_CTL_ADD, ends[0], &event)) {
        return failed("register wake pipe");
    }
    if (write(ends[1], "G", 1) != 1 ||
        epoll_wait(epoll, &event, 1, 250) != 1 ||
        event.events != EPOLLIN || event.data.u64 != 71 ||
        read(ends[0], &data, 1) != 1 || data != 'G') {
        return failed("deliver wake notification");
    }
    if (fcntl(ends[0], F_SETFL, 0) || fcntl(ends[0], F_GETFL) != O_RDONLY ||
        fcntl(ends[1], F_GETFL) != (O_WRONLY | O_NONBLOCK)) {
        return failed("restore blocking on reader only");
    }
    if (read(ends[1], &data, 1) != -1 || errno != EBADF ||
        write(ends[0], "G", 1) != -1 || errno != EBADF) {
        return failed("wrong pipe end");
    }
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR || close(ends[0]) ||
        write(ends[1], "G", 1) != -1 || errno != EPIPE) {
        return failed("pipe without a reader");
    }
    if (close(epoll) || close(ends[1])) return failed("close wake pipe");
    puts("device-root: wake pipe toggles nonblocking and delivers readiness");
    return 0;
}

int main(int argc, char **argv) {
    bool headless = argc == 2 && !strcmp(argv[1], "headless");
    int fd = inotify_init1(IN_CLOEXEC);
    if (fd < 0) return failed("inotify_init1");
    int watch = inotify_add_watch(fd, "/dev", IN_CREATE | IN_DELETE);
    if (watch < 0) return failed("watch /dev");

    struct stat state;
    if (stat("/dev", &state) || !S_ISDIR(state.st_mode) ||
        (state.st_mode & 0777) != 0755 || state.st_uid || state.st_gid) {
        return failed("identity of /dev");
    }
    DIR *root = opendir("/dev");
    if (!root) return failed("open /dev");
    errno = 0;
    for (struct dirent *entry; (entry = readdir(root));) {
        if (headless && strcmp(entry->d_name, ".") && strcmp(entry->d_name, "..")) {
            fprintf(stderr, "unexpected projected device: %s\n", entry->d_name);
            return 1;
        }
    }
    if (errno || closedir(root)) return failed("list /dev");

    if (headless) {
        if (stat("/dev/input", &state) != -1 || errno != ENOENT) {
            return failed("absent /dev/input");
        }
        if (inotify_add_watch(fd, "/dev/input", IN_CREATE | IN_DELETE) != -1 ||
            errno != ENOENT) return failed("watch absent /dev/input");
        if (open("/dev/aether-host-sentinel", O_RDONLY) != -1 || errno != ENOENT) {
            return failed("open ungranted host file");
        }
        if (open("/dev", O_RDWR) != -1 || errno != EACCES) {
            return failed("open /dev for writing");
        }
        puts("device-root: input absent, backing contents hidden, write refused");
    } else if (inotify_add_watch(fd, "/dev/input", IN_CREATE | IN_DELETE) < 0) {
        return failed("watch reference /dev/input");
    }

    if (inotify_rm_watch(fd, watch) || close(fd)) return failed("close watch");
    puts("device-root: /dev watch and directory identity verified");
    return wake_pipe();
}
