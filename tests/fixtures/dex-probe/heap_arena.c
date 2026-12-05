#include "heap_arena.h"

#include <errno.h>
#include <inttypes.h>
#include <libkern/OSCacheControl.h>
#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/sysctl.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#if !defined(__aarch64__)
#error This fixture requires native ARM64.
#endif

static kern_return_t query(mach_vm_address_t *address, mach_vm_size_t *size,
                           vm_region_basic_info_data_64_t *info)
{
    mach_port_t object = MACH_PORT_NULL;
    mach_msg_type_number_t count = VM_REGION_BASIC_INFO_COUNT_64;
    kern_return_t status = mach_vm_region(mach_task_self(), address, size, VM_REGION_BASIC_INFO_64,
                                          (vm_region_info_t)info, &count, &object);
    if (MACH_PORT_VALID(object))
        mach_port_deallocate(mach_task_self(), object);
    return status;
}

static void check_protection(uintptr_t start, size_t length, vm_prot_t protection)
{
    for (uintptr_t cursor = start; cursor < start + length;) {
        mach_vm_address_t address = cursor;
        mach_vm_size_t size = 0;
        vm_region_basic_info_data_64_t info;
        REQUIRE(query(&address, &size, &info) == KERN_SUCCESS);
        REQUIRE(address <= cursor && address + size > cursor);
        REQUIRE(info.protection == protection && (info.max_protection & VM_PROT_EXECUTE) == 0);
        cursor = address + size;
    }
}

static uintptr_t reserve(uintptr_t preferred)
{
    mach_vm_address_t address = preferred;
    int flags = preferred ? VM_FLAGS_FIXED : VM_FLAGS_ANYWHERE;
    kern_return_t status = mach_vm_map(mach_task_self(), &address, WINDOW, WINDOW - 1,
                                        flags, MEMORY_OBJECT_NULL, 0, FALSE, VM_PROT_NONE,
                                        VM_PROT_READ | VM_PROT_WRITE, VM_INHERIT_NONE);
    if (status != KERN_SUCCESS) {
        fprintf(stderr, "mach_vm_map: base=0x%" PRIxPTR ", status=%d\n", preferred, status);
        exit(1);
    }
    REQUIRE(address >= WINDOW && address % WINDOW == 0);
    REQUIRE(preferred == 0 || preferred == address);
    check_protection(address, WINDOW, VM_PROT_NONE);
    return address;
}

static void release(uintptr_t base)
{
    REQUIRE(mach_vm_deallocate(mach_task_self(), base, WINDOW) == KERN_SUCCESS);
    mach_vm_address_t address = base;
    mach_vm_size_t size;
    vm_region_basic_info_data_64_t info;
    kern_return_t status = query(&address, &size, &info);
    REQUIRE(status == KERN_INVALID_ADDRESS || (status == KERN_SUCCESS && address >= base + WINDOW));
}

static task_vm_info_data_t footprint(void)
{
    task_vm_info_data_t info = {0};
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    REQUIRE(task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count) == KERN_SUCCESS);
    REQUIRE(count >= TASK_VM_INFO_REV3_COUNT);
    return info;
}

