#include <stddef.h>
#include <stdatomic.h>
#include <sys/syscall.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/ioctl.h>
#include <errno.h>
#include <sys/socket.h>
#include <time.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <unistd.h>

#define CHECK(test) do { if (!(test)) { fprintf(stderr, "procfs: %s\n", #test); return 1; } } while (0)

static char stat_text[1024];
static char maps_text[1024 * 1024];

static int read_node(const char* path, char* out, size_t capacity) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    struct stat info;
    if (fd < 0 || fstat(fd, &info) != 0 || !S_ISREG(info.st_mode) || info.st_size != 0) return -1;
    size_t total = 0;
    for (;;) {
        size_t max = capacity - total - 1;
        ssize_t n = read(fd, out + total, max > 257 ? 257 : max);
        if (n < 0 || max == 0) return -1;
        if (n == 0) break;
        total += (size_t)n;
    }
    char first;
    if (lseek(fd, 0, SEEK_SET) != 0 || read(fd, &first, 1) != 1 || first != out[0]) return -1;
    out[total] = '\0';
    return close(fd);
}

static const char* stat_field(const char* text, int target) {
    const char* field = strrchr(text, ')');
    if (!field || field[1] != ' ') return NULL;
    field += 2;
    for (int current = 3; current < target; ++current) {
        field = strchr(field, ' ');
        if (!field) return NULL;
        ++field;
    }
    return field;
}

static int has_map(uintptr_t target, const char* permits, const char* label, unsigned long expected_offset) {
    for (const char* at = maps_text; *at; ) {
        unsigned long lo, hi, offset;
        unsigned int major, minor;
        unsigned long inode;
        int name = 0;
        char rights[5];
        const char* end = strchr(at, '\n');
        if (!end || sscanf(at, "%lx-%lx %4s %lx %x:%x %lu %n",
                            &lo, &hi, rights, &offset, &major, &minor, &inode, &name) != 7) return -1;
        if (target >= lo && target < hi) {
            if ((permits && strcmp(rights, permits)) || offset != expected_offset) return -1;
            return !label || (end - (at + name) == (ptrdiff_t)strlen(label)
                              && memcmp(at + name, label, strlen(label)) == 0);
        }
        at = end + 1;
    }
    return 0;
}

static pthread_key_t key;
static atomic_int ready, gate;

struct thread_result {
    pid_t tid;
    pthread_t observed;
    int process_name;
};

static void* thread_entry(void* opaque) {
    struct thread_result* result = opaque;
    result->tid = gettid();
    result->observed = pthread_self();
    char local_stat[sizeof(stat_text)];
    result->process_name = prctl(PR_SET_NAME, "probe-child") == 0
        && read_node("/proc/self/stat", local_stat, sizeof(local_stat)) == 0
        && strstr(local_stat, " (probe-leader) ") != NULL;
    if (pthread_getspecific(key) != NULL || pthread_setspecific(key, result) != 0) return NULL;
    atomic_fetch_add(&ready, 1);
    syscall(SYS_futex, &ready, 129, 1, NULL, NULL, 0);
    while (atomic_load(&gate) == 0) {
        syscall(SYS_futex, &gate, 137, 0, NULL, NULL, UINT32_MAX);
    }
    return pthread_getspecific(key);
}

static int test_threads(void) {
    struct thread_result results[2];
    pthread_t workers[2];
    CHECK(prctl(PR_SET_NAME, "probe-leader") == 0);
    CHECK(pthread_key_create(&key, NULL) == 0);
    CHECK(pthread_setspecific(key, &workers) == 0);
    for (int i = 0; i < 2; ++i) {
        CHECK(pthread_create(&workers[i], NULL, thread_entry, &results[i]) == 0);
    }
    for (int value; (value = atomic_load(&ready)) != 2; ) {
        syscall(SYS_futex, &ready, 137, value, NULL, NULL, UINT32_MAX);
    }
    CHECK(results[0].process_name && results[1].process_name);
    CHECK(read_node("/proc/self/stat", stat_text, sizeof(stat_text)) == 0);
    const char* count = stat_field(stat_text, 20);
    CHECK(count && strtoul(count, NULL, 10) == 3);
    CHECK(results[0].tid != results[1].tid);
    CHECK(results[0].tid != gettid() && results[1].tid != gettid());
    CHECK(pthread_equal(workers[0], results[0].observed));
    CHECK(pthread_equal(workers[1], results[1].observed));
    atomic_store(&gate, 1);
    syscall(SYS_futex, &gate, 129, 2, NULL, NULL, 0);
    for (int i = 0; i < 2; ++i) {
        void* value = NULL;
        CHECK(pthread_join(workers[i], &value) == 0 && value == &results[i]);
    }
    CHECK(pthread_getspecific(key) == &workers);
    CHECK(pthread_key_delete(key) == 0);
    puts("threads: TIDs, comm do líder, contagem, TLS independente, espera e join");
    return 0;
}

