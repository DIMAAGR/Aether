// AET-144: own, read-only host file mappings. No guest or runtime process.
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <libproc.h>
#include <mach/vm_prot.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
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

static void worker(const char *path, int channel, size_t page) {
    int fd = open(path, O_RDONLY | O_NOFOLLOW);
    if (fd < 0) fail("worker open");
    const unsigned char *bytes = mmap(NULL, FILE_BYTES, PROT_READ, MAP_PRIVATE, fd, 0);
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

static struct child spawn(const char *path, size_t page, int previous) {
    int channel[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, channel) != 0) fail("socketpair");
    pid_t pid = fork();
    if (pid < 0) fail("fork");
    if (pid == 0) {
        close(channel[0]);
        if (previous >= 0) close(previous);
        worker(path, channel[1], page);
    }
    close(channel[1]);
    struct child child = {.pid = pid, .channel = channel[0]};
    transfer(child.channel, &child.observation, sizeof(child.observation), 0);
    return child;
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

static void measure(const char *label, const char *first, const char *second, size_t page) {
    struct child a = spawn(first, page, -1);
    struct child b = spawn(second, page, a.channel);
    require(a.observation.checksum == b.observation.checksum, "file content differs");
    struct proc_regioninfo x = region(&a), y = region(&b);
    require(x.pri_obj_id != 0 && y.pri_obj_id != 0, "VM object identity unavailable");
    int same_object = x.pri_obj_id == y.pri_obj_id;
    uint32_t pages = same_object ? minimum(
        minimum(x.pri_pages_resident, x.pri_shared_pages_resident),
        minimum(y.pri_pages_resident, y.pri_shared_pages_resident)) : 0;
    printf("%s page=%zu bytes=%u checksum=%" PRIu64 " same_object=%d "
           "resident=%u,%u shared=%u,%u private=%u,%u modes=%u,%u "
           "refs=%u,%u estimate=%" PRIu64 "\n",
           label, page, FILE_BYTES, a.observation.checksum, same_object,
           x.pri_pages_resident, y.pri_pages_resident,
           x.pri_shared_pages_resident, y.pri_shared_pages_resident,
           x.pri_private_pages_resident, y.pri_private_pages_resident,
           x.pri_share_mode, y.pri_share_mode, x.pri_ref_count, y.pri_ref_count,
           (uint64_t)pages * page);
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
    require(unlink(argv[1]) == 0 && unlink(argv[2]) == 0, "fixture cleanup");
    return 0;
}
