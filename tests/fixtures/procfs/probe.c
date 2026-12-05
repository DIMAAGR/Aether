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

int main(void) {
    const size_t page = (size_t)sysconf(_SC_PAGESIZE);
    CHECK(read_node("/proc/self/stat", stat_text, sizeof(stat_text)) == 0);
    CHECK(strtol(stat_text, NULL, 10) == getpid());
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
    return test_threads();
}
