#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>

static int failed(const char *operation) {
    perror(operation);
    return 1;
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
    return 0;
}
