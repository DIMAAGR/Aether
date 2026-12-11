#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/capability.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <sys/syscall.h>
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
    struct epoll_event event = {.events = EPOLLIN | EPOLLWAKEUP, .data.u64 = 71};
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

static int stage(const char *name) {
    char command = 0;
    puts(name);
    if (fflush(stdout) || read(STDIN_FILENO, &command, 1) != 1 || command != 'G') {
        return failed("advance assertion probe");
    }
    return 0;
}

static int eventhub_power(void) {
    struct __user_cap_header_struct header = {.version = _LINUX_CAPABILITY_VERSION_3};
    struct __user_cap_data_struct caps[2] = {0};
    const unsigned block_suspend = 1u << (CAP_BLOCK_SUSPEND - 32);
    if (syscall(SYS_capget, &header, caps) || caps[1].effective != block_suspend ||
        caps[1].permitted != block_suspend || caps[0].effective || caps[0].permitted ||
        caps[0].inheritable || caps[1].inheritable) {
        return failed("guest CAP_BLOCK_SUSPEND");
    }

    const int epoll = epoll_create1(EPOLL_CLOEXEC);
    const int observer = inotify_init1(IN_CLOEXEC);
    const int watch = inotify_add_watch(observer, "/dev", IN_CREATE | IN_DELETE);
    int pipe[2];
    if (epoll < 0 || observer < 0 || watch < 0 || pipe2(pipe, O_CLOEXEC) ||
        fcntl(pipe[0], F_SETFL, O_NONBLOCK) || fcntl(pipe[1], F_SETFL, O_NONBLOCK)) {
        return failed("prepare EventHub descriptors");
    }
    struct epoll_event wake = {.events = EPOLLIN | EPOLLWAKEUP, .data.u64 = 93};
    if (epoll_ctl(epoll, EPOLL_CTL_ADD, pipe[0], &wake) != -1 || errno != EOPNOTSUPP) {
        return failed("reject pipe without device watch");
    }
    struct epoll_event watch_event = {.events = EPOLLIN | EPOLLWAKEUP, .data.u64 = 94};
    if (epoll_ctl(epoll, EPOLL_CTL_ADD, observer, &watch_event) ||
        epoll_ctl(epoll, EPOLL_CTL_ADD, pipe[0], &wake) || stage("EventHub armed")) {
        return failed("arm EventHub epoll");
    }
    if (write(pipe[1], "G", 1) != 1 || stage("EventHub queued")) {
        return failed("queue EventHub notification");
    }
    struct epoll_event event = {0};
    char data;
    if (epoll_wait(epoll, &event, 1, 250) != 1 || event.events != EPOLLIN ||
        event.data.u64 != wake.data.u64 || read(pipe[0], &data, 1) != 1 ||
        data != 'G' || stage("EventHub consumed")) {
        return failed("consume EventHub notification");
    }
    if (epoll_wait(epoll, &event, 1, 0) || stage("EventHub completed")) {
        return failed("finish EventHub wait cycle");
    }
    if (write(pipe[1], "G", 1) != 1 || epoll_ctl(epoll, EPOLL_CTL_DEL, pipe[0], NULL) ||
        stage("EventHub canceled")) {
        return failed("cancel EventHub registration");
    }
    if (epoll_ctl(epoll, EPOLL_CTL_ADD, pipe[0], &wake) || stage("EventHub registered pending")) {
        return failed("register already queued notification");
    }
    if (close(epoll) || stage("EventHub epoll closed")) {
        return failed("close protected epoll");
    }
    const int replacement = epoll_create1(EPOLL_CLOEXEC);
    if (replacement < 0 || epoll_ctl(replacement, EPOLL_CTL_ADD, observer, &watch_event) ||
        inotify_rm_watch(observer, watch) || stage("EventHub inotify canceled")) {
        return failed("notify inotify watch cancellation");
    }

    fprintf(stderr, "expected supervisor to stop the worker\n");
    return 1;
}

int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "power")) return eventhub_power();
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
        struct __user_cap_header_struct header = {.version = _LINUX_CAPABILITY_VERSION_3};
        struct __user_cap_data_struct caps[2] = {0};
        if (syscall(SYS_capget, &header, caps) || caps[0].effective || caps[1].effective) {
            return failed("ungranted suspend capability");
        }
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