void heap_snapshot(const char *phase, uintptr_t start, size_t length, size_t writable)
{
    size_t arena_resident = 0, private_dirty = 0;
    if (start) {
        for (uintptr_t cursor = start; cursor < start + length;) {
            mach_vm_address_t address = cursor;
            mach_vm_size_t size = 0;
            vm_region_extended_info_data_t info = {0};
            mach_msg_type_number_t count = VM_REGION_EXTENDED_INFO_COUNT;
            mach_port_t object = MACH_PORT_NULL;
            REQUIRE(mach_vm_region(mach_task_self(), &address, &size, VM_REGION_EXTENDED_INFO,
                                   (vm_region_info_t)&info, &count, &object) == KERN_SUCCESS);
            if (MACH_PORT_VALID(object))
                mach_port_deallocate(mach_task_self(), object);
            REQUIRE(address <= cursor && address + size > cursor);
            if (address >= start && address + size <= start + length) {
                arena_resident += info.pages_resident;
                if (info.share_mode == SM_PRIVATE || info.share_mode == SM_PRIVATE_ALIASED)
                    private_dirty += info.pages_dirtied;
            } else {
                // A vacant guard can merge with adjacent reserved guards. It has no resident backing.
                REQUIRE(info.protection == VM_PROT_NONE && info.pages_resident == 0);
            }
            cursor = address + size;
        }
    }
    task_vm_info_data_t vm = footprint();
    bool workers = strncmp(phase, "threads-", 8) == 0;
    printf("memory\t%s\t%zu\t%zu\t%zu\t%llu\t%llu\t%llu\t%llu\t%lld\t%d\t%zu\t%zu\n", phase,
           workers ? length : 0, workers ? 0 : length, writable, vm.virtual_size, vm.resident_size,
           vm.phys_footprint, vm.resident_size_peak, vm.ledger_phys_footprint_peak, vm.region_count,
           arena_resident, private_dirty);
}

static uint32_t load_indexed(uintptr_t base, uint32_t offset)
{
    uint32_t value;
    __asm__ volatile("ldr %w0, [%1, %w2, uxtw]" : "=r"(value) : "r"(base), "r"(offset) : "memory");
    return value;
}

static void store_indexed(uintptr_t base, uint32_t offset, uint32_t value)
{
    __asm__ volatile("str %w0, [%1, %w2, uxtw]" :: "r"(value), "r"(base), "r"(offset) : "memory");
}

struct AtomicJob {
    uintptr_t base;
    uint32_t offset;
};

enum { MAX_WORKERS = 32, INCREMENTS = 20000 };

static void *increment(void *opaque)
{
    const struct AtomicJob *job = opaque;
    _Atomic uint32_t *counter = (_Atomic uint32_t *)expand(job->base, job->offset);
    for (size_t i = 0; i < INCREMENTS; ++i)
        atomic_fetch_add_explicit(counter, 1, memory_order_acq_rel);
    return NULL;
}

static void validate(uintptr_t base)
{
    REQUIRE(expand_nullable(base, 0) == 0 && compress(base, 0) == 0);
    uint32_t top = UINT32_MAX - 7;
    REQUIRE(compress(base, expand_nullable(base, top)) == top);
    check_protection(base, PAGE, VM_PROT_NONE);
    check_protection(base + WINDOW - PAGE, PAGE, VM_PROT_NONE);
    REQUIRE(mprotect((void *)(base + PAGE), COMMIT, PROT_READ | PROT_WRITE) == 0);
    check_protection(base + PAGE, COMMIT, VM_PROT_READ | VM_PROT_WRITE);
    for (uint32_t offset = PAGE; offset < PAGE + COMMIT; offset += PAGE)
        store_indexed(base, offset, offset ^ 42);
    REQUIRE(mprotect((void *)(base + PAGE), COMMIT, PROT_READ) == 0);
    check_protection(base + PAGE, COMMIT, VM_PROT_READ);
    for (uint32_t offset = PAGE; offset < PAGE + COMMIT; offset += PAGE)
        REQUIRE(load_indexed(base, offset) == (offset ^ 42));
    REQUIRE(mprotect((void *)(base + PAGE), COMMIT, PROT_READ | PROT_WRITE) == 0);
    REQUIRE(mprotect((void *)(base + PAGE), PAGE, PROT_READ | PROT_EXEC) == -1);
    check_protection(base + PAGE, COMMIT, VM_PROT_READ | VM_PROT_WRITE);

    struct AtomicJob job = {base, PAGE + 4};
    _Atomic uint32_t *word = (_Atomic uint32_t *)expand(base, job.offset);
    REQUIRE(atomic_is_lock_free(word));
    atomic_init(word, 0);
    uint32_t expected = 0;
    REQUIRE(atomic_compare_exchange_strong_explicit(word, &expected, PAGE, memory_order_acq_rel,
                                                     memory_order_acquire));
    REQUIRE(expand_nullable(base, atomic_load_explicit(word, memory_order_acquire)) == base + PAGE);
    REQUIRE(atomic_exchange_explicit(word, 0, memory_order_acq_rel) == PAGE);
    pthread_t threads[MAX_WORKERS];
    for (size_t i = 0; i < MAX_WORKERS; ++i)
        REQUIRE(pthread_create(&threads[i], NULL, increment, &job) == 0);
    for (size_t i = 0; i < MAX_WORKERS; ++i)
        REQUIRE(pthread_join(threads[i], NULL) == 0);
    REQUIRE(atomic_load_explicit(word, memory_order_acquire) == MAX_WORKERS * INCREMENTS);
    check_protection(base, PAGE, VM_PROT_NONE);
    check_protection(base + PAGE + COMMIT, WINDOW - PAGE - COMMIT, VM_PROT_NONE);
    uint32_t last_data_page = (uint32_t)(WINDOW - 2 * PAGE);
    REQUIRE(mprotect((void *)expand(base, last_data_page), PAGE, PROT_READ | PROT_WRITE) == 0);
    store_indexed(base, last_data_page, 73);
    REQUIRE(load_indexed(base, last_data_page) == 73);
    REQUIRE(mprotect((void *)expand(base, last_data_page), PAGE, PROT_NONE) == 0);
    check_protection(base + last_data_page, 2 * PAGE, VM_PROT_NONE);
}

