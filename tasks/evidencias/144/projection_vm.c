// AET-144: own, read-only host file mappings. No guest or runtime process.
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <libproc.h>
#include <mach/vm_prot.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/clonefile.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define FILE_BYTES (8U * 1024U * 1024U)

struct observation {
    uintptr_t address;
    uint64_t checksum;
};

struct child {
    pid_t pid;
    int channel;
    struct observation observation;
};

static void fail(const char *message) {
    perror(message);
    exit(1);
}

static void require(int condition, const char *message) {
    if (!condition) {
        fprintf(stderr, "%s\n", message);
        exit(1);
    }
}

static void transfer(int fd, void *buffer, size_t length, int writing) {
    unsigned char *bytes = buffer;
    while (length != 0) {
        ssize_t count = writing ? write(fd, bytes, length) : read(fd, bytes, length);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) fail("fixture communication");
        bytes += count;
        length -= (size_t)count;
    }
}

static uint64_t checksum(const volatile unsigned char *bytes, size_t page) {
    uint64_t sum = 0;
    for (size_t offset = 0; offset < FILE_BYTES; offset += page) {
        sum += bytes[offset];
    }
    return sum;
}

static void worker(int fd, int flags, int channel, size_t page) {
    const unsigned char *bytes = mmap(NULL, FILE_BYTES, PROT_READ, flags, fd, 0);
    if (bytes == MAP_FAILED) fail("worker mmap");
    if (close(fd) != 0) fail("worker close");
    struct observation observation = {(uintptr_t)bytes, checksum(bytes, page)};
    transfer(channel, &observation, sizeof(observation), 1);
    unsigned char command;
    // Parent EOF also releases this own worker if the measurement fails.
    ssize_t count;
    do {
        count = read(channel, &command, 1);
    } while (count < 0 && errno == EINTR);
    if (count == 1) {
        require(command == 1 && checksum(bytes, page) == observation.checksum,
                "worker content changed after observation");
        transfer(channel, &observation, sizeof(observation), 1);
    } else {
        require(count == 0, "worker command failed");
    }
    if (munmap((void *)bytes, FILE_BYTES) != 0 || close(channel) != 0) fail("worker release");
    _exit(0);
}

static struct child spawn_view(const char *path, int fd, int other_fd, int flags,
                               size_t page, int previous) {
    int channel[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, channel) != 0) fail("socketpair");
    pid_t pid = fork();
    if (pid < 0) fail("fork");
    if (pid == 0) {
        close(channel[0]);
        if (previous >= 0) close(previous);
        if (other_fd >= 0) close(other_fd);
        if (path != NULL) {
            fd = open(path, O_RDONLY | O_NOFOLLOW);
            if (fd < 0) fail("worker open");
        }
        worker(fd, flags, channel[1], page);
    }
    close(channel[1]);
    struct child child = {.pid = pid, .channel = channel[0]};
    transfer(child.channel, &child.observation, sizeof(child.observation), 0);
    return child;
}

static struct child spawn(const char *path, size_t page, int previous) {
    return spawn_view(path, -1, -1, MAP_PRIVATE, page, previous);
}

static struct proc_regioninfo region(const struct child *child) {
    struct proc_regioninfo info;
    int count = proc_pidinfo(child->pid, PROC_PIDREGIONINFO, child->observation.address,
                            &info, sizeof(info));
    require(count == sizeof(info), "incomplete own child VM region");
    require(info.pri_address == child->observation.address && info.pri_size == FILE_BYTES
            && info.pri_offset == 0 && info.pri_protection == VM_PROT_READ,
            "unexpected VM mapping");
    return info;
}

static void retire(struct child *child) {
    unsigned char command = 1;
    struct observation confirm;
    transfer(child->channel, &command, 1, 1);
    transfer(child->channel, &confirm, sizeof(confirm), 0);
    require(confirm.address == child->observation.address
            && confirm.checksum == child->observation.checksum, "worker content changed");
    close(child->channel);
    int status;
    require(waitpid(child->pid, &status, 0) == child->pid && WIFEXITED(status)
            && WEXITSTATUS(status) == 0, "worker failure");
}

static uint32_t minimum(uint32_t a, uint32_t b) {
    return a < b ? a : b;
}

static int report_pair(const char *label, const struct child *a, const struct child *b, size_t page) {
    require(a->observation.checksum == b->observation.checksum, "file content differs");
    struct proc_regioninfo x = region(a), y = region(b);
    require(x.pri_obj_id != 0 && y.pri_obj_id != 0, "VM object identity unavailable");
    int same_object = x.pri_obj_id == y.pri_obj_id;
    uint32_t pages = same_object ? minimum(
        minimum(x.pri_pages_resident, x.pri_shared_pages_resident),
        minimum(y.pri_pages_resident, y.pri_shared_pages_resident)) : 0;
    printf("%s page=%zu bytes=%u checksum=%" PRIu64 " same_object=%d "
           "resident=%u,%u shared=%u,%u private=%u,%u modes=%u,%u "
           "refs=%u,%u estimate=%" PRIu64 "\n",
           label, page, FILE_BYTES, a->observation.checksum, same_object,
           x.pri_pages_resident, y.pri_pages_resident,
           x.pri_shared_pages_resident, y.pri_shared_pages_resident,
           x.pri_private_pages_resident, y.pri_private_pages_resident,
           x.pri_share_mode, y.pri_share_mode, x.pri_ref_count, y.pri_ref_count,
           (uint64_t)pages * page);
    return same_object;
}

