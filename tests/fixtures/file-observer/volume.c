// What a watch of a directory, and of the files in it, reports for each change
// an app makes in its storage. Usage: volume <new directory>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>

static int queue;

static void drain(const char* step) {
    char bytes[8192] __attribute__((aligned(8)));
    printf("%s:", step);
    for (;;) {
        ssize_t n = read(queue, bytes, sizeof bytes);
        if (n <= 0) break;
        for (char* at = bytes; at < bytes + n;) {
            struct inotify_event* e = (struct inotify_event*)at;
            printf(" %d/%x/%s%s", e->wd, e->mask, e->len ? e->name : "", e->cookie ? "/+" : "");
            at += sizeof *e + e->len;
        }
    }
    printf("\n");
}

int main(int argc, char** argv) {
    if (argc != 2 || mkdir(argv[1], 0700) || chdir(argv[1])) return 2;
    queue = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    printf("watch: %d", inotify_add_watch(queue, argv[1], 0xfff));
    printf(" %d", inotify_add_watch(queue, "none", 0xfff) < 0 ? -errno : 0);
    int fd = open("a", O_WRONLY | O_CREAT, 0600);
    printf(" %d\n", inotify_add_watch(queue, "a", 0xfff & ~IN_OPEN) < 0 ? -errno : 2);
    drain("create");
    (void)!write(fd, "one", 3);
    drain("write");
    ftruncate(fd, 1);
    drain("truncate");
    fchmod(fd, 0640);
    drain("fchmod");
    futimens(fd, NULL);
    drain("futimens");
    close(fd);
    drain("close");
    close(open("a", O_WRONLY | O_CREAT | O_TRUNC, 0600));
    drain("reopen-truncate");
    close(open("a", O_RDONLY));
    drain("read-only");
    chmod("a", 0600);
    drain("chmod");
    struct timespec times[2] = {{1000000, 0}, {1000000, 0}};
    utimensat(AT_FDCWD, "a", times, 0);
    drain("utimensat");
    rename("a", "b");
    drain("rename");
    fd = open("c", O_WRONLY | O_CREAT, 0600);
    close(fd);
    inotify_add_watch(queue, "c", 0xfff & ~IN_OPEN);
    drain("second");
    rename("c", "b");
    drain("replace");
    mkdir("d", 0700);
    drain("mkdir");
    rename("d", "e");
    drain("rename-directory");
    rmdir("e");
    drain("rmdir");
    unlink("b");
    drain("unlink");
    fd = open("f", O_WRONLY | O_CREAT, 0600);
    drain("before-unlink");
    unlink("f");
    drain("unlink-open");
    (void)!write(fd, "x", 1);
    close(fd);
    drain("after-unlink");
    chdir("/");
    rmdir(argv[1]);
    drain("rmdir-watched");
    return 0;
}
