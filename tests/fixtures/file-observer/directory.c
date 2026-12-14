#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/inotify.h>
#include <unistd.h>

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "line %d: %s errno=%d\n", __LINE__, #x, errno); return 1; } } while (0)

struct reader {
    int fd;
    atomic_int started;
    ssize_t size;
    struct inotify_event event;
};

static void *read_cancellation(void *argument) {
    struct reader *reader = argument;
    atomic_store(&reader->started, 1);
    reader->size = read(reader->fd, &reader->event, sizeof(reader->event));
    return NULL;
}

static int check_cancellation(const char *path) {
    struct reader reader = { .fd = inotify_init1(IN_CLOEXEC) };
    CHECK(reader.fd >= 0);
    int wd = inotify_add_watch(reader.fd, path, IN_CREATE);
    CHECK(wd > 0);
    pthread_t thread;
    CHECK(pthread_create(&thread, NULL, read_cancellation, &reader) == 0);
    while (!atomic_load(&reader.started)) sched_yield();
    CHECK(inotify_rm_watch(reader.fd, wd) == 0);
    CHECK(pthread_join(thread, NULL) == 0);
    CHECK(reader.size == sizeof(reader.event) && reader.event.wd == wd &&
          reader.event.mask == IN_IGNORED && reader.event.len == 0);
    CHECK(close(reader.fd) == 0);
    return 0;
}

int main(int argc, char **argv) {
    CHECK(argc == 2 || (argc == 3 && strcmp(argv[2], "gated") == 0));
    char a[512], b[512];
    CHECK(snprintf(a, sizeof(a), "%s/a.xml", argv[1]) < (int)sizeof(a));
    CHECK(snprintf(b, sizeof(b), "%s/b.xml", argv[1]) < (int)sizeof(b));
    int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    unsigned mask = IN_CREATE | IN_MODIFY | IN_CLOSE_WRITE | IN_MOVED_FROM | IN_MOVED_TO | IN_DELETE;
    int wd = inotify_add_watch(fd, argv[1], mask);
    CHECK(wd > 0);
    int wallpaper = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    CHECK(wallpaper >= 0);
    int second = inotify_add_watch(wallpaper, argv[1],
            IN_CLOSE_WRITE | IN_MOVED_TO | IN_DELETE | IN_DELETE_SELF);
    CHECK(second > 0);
    int ep = epoll_create1(EPOLL_CLOEXEC);
    struct epoll_event ready = {.events = EPOLLIN, .data.u64 = 49};
    CHECK(ep >= 0 && epoll_ctl(ep, EPOLL_CTL_ADD, fd, &ready) == 0);
    if (argc == 3) {
        puts("directory-observer: watch installed");
        fflush(stdout);
        char command;
        CHECK(read(STDIN_FILENO, &command, 1) == 1 && command == 'G');
        CHECK(epoll_wait(ep, &ready, 1, 0) == 0);
    }
    int writer = open(a, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    CHECK(writer >= 0);
    CHECK(write(writer, "rules", 5) == 5);
    CHECK(rename(a, b) == 0);
    CHECK(close(writer) == 0 && unlink(b) == 0);
    CHECK(inotify_rm_watch(fd, wd) == 0);
    CHECK(epoll_wait(ep, &ready, 1, 0) == 1 && ready.data.u64 == 49);
    const unsigned masks[] = {IN_CREATE, IN_MODIFY, IN_MOVED_FROM, IN_MOVED_TO, IN_CLOSE_WRITE, IN_DELETE, IN_IGNORED};
    const char *names[] = {"a.xml", "a.xml", "a.xml", "b.xml", "b.xml", "b.xml", ""};
    unsigned cookie = 0;
    for (unsigned i = 0; i < sizeof(masks)/sizeof(*masks); ++i) {
        union { struct inotify_event e; char bytes[32]; } event;
        int length = read(fd, &event, i == 6 ? 16 : sizeof(event));
        CHECK(length == (i == 6 ? 16 : 32) && event.e.len == (unsigned)length-16);
        CHECK(event.e.wd == wd && event.e.mask == masks[i]);
        if (i != 6) CHECK(strcmp(event.e.name, names[i]) == 0);
        if (masks[i] == IN_MOVED_FROM) { cookie = event.e.cookie; CHECK(cookie != 0); }
        else if (masks[i] == IN_MOVED_TO) CHECK(event.e.cookie == cookie);
        else CHECK(event.e.cookie == 0);
    }
    CHECK(epoll_wait(ep, &ready, 1, 0) == 0);
    CHECK(inotify_rm_watch(wallpaper, second) == 0);
    const unsigned filtered[] = {IN_MOVED_TO, IN_CLOSE_WRITE, IN_DELETE, IN_IGNORED};
    for (unsigned i = 0; i < 4; ++i) {
        union { struct inotify_event e; char bytes[32]; } item;
        CHECK(read(wallpaper, &item, sizeof(item)) == (i == 3 ? 16 : 32));
        CHECK(item.e.wd == second && item.e.mask == filtered[i]);
        CHECK(item.e.cookie == (i == 0 ? cookie : 0));
        CHECK(i == 3 ? item.e.len == 0 : item.e.len == 16 && strcmp(item.e.name, "b.xml") == 0);
    }
    char extra[32];
    CHECK(read(wallpaper, extra, sizeof(extra)) == -1 && errno == EAGAIN);
    CHECK(close(wallpaper) == 0);
    CHECK(close(fd) == 0 && close(ep) == 0);
    CHECK(check_cancellation(argv[1]) == 0);
    puts("directory-observer: create modify move-pair close-renamed delete ignored names poll-queue threaded-cancel");
    return 0;
}