enum Access { READ_DATA, WRITE_DATA, EXECUTE_DATA };

static void expect_fault(const char *scenario, uintptr_t address, vm_prot_t expected, enum Access access)
{
    REQUIRE(mach_vm_inherit(mach_task_self(), address, PAGE, VM_INHERIT_COPY) == KERN_SUCCESS);
    pid_t child = fork();
    REQUIRE(child >= 0);
    if (child == 0) {
        const struct rlimit no_core = {0, 0};
        if (setrlimit(RLIMIT_CORE, &no_core) != 0)
            _exit(100);
        mach_vm_address_t region = address;
        mach_vm_size_t size = 0;
        vm_region_basic_info_data_64_t info;
        if (query(&region, &size, &info) != KERN_SUCCESS || region > address ||
            address - region >= size || info.protection != expected)
            _exit(101);
        volatile uint32_t *data = (volatile uint32_t *)address;
        switch (access) {
        case READ_DATA: (void)*data; break;
        case WRITE_DATA: *data = 0; break;
        case EXECUTE_DATA: ((void (*)(void))address)(); break;
        }
        _exit(0);
    }
    int status;
    pid_t waited;
    do {
        waited = waitpid(child, &status, 0);
    } while (waited < 0 && errno == EINTR);
    REQUIRE(waited == child);
    REQUIRE(mach_vm_inherit(mach_task_self(), address, PAGE, VM_INHERIT_NONE) == KERN_SUCCESS);
    if (!WIFSIGNALED(status))
        fprintf(stderr, "proteção %s: status do filho=%d\n", scenario, WEXITSTATUS(status));
    REQUIRE(WIFSIGNALED(status));
    int signal = WTERMSIG(status);
    REQUIRE(signal == SIGBUS || signal == SIGSEGV);
    printf("fault\t%s\t%s\n", scenario, signal == SIGBUS ? "SIGBUS" : "SIGSEGV");
}

static void protection_faults(uintptr_t base)
{
    expect_fault("guard-read", base, VM_PROT_NONE, READ_DATA);
    expect_fault("guard-write", base + WINDOW - PAGE, VM_PROT_NONE, WRITE_DATA);
    uintptr_t data = base + PAGE;
    *(uint32_t *)data = 0xd65f03c0; // RET gives a clean return if execution is wrongly allowed.
    sys_icache_invalidate((void *)data, sizeof(uint32_t));
    REQUIRE(mprotect((void *)data, PAGE, PROT_READ) == 0);
    expect_fault("readonly-write", data, VM_PROT_READ, WRITE_DATA);
    REQUIRE(mprotect((void *)data, PAGE, PROT_READ | PROT_WRITE) == 0);
    expect_fault("nx-execute", data, VM_PROT_READ | VM_PROT_WRITE, EXECUTE_DATA);
    store_indexed(base, PAGE, PAGE ^ 42);
}