static void measure(const char *label, const char *first, const char *second, size_t page) {
    struct child a = spawn(first, page, -1);
    struct child b = spawn(second, page, a.channel);
    report_pair(label, &a, &b, page);
    retire(&a);
    retire(&b);
}

// A private writable view is not a grant to modify the common object.
static void cow(const char *path, size_t page) {
    struct child reader = spawn(path, page, -1);
    int fd = open(path, O_RDONLY | O_NOFOLLOW);
    if (fd < 0) fail("COW source open");
    struct stat before, after;
    if (fstat(fd, &before) != 0) fail("COW source stat");
    unsigned char *shared = mmap(NULL, FILE_BYTES, PROT_READ, MAP_SHARED, fd, 0);
    if (shared == MAP_FAILED) fail("COW shared read map");
    errno = 0;
    int changed = mprotect(shared, FILE_BYTES, PROT_READ | PROT_WRITE);
    int protection_errno = errno;
    require(munmap(shared, FILE_BYTES) == 0, "COW shared unmap");
    require(changed == -1 && (protection_errno == EACCES || protection_errno == EPERM),
            "shared read view accepted write protection");
    errno = 0;
    void *denied = mmap(NULL, FILE_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    int map_errno = errno;
    if (denied != MAP_FAILED) {
        munmap(denied, FILE_BYTES);
        require(0, "read-only descriptor accepted shared write map");
    }
    require(map_errno == EACCES || map_errno == EPERM, "unexpected shared write refusal");

    volatile unsigned char *private = mmap(NULL, FILE_BYTES, PROT_READ | PROT_WRITE, MAP_PRIVATE, fd, 0);
    if (private == MAP_FAILED) fail("COW private map");
    uint64_t baseline = checksum(private, page);
    require(baseline == reader.observation.checksum, "COW baseline differs");
    unsigned char first = private[0], last = private[FILE_BYTES - page];
    struct proc_regioninfo prior, modified;
    int count = proc_pidinfo(getpid(), PROC_PIDREGIONINFO, (uintptr_t)private, &prior, sizeof(prior));
    require(count == sizeof(prior) && prior.pri_address == (uintptr_t)private && prior.pri_size == FILE_BYTES,
            "COW prior region unavailable");
    private[0] = (unsigned char)(first ^ 0xff);
    private[FILE_BYTES - page] = (unsigned char)(last ^ 0xff);
    require(private[0] != first && private[FILE_BYTES - page] != last, "COW writes missing");
    count = proc_pidinfo(getpid(), PROC_PIDREGIONINFO, (uintptr_t)private, &modified, sizeof(modified));
    require(count == sizeof(modified) && modified.pri_address == (uintptr_t)private && modified.pri_size == FILE_BYTES,
            "COW modified region unavailable");
    unsigned char observed[2];
    require(pread(fd, &observed[0], 1, 0) == 1 && pread(fd, &observed[1], 1, FILE_BYTES - page) == 1,
            "COW source reads unavailable");
    require(observed[0] == first && observed[1] == last, "COW modified source bytes");
    require(fstat(fd, &after) == 0 && before.st_dev == after.st_dev && before.st_ino == after.st_ino
            && before.st_size == after.st_size && before.st_mtimespec.tv_sec == after.st_mtimespec.tv_sec
            && before.st_mtimespec.tv_nsec == after.st_mtimespec.tv_nsec, "COW source identity changed");
    printf("cow shared-map-denied=%d shared-protect-denied=%d private-pages=%u,%u source-unchanged=1\n",
           map_errno, protection_errno, prior.pri_private_pages_resident, modified.pri_private_pages_resident);
    require(munmap((void *)private, FILE_BYTES) == 0 && close(fd) == 0, "COW private release");
    struct child reopened = spawn(path, page, reader.channel);
    require(reopened.observation.checksum == baseline, "COW re-open content differs");
    retire(&reopened);
    retire(&reader);
}

static uint64_t now_ns(void) {
    struct timespec now;
    require(clock_gettime(CLOCK_MONOTONIC, &now) == 0, "monotonic clock");
    return (uint64_t)now.tv_sec * 1000000000 + (uint64_t)now.tv_nsec;
}

static void absent_shm(const char *name) {
    errno = 0;
    int missing = shm_open(name, O_RDONLY, 0);
    int error = errno;
    if (missing >= 0) close(missing);
    require(missing == -1 && error == ENOENT, "anonymous name still opens");
}

static void anonymous_readers(const char *path, size_t page) {
    char name[32];
    snprintf(name, sizeof(name), "/aet144.%08x.%08x", (unsigned)getpid(), arc4random());
    uint64_t start = now_ns();
    int writer = shm_open(name, O_RDWR | O_CREAT | O_EXCL, 0600);
    if (writer < 0) fail("own anonymous backing");
    int a_fd = shm_open(name, O_RDONLY, 0);
    int b_fd = shm_open(name, O_RDONLY, 0);
    // Remove the name even if a reader open failed.
    require(shm_unlink(name) == 0, "unlink own anonymous backing");
    require(a_fd >= 0 && b_fd >= 0, "read-only anonymous descriptions");
    absent_shm(name);
    require(ftruncate(writer, FILE_BYTES) == 0, "anonymous backing size");
    int input = open(path, O_RDONLY | O_NOFOLLOW);
    if (input < 0) fail("anonymous source");
    const unsigned char *source = mmap(NULL, FILE_BYTES, PROT_READ, MAP_PRIVATE, input, 0);
    unsigned char *destination = mmap(NULL, FILE_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, writer, 0);
    require(source != MAP_FAILED && destination != MAP_FAILED, "anonymous copy maps");
    memcpy(destination, source, FILE_BYTES);
    require(memcmp(destination, source, FILE_BYTES) == 0, "anonymous copy differs");
    uint64_t expected = checksum(source, page);
    require(munmap(destination, FILE_BYTES) == 0 && close(writer) == 0
            && munmap((void *)source, FILE_BYTES) == 0 && close(input) == 0, "release all writer views");
    uint64_t copied = now_ns();
    for (int i = 0; i < 2; i++) {
        int fd = i == 0 ? a_fd : b_fd;
        struct stat metadata;
        require(fstat(fd, &metadata) == 0 && metadata.st_size == FILE_BYTES && metadata.st_nlink == 0
                && (metadata.st_mode & S_IFMT) == 0 && (fcntl(fd, F_GETFL) & O_ACCMODE) == O_RDONLY,
                "unexpected anonymous reader permission");
        require(ftruncate(fd, FILE_BYTES - page) == -1, "anonymous reader resized backing");
        errno = 0;
        void *denied = mmap(NULL, FILE_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        int error = errno;
        if (denied != MAP_FAILED) munmap(denied, FILE_BYTES);
        require(denied == MAP_FAILED && (error == EACCES || error == EPERM), "anonymous reader write map");
    }
    uint64_t acquiring = now_ns();
    struct child a = spawn_view(NULL, a_fd, b_fd, MAP_SHARED, page, -1);
    struct child b = spawn_view(NULL, b_fd, a_fd, MAP_SHARED, page, a.channel);
    uint64_t acquired = now_ns();
    require(a.observation.checksum == expected, "anonymous first view differs from source");
    require(report_pair("anonymous-1", &a, &b, page), "anonymous readers do not share VM object");
    retire(&a);
    require(close(a_fd) == 0, "retire first description");
    struct child c = spawn_view(NULL, b_fd, -1, MAP_SHARED, page, b.channel);
    require(report_pair("anonymous-reacquired", &b, &c, page), "reacquired anonymous identity differs");
    require(close(b_fd) == 0, "retire last parent description");
    retire(&c);
    retire(&b);
    absent_shm(name);
    printf("anonymous-copy bytes=%u prepare_ns=%" PRIu64 " two_readers_ns=%" PRIu64
           " own_children=3 writer_released=1 name_absent=1\n",
           FILE_BYTES, copied - start, acquired - acquiring);
}

int main(int argc, char **argv) {
    require(argc == 3, "usage: projection_vm own-file own-clone");
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    require(page > 0 && page <= FILE_BYTES && FILE_BYTES % page == 0, "unsupported page");
    int fd = open(argv[1], O_CREAT | O_EXCL | O_WRONLY | O_NOFOLLOW, 0600);
    if (fd < 0) fail("create own fixture");
    unsigned char *buffer = malloc(page);
    if (!buffer) fail("allocate page");
    for (size_t offset = 0; offset < FILE_BYTES; offset += page) {
        for (size_t index = 0; index < page; index++) {
            buffer[index] = (unsigned char)((offset / page * 73 + index * 19) % 251);
        }
        transfer(fd, buffer, page, 1);
    }
    free(buffer);
    if (fchmod(fd, 0400) != 0 || close(fd) != 0) fail("seal fixture");
    if (clonefile(argv[1], argv[2], 0) != 0) fail("clonefile");
    struct stat original, clone;
    if (stat(argv[1], &original) != 0 || stat(argv[2], &clone) != 0) fail("stat");
    require(original.st_dev == clone.st_dev && original.st_ino != clone.st_ino
            && original.st_size == FILE_BYTES && clone.st_size == FILE_BYTES,
            "not two separate same-volume files");
    measure("reopen-1", argv[1], argv[1], page);
    measure("clone-1", argv[1], argv[2], page);
    measure("clone-2", argv[2], argv[1], page);
    measure("reopen-2", argv[1], argv[1], page);
    cow(argv[1], page);
    anonymous_readers(argv[1], page);
    require(unlink(argv[1]) == 0 && unlink(argv[2]) == 0, "fixture cleanup");
    return 0;
}