#ifdef AETHER_PROCFS_MEMORY_PROBE
struct memory_sample {
    long size, rss, peak, anon, file, shared, rollup, private_dirty, pss;
};

static long metric(const char* text, const char* key) {
    size_t len = strlen(key);
    for (const char* at = text; at != NULL; ) {
        if (!strncmp(at, key, len) && at[len] == ':') return strtol(at + len + 1, NULL, 10);
        at = strchr(at, '\n');
        if (at) ++at;
    }
    return -1;
}

static int memory_sample(struct memory_sample* sample) {
    CHECK(read_node("/proc/self/status", maps_text, sizeof(maps_text)) == 0);
    sample->size = metric(maps_text, "VmSize");
    sample->peak = metric(maps_text, "VmHWM");
    sample->rss = metric(maps_text, "VmRSS");
    sample->anon = metric(maps_text, "RssAnon");
    sample->file = metric(maps_text, "RssFile");
    sample->shared = metric(maps_text, "RssShmem");
    CHECK(sample->rss > 0 && sample->peak >= sample->rss);
    CHECK(sample->rss == sample->anon + sample->file + sample->shared);
    CHECK(read_node("/proc/self/smaps_rollup", maps_text, sizeof(maps_text)) == 0);
    CHECK(strstr(maps_text, "[rollup]") != NULL);
    sample->rollup = metric(maps_text, "Rss");
    sample->private_dirty = metric(maps_text, "Private_Dirty");
    sample->pss = metric(maps_text, "Pss");
    CHECK(sample->rollup >= sample->private_dirty && sample->private_dirty > 0);
    CHECK(sample->pss == -1 || (sample->pss > 0 && sample->pss <= sample->rollup));
    return 0;
}