extern const uint32_t heap_patch_input[4];

static void patch_owned_fixture(uintptr_t base)
{
    // LDR W0,[X1] and the return, indexed load and back edge of the owned stub.
    const uint32_t audited[] = {0xb9400020, 0xd65f03c0, 0xb8614800, 0x17fffffe};
    REQUIRE(memcmp(heap_patch_input, audited, sizeof(audited)) == 0);
    heap_snapshot("stub-before", 0, 0, 0);
    uint32_t *code = mmap(NULL, PAGE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    REQUIRE(code != MAP_FAILED);
    memcpy(code, heap_patch_input, sizeof(audited));
    code[0] = 0x14000002; // B +8 reaches the specialized stub.
    sys_icache_invalidate(code, sizeof(audited));
    REQUIRE(mprotect(code, PAGE, PROT_READ | PROT_EXEC) == 0);
    mach_vm_address_t address = (uintptr_t)code;
    mach_vm_size_t size = 0;
    vm_region_basic_info_data_64_t info;
    REQUIRE(query(&address, &size, &info) == KERN_SUCCESS);
    REQUIRE(info.protection == (VM_PROT_READ | VM_PROT_EXECUTE));
    uint32_t (*entry)(uintptr_t, uint32_t) = (uint32_t (*)(uintptr_t, uint32_t))code;
    REQUIRE(entry(base, PAGE) == (PAGE ^ 42));
    heap_snapshot("stub-published", (uintptr_t)code, PAGE, 0);
    REQUIRE(munmap(code, PAGE) == 0);
    heap_snapshot("stub-released", 0, 0, 0);
    REQUIRE(memcmp(heap_patch_input, audited, sizeof(audited)) == 0);
    printf("patch\treplaced_bytes=4\tstub_bytes=8\tcode_pages=1\taudit_bytes=%zu\tRW → RX\tOK\n", sizeof(audited));
}

typedef uint64_t (*Kernel)(uintptr_t, const uint32_t *, uint64_t);
#define DECLARE(kind, name) uint64_t heap_##kind##_##name(uintptr_t, const uint32_t *, uint64_t)
#define DECLARE_KERNELS(kind) \
    DECLARE(kind, native); \
    DECLARE(kind, fused); \
    DECLARE(kind, add); \
    DECLARE(kind, orr448); \
    DECLARE(kind, nullable); \
    DECLARE(kind, stub)
DECLARE_KERNELS(dep);
DECLARE_KERNELS(ilp);
DECLARE_KERNELS(pressure);
DECLARE(pressure, fused_spill);

struct Variant {
    const char *name;
    Kernel dependent;
    Kernel independent;
    Kernel pressure;
    uintptr_t required_base;
};

#define VARIANT(name, base) {#name, heap_dep_##name, heap_ilp_##name, heap_pressure_##name, base}
static const struct Variant variants[] = {
    VARIANT(native, 0), VARIANT(fused, 0), VARIANT(add, 0), VARIANT(nullable, 0), VARIANT(stub, 0),
    VARIANT(orr448, UINT64_C(0x7000000000)),
    {"fused_spill", NULL, NULL, heap_pressure_fused_spill, 0},
};

struct Node {
    uint32_t compact;
    uint32_t padding;
    uintptr_t native;
};
_Static_assert(sizeof(struct Node) == 16 && __builtin_offsetof(struct Node, native) == 8,
               "assembly node layout");

enum { GROUPS = 1000001, SAMPLES = 9, VARIANTS = sizeof(variants) / sizeof(variants[0]) };
enum Work { DEPENDENT, INDEPENDENT, CONCURRENT, PRESSURE };

struct Workload {
    uintptr_t base;
    uint32_t start[4];
    uint64_t groups;
    uint64_t expected;
};

static struct Workload setup(uintptr_t base, size_t bytes, enum Work kind, size_t workers)
{
    struct Workload work = {.base = base, .groups = GROUPS / workers};
    size_t lanes = kind == DEPENDENT ? 1 : 4;
    uint32_t count = (uint32_t)(bytes / (lanes * sizeof(struct Node)));
    uint32_t *order = malloc(count * sizeof(*order));
    REQUIRE(order != NULL);
    uint32_t rng = 0x19886051;
    struct Node *nodes = (struct Node *)(base + PAGE);
    for (size_t lane = 0; lane < lanes; ++lane) {
        struct Node *ring = nodes + lane * count;
        for (uint32_t i = 0; i < count; ++i)
            order[i] = i;
        for (uint32_t i = count - 1; i > 0; --i) {
            uint32_t j = next_random(&rng) % (i + 1);
            uint32_t value = order[i];
            order[i] = order[j];
            order[j] = value;
        }
        for (uint32_t i = 0; i < count; ++i) {
            struct Node *node = &ring[order[i]];
            node->native = (uintptr_t)&ring[order[(i + 1) % count]];
            node->compact = compress(base, node->native);
        }
        uint64_t offset = (uintptr_t)ring - base;
        uint64_t stride = sizeof(struct Node);
        uint64_t steps = work.groups * (kind == DEPENDENT ? 4 : 1);
        work.start[lane] = (uint32_t)(offset + stride * order[0]);
        work.expected += offset + stride * order[steps % count];
        if (lane == 0 && kind == PRESSURE) {
            // Each of twelve accumulators adds the visited offset once per iteration.
            uint64_t ring_sum = offset * count + stride * count * (count - 1) / 2;
            uint64_t sum = (work.groups / count) * ring_sum;
            for (size_t i = 1; i <= work.groups % count; ++i)
                sum += offset + stride * order[i];
            work.expected += 12 * sum + 177; // Sum of the twelve initial register values.
        }
    }
    free(order);
    return work;
}

static uint64_t now(void)
{
    return clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW);
}

