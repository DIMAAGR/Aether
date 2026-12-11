// Support for the lmkd cases on the reference Android. It needs root.
//   serve              run the original lmkd on a socket of its own, so that
//                      the one of the system and its processes stay out
//   squeeze GROUP FILE keep a process of 16 MB short of memory until stdin
//                      closes. Only its memory group feels it
#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

#define CHECK(expr) do { if (!(expr)) { perror(#expr); exit(1); } } while (0)
#define MIB (1 << 20)
#define LIMIT (16 * MIB)
#define SIZE (64 * MIB)

static void serve(void) {
    // lmkd demands this address for its socket.
    struct sockaddr_un address = {.sun_family = AF_UNIX, .sun_path = "/dev/socket/lmkd"};
    CHECK(unshare(CLONE_NEWNS) == 0);
    CHECK(mount(NULL, "/", NULL, MS_REC | MS_SLAVE, NULL) == 0);
    int log = open("/dev/socket/logdw", O_PATH | O_CLOEXEC);
    CHECK(log >= 0);
    CHECK(mount("tmpfs", "/dev/socket", "tmpfs", 0, NULL) == 0);
    char source[64];
    snprintf(source, sizeof(source), "/proc/self/fd/%d", log);
    CHECK(close(open("/dev/socket/logdw", O_CREAT | O_WRONLY | O_CLOEXEC, 0600)) == 0);
    CHECK(mount(source, "/dev/socket/logdw", NULL, MS_BIND, NULL) == 0);
    int fd = socket(AF_UNIX, SOCK_SEQPACKET, 0);
    CHECK(fd >= 0 && bind(fd, (struct sockaddr *)&address, sizeof(address)) == 0);
    int on = 1;
    CHECK(setsockopt(fd, SOL_SOCKET, SO_PASSCRED, &on, sizeof(on)) == 0);
    char number[16];
    snprintf(number, sizeof(number), "%d", fd);
    CHECK(setenv("ANDROID_SOCKET_lmkd", number, 1) == 0);
    printf("ready %d\n", getpid());
    fflush(stdout);
    execl("/system/bin/lmkd", "lmkd", (char *)NULL);
    CHECK(!"exec");
}

static void write_text(const char *group, const char *name, const char *value) {
    char path[256];
    snprintf(path, sizeof(path), "%s/%s", group, name);
    int fd = open(path, O_WRONLY | O_CLOEXEC);
    CHECK(fd >= 0 && write(fd, value, strlen(value)) == (ssize_t)strlen(value));
    close(fd);
}

static void *touch(void *memory) {
    for (unsigned char round = 0;; round++)
        for (size_t i = 0; i < SIZE; i += getpagesize()) ((volatile unsigned char *)memory)[i] = round;
}

static void *reread(void *path) {
    char *buffer = malloc(MIB);
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    CHECK(fd >= 0 && buffer != NULL);
    for (;;) {
        CHECK(lseek(fd, 0, SEEK_SET) == 0);
        while (read(fd, buffer, MIB) > 0) {
        }
    }
}

static void squeeze(const char *group, char *path) {
    char limit[16], number[16];
    snprintf(limit, sizeof(limit), "%d", LIMIT);
    snprintf(number, sizeof(number), "%d", getpid());
    int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY | O_CLOEXEC, 0600);
    char *block = calloc(1, MIB);
    CHECK(fd >= 0 && block != NULL);
    for (int i = 0; i < SIZE / MIB; i++) CHECK(write(fd, block, MIB) == MIB);
    // Written before entering the group, which could not hold the dirty pages,
    // and then dropped, so that reading them counts in the group.
    CHECK(fsync(fd) == 0 && posix_fadvise(fd, 0, 0, POSIX_FADV_DONTNEED) == 0 && close(fd) == 0);
    CHECK(mkdir(group, 0700) == 0);
    write_text(group, "memory.limit_in_bytes", limit);
    write_text(group, "cgroup.procs", number);
    char *memory = mmap(NULL, SIZE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    CHECK(memory != MAP_FAILED);
    pthread_t threads[2];
    CHECK(pthread_create(&threads[0], NULL, touch, memory) == 0);
    CHECK(pthread_create(&threads[1], NULL, reread, path) == 0);
    printf("ready %d\n", getpid());
    fflush(stdout);
    char byte;
    while (read(0, &byte, 1) > 0) {
    }
    _exit(0);
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "serve") == 0) serve();
    if (argc == 4 && strcmp(argv[1], "squeeze") == 0) squeeze(argv[2], argv[3]);
    return 2;
}