static int test_memory(size_t page) {
    int fd = open("/proc/self/status", O_RDONLY | O_CLOEXEC);
    char byte;
    int available = -1;
    CHECK(fd >= 0 && ioctl(fd, FIONREAD, &available) == 0 && available == 0);
    int domain = -1;
    socklen_t len = sizeof(domain);
    CHECK(getsockopt(fd, SOL_SOCKET, SO_DOMAIN, &domain, &len) == -1 && errno == ENOTSOCK);
    CHECK(domain == -1 && len == sizeof(domain));
    struct timespec boot;
    CHECK(clock_gettime(CLOCK_BOOTTIME, &boot) == 0 && boot.tv_sec > 0);
    CHECK(boot.tv_nsec >= 0 && boot.tv_nsec < 1000000000);
    CHECK(read(fd, &byte, 1) == 1);
    CHECK(ioctl(fd, FIONREAD, &available) == 0 && available == -1);
    CHECK(close(fd) == 0);
    struct memory_sample before, reserved, touched, released;
    const size_t size = 8 * 1024 * 1024;
    const long minimum = 6 * 1024;
    CHECK(memory_sample(&before) == 0);
    volatile char* data = mmap(NULL, size, PROT_READ | PROT_WRITE,
                               MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    CHECK(data != MAP_FAILED && memory_sample(&reserved) == 0);
    CHECK(reserved.size - before.size >= (long)(size / 1024));
    CHECK(reserved.anon - before.anon < minimum);
    for (size_t at = 0; at < size; at += page) data[at] = 42;
    CHECK(memory_sample(&touched) == 0);
    CHECK(touched.anon - reserved.anon >= minimum);
    CHECK(touched.rollup - reserved.rollup >= minimum);
    CHECK(touched.private_dirty - reserved.private_dirty >= minimum);
    CHECK(munmap((void*)data, size) == 0 && memory_sample(&released) == 0);
    CHECK(touched.size - released.size >= (long)(size / 1024));
    CHECK(touched.rollup - released.rollup >= minimum);
    CHECK(touched.private_dirty - released.private_dirty >= minimum);
    CHECK(released.peak >= touched.peak);
    puts("memory: reserva, RSS anônimo, pico, páginas privadas e liberação");
    return 0;
}

#endif

int main(void) {
    const size_t page = (size_t)sysconf(_SC_PAGESIZE);
    CHECK(read_node("/proc/self/stat", stat_text, sizeof(stat_text)) == 0);
    CHECK(strtol(stat_text, NULL, 10) == getpid());
    char numeric[64], expected[96];
    snprintf(numeric, sizeof(numeric), "/proc/%d/stat", getpid());
    CHECK(read_node(numeric, maps_text, sizeof(maps_text)) == 0);
    CHECK(strtol(maps_text, NULL, 10) == getpid());
    const char* state = stat_field(maps_text, 3);
    CHECK(state && !strchr("ZXxK", *state));
    snprintf(numeric, sizeof(numeric), "/proc/%d/status", getpid());
    unsigned uid = getuid();
    snprintf(expected, sizeof(expected), "\nUid:\t%u\t%u\t%u\t%u\n", uid, uid, uid, uid);
    CHECK(read_node(numeric, maps_text, sizeof(maps_text)) == 0 && strstr(maps_text, expected));
    CHECK(read_node("/proc/self/status", maps_text, sizeof(maps_text)) == 0 && strstr(maps_text, expected));
    CHECK(open("/proc/2147483647/status", O_RDONLY) == -1 && errno == ENOENT);
    puts("procfs: own numeric PID state UID and absent PID");
    const char* field = stat_field(stat_text, 28);
    CHECK(field != NULL);
    uintptr_t startstack = strtoull(field, NULL, 10);
    CHECK(startstack != 0);
    pthread_attr_t attributes;
    CHECK(pthread_getattr_np(pthread_self(), &attributes) == 0);
    void* stack;
    size_t size;
    CHECK(pthread_attr_getstack(&attributes, &stack, &size) == 0);
    CHECK(startstack >= (uintptr_t)stack && startstack < (uintptr_t)stack + size);
    CHECK(open("/proc/self/maps", O_WRONLY | O_DIRECTORY) == -1);

    void* memory = mmap(NULL, 2 * page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    CHECK(memory != MAP_FAILED);
    CHECK(prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME, (unsigned long)memory, page, "procfs-probe") == 0);
    CHECK(mprotect((char*)memory + page, page, PROT_NONE) == 0);

    const char* mapped = "/apex/com.android.runtime/lib64/bionic/libc.so";
    int fd = open(mapped, O_RDONLY | O_CLOEXEC);
    CHECK(fd >= 0);
    void* file = mmap(NULL, page, PROT_READ, MAP_SHARED, fd, page);
    CHECK(file != MAP_FAILED && close(fd) == 0);

    CHECK(read_node("/proc/self/maps", maps_text, sizeof(maps_text)) == 0);
    CHECK(has_map(startstack, "rw-p", "[stack]", 0) == 1);
    CHECK(has_map((uintptr_t)memory, "rw-p", "[anon:procfs-probe]", 0) == 1);
    CHECK(has_map((uintptr_t)memory + page, "---p", NULL, 0) == 1);
    CHECK(has_map((uintptr_t)file, "r--s", mapped, page) == 1);
    CHECK(munmap(file, page) == 0);
    CHECK(munmap(memory, 2 * page) == 0);
    CHECK(read_node("/proc/self/maps", maps_text, sizeof(maps_text)) == 0);
    CHECK(has_map((uintptr_t)memory, NULL, NULL, 0) == 0);
    CHECK(has_map((uintptr_t)file, NULL, NULL, 0) == 0);
    puts("procfs: stat pid e SP, pilha, proteções, nome, arquivo, offset, cursor e liberação");
#ifdef AETHER_PROCFS_MEMORY_PROBE
    CHECK(test_threads() == 0);
    return test_memory(page);
#else
    return test_threads();
#endif
}