struct TimedJob {
    Kernel fn;
    const struct Workload *work;
    pthread_mutex_t mutex;
    pthread_cond_t condition;
    size_t workers;
    size_t ready;
    bool go;
};

struct Task {
    struct TimedJob *job;
    uint64_t finish;
    uint64_t result;
};

static void *run_kernel(void *argument)
{
    struct Task *task = argument;
    struct TimedJob *job = task->job;
    pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
    REQUIRE(pthread_mutex_lock(&job->mutex) == 0);
    if (++job->ready == job->workers)
        REQUIRE(pthread_cond_broadcast(&job->condition) == 0);
    while (!job->go)
        REQUIRE(pthread_cond_wait(&job->condition, &job->mutex) == 0);
    REQUIRE(pthread_mutex_unlock(&job->mutex) == 0);
    const struct Workload *work = job->work;
    task->result = job->fn(work->base, work->start, work->groups);
    task->finish = now();
    return NULL;
}

static double measure(Kernel fn, const struct Workload *work, size_t workers, bool memory)
{
    if (workers == 1) {
        uint64_t begin = now();
        uint64_t result = fn(work->base, work->start, work->groups);
        uint64_t elapsed = now() - begin;
        REQUIRE(result == work->expected);
        return (double)elapsed / (4 * work->groups);
    }
    struct TimedJob job = {.fn = fn, .work = work, .workers = workers,
                           .mutex = PTHREAD_MUTEX_INITIALIZER, .condition = PTHREAD_COND_INITIALIZER};
    struct Task tasks[MAX_WORKERS];
    pthread_t threads[MAX_WORKERS];
    if (memory)
        heap_snapshot("threads-before", 0, workers, 0);
    for (size_t i = 0; i < workers; ++i) {
        tasks[i].job = &job;
        REQUIRE(pthread_create(&threads[i], NULL, run_kernel, &tasks[i]) == 0);
    }
    REQUIRE(pthread_mutex_lock(&job.mutex) == 0);
    while (job.ready != workers)
        REQUIRE(pthread_cond_wait(&job.condition, &job.mutex) == 0);
    if (memory) {
        size_t stack_bytes = 0;
        for (size_t i = 0; i < workers; ++i)
            stack_bytes += pthread_get_stacksize_np(threads[i]);
        printf("thread-layout\tworkers=%zu\tstack_virtual_bytes=%zu\tjob_bytes=%zu\tentry_bytes=%zu\n",
               workers, stack_bytes, sizeof(job), sizeof(tasks[0]));
        heap_snapshot("threads-ready", 0, workers, 0);
    }
    uint64_t begin = now();
    job.go = true;
    REQUIRE(pthread_cond_broadcast(&job.condition) == 0);
    REQUIRE(pthread_mutex_unlock(&job.mutex) == 0);
    uint64_t finish = begin;
    for (size_t i = 0; i < workers; ++i) {
        REQUIRE(pthread_join(threads[i], NULL) == 0);
        REQUIRE(tasks[i].result == work->expected);
        if (tasks[i].finish > finish)
            finish = tasks[i].finish;
    }
    REQUIRE(pthread_cond_destroy(&job.condition) == 0 && pthread_mutex_destroy(&job.mutex) == 0);
    if (memory)
        heap_snapshot("threads-joined", 0, workers, 0);
    return (double)(finish - begin) / (4 * work->groups * workers);
}

static void benchmark(uintptr_t base, size_t bytes, enum Work kind, size_t workers, bool memory)
{
    static const char *names[] = {"dependent", "independent", "concurrent", "pressure"};
    struct Workload work = setup(base, bytes, kind, workers);
    Kernel kernels[VARIANTS];
    for (size_t i = 0; i < VARIANTS; ++i) {
        const struct Variant *variant = &variants[i];
        Kernel fn = kind == DEPENDENT ? variant->dependent :
                    (kind == PRESSURE ? variant->pressure : variant->independent);
        kernels[i] = variant->required_base == 0 || variant->required_base == base ? fn : NULL;
        if (kernels[i])
            REQUIRE(kernels[i](base, work.start, work.groups) == work.expected);
    }
    if (memory)
        measure(heap_ilp_native, &work, workers, true);
    for (size_t sample = 0; sample < SAMPLES; ++sample) {
        for (size_t turn = 0; turn < VARIANTS; ++turn) {
            size_t i = (turn + sample) % VARIANTS;
            if (kernels[i]) {
                double elapsed = measure(kernels[i], &work, workers, false);
                printf("sample\t%" PRIu64 "\t%zu\t%zu\t%s\t%s\t%zu\t%.6f\n", base / WINDOW * 4,
                       bytes, workers, names[kind], variants[i].name, sample + 1, elapsed);
            }
        }
    }
}

static const size_t volumes[] = {PAGE, 1 << 20, 8 << 20, 64 << 20, 256 << 20, 512 << 20};

static void memory_volumes(uintptr_t base)
{
    uintptr_t area = base + (1u << 30) + PAGE;
    for (size_t i = 0; i < sizeof(volumes) / sizeof(volumes[0]); ++i) {
        size_t length = volumes[i];
        heap_snapshot("volume-reserved", area, length, 0);
        REQUIRE(mprotect((void *)area, length, PROT_READ | PROT_WRITE) == 0);
        heap_snapshot("volume-writable", area, length, length);
        for (size_t page = 0; page < length; page += PAGE)
            *(volatile uint32_t *)(area + page) = (uint32_t)page ^ 42;
        heap_snapshot("volume-touched", area, length, length);
        for (size_t page = 0; page < length; page += PAGE)
            REQUIRE(*(volatile uint32_t *)(area + page) == ((uint32_t)page ^ 42));
        heap_reclaim(area, length);
        check_protection(area, length, VM_PROT_NONE);
        heap_snapshot("volume-reclaimed", area, length, 0);
    }
}

static void run_arena(uintptr_t base, int64_t reserve_resident, bool full)
{
    REQUIRE(reserve_resident < COMMIT);
    task_vm_info_data_t reserved = footprint();
    validate(base);
    task_vm_info_data_t touched = footprint();
    printf("arena\t%" PRIu64 "\tresident_reserved_delta=%" PRId64 "\tresident_touched_delta=%" PRId64
           "\treserved_bytes=%" PRIu64 "\ttouched_bytes=%d\tOK\n", base / WINDOW * 4,
           reserve_resident, (int64_t)touched.resident_size - (int64_t)reserved.resident_size, WINDOW, COMMIT);
    if (full) {
        protection_faults(base);
        patch_owned_fixture(base);
        heap_validate_fragmentation(base);
        heap_validate_gc_model(base);
        memory_volumes(base);
    }
    const size_t base_size = 256 << 10;
    benchmark(base, base_size, DEPENDENT, 1, false);
    benchmark(base, base_size, INDEPENDENT, 1, false);
    benchmark(base, base_size, CONCURRENT, 2, false);
    benchmark(base, base_size, PRESSURE, 1, false);
    if (full) {
        for (size_t i = 0; i < 5; ++i) {
            size_t bytes = volumes[i];
            if (bytes > COMMIT)
                REQUIRE(mprotect((void *)(base + PAGE + COMMIT), bytes - COMMIT, PROT_READ | PROT_WRITE) == 0);
            benchmark(base, bytes, DEPENDENT, 1, false);
            benchmark(base, bytes, INDEPENDENT, 1, false);
        }
        for (size_t workers = 2; workers <= MAX_WORKERS; workers *= 2)
            benchmark(base, 1 << 20, CONCURRENT, workers, true);
    }
    release(base);
    printf("released\t%" PRIu64 "\tOK\n", base / WINDOW * 4);
    if (full)
        heap_snapshot("arena-released", 0, 0, 0);
}

int main(int argc, char **argv)
{
    REQUIRE(argc == 2);
    bool full = strcmp(argv[1], "full") == 0;
    REQUIRE(full || strcmp(argv[1], "alternate") == 0);
    REQUIRE(sysconf(_SC_PAGESIZE) == PAGE);
    int translated = 0;
    size_t size = sizeof(translated);
    REQUIRE(sysctlbyname("sysctl.proc_translated", &translated, &size, NULL, 0) == 0 || errno == ENOENT);
    REQUIRE(translated == 0);
    int qos = pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);

    if (full) {
        printf("meta\tpage=%d\tgroups=%d\tsamples=%d\tqos_status=%d\n", PAGE, GROUPS, SAMPLES, qos);
        printf("object-layout\tcompact-slot=%zu\tnative-slot=%zu\tpaired-node=%zu\n",
               sizeof(uint32_t), sizeof(uintptr_t), sizeof(struct Node));
        printf("memory-fields\tphase\tworkers\tscope_bytes\twritable_bytes\tvirtual_bytes\tresident_bytes"
               "\tphys_footprint_bytes\tpeak_resident_bytes\tpeak_footprint_bytes\tvm_regions"
               "\tregion_resident_pages\tregion_private_dirty_pages\n");
        heap_snapshot("arena-before", 0, 0, 0);
        task_vm_info_data_t before = footprint();
        uintptr_t base = reserve(0);
        printf("anywhere\tbase=0x%" PRIxPTR "\taligned=yes\n", base);
        if (base != UINT64_C(0x7000000000)) {
            release(base);
            base = reserve(UINT64_C(0x7000000000));
        }
        task_vm_info_data_t reserved = footprint();
        heap_snapshot("arena-reserved", base, WINDOW, 0);
        run_arena(base, (int64_t)reserved.resident_size - (int64_t)before.resident_size, true);
    } else {
        // Keep the first window occupied while asking Mach for two other aligned bases.
        uintptr_t anchor = reserve(UINT64_C(0x7000000000));
        task_vm_info_data_t before = footprint();
        uintptr_t first = reserve(0);
        task_vm_info_data_t middle = footprint();
        uintptr_t second = reserve(0);
        task_vm_info_data_t after = footprint();
        REQUIRE(first != second && first != anchor && second != anchor);
        release(anchor);
        run_arena(first, (int64_t)middle.resident_size - (int64_t)before.resident_size, false);
        run_arena(second, (int64_t)after.resident_size - (int64_t)middle.resident_size, false);
    }
}
