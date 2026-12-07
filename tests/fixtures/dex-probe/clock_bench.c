#include <errno.h>
#include <stdint.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

enum { ITERATIONS = 200000, SAMPLES = 7 };

static uint64_t nano(struct timespec stamp) {
    return (uint64_t)stamp.tv_sec * UINT64_C(1000000000) + (uint64_t)stamp.tv_nsec;
}

static uint64_t now(void) {
    struct timespec stamp;
    if (clock_gettime(CLOCK_MONOTONIC, &stamp)) _exit(10);
    return nano(stamp);
}

static uint64_t loop(clockid_t clock, int control, int count) {
    struct timespec stamp = {0, 0};
    uint64_t start = now();
    for (int i = 0; i < count; i++) {
        // Equal loop structure and destination in both cases.
        if (!control && clock_gettime(clock, &stamp)) _exit(11);
        __asm__ volatile("" : : "m"(stamp) : "memory");
    }
    return now() - start;
}

static char *decimal(char *at, uint64_t number) {
    char digits[20];
    unsigned length = 0;
    do {
        digits[length++] = (char)('0' + number % 10);
        number /= 10;
    } while (number);
    while (length) *at++ = digits[--length];
    return at;
}

static void report_sample(clockid_t clock, int sample, uint64_t control, uint64_t measured) {
    char line[96];
    char *at = decimal(line, (unsigned)clock);
    *at++ = '\t';
    at = decimal(at, (unsigned)sample);
    *at++ = '\t';
    at = decimal(at, ITERATIONS);
    *at++ = '\t';
    at = decimal(at, control);
    *at++ = '\t';
    at = decimal(at, measured);
    *at++ = '\n';
    if (write(STDOUT_FILENO, line, at - line) != at - line) _exit(12);
}

void inspect_entry(const uintptr_t *entry_stack) {
    if (entry_stack[0] > 1) {
        if (entry_stack[0] > 2) {
            errno = 0;
            long status = syscall(1023);
            _exit(status == -1 && errno == ENOSYS ? 0 : 17);
        }
        static const clockid_t invalid[] = {10, INT32_MAX, -1};
        for (unsigned i = 0; i < sizeof invalid / sizeof invalid[0]; ++i) {
            errno = 0;
            long status = syscall(SYS_clock_gettime, invalid[i], (void *)(uintptr_t)1);
            if (status != -1 || errno != EINVAL) _exit(13);
        }
        _exit(0);
    }
    static const clockid_t clocks[] = {
        CLOCK_REALTIME, CLOCK_MONOTONIC, CLOCK_PROCESS_CPUTIME_ID,
        CLOCK_THREAD_CPUTIME_ID, CLOCK_MONOTONIC_COARSE, CLOCK_BOOTTIME,
    };
    for (unsigned i = 0; i < sizeof clocks / sizeof clocks[0]; i++) {
        const clockid_t clock = clocks[i];
        struct {
            uint64_t head;
            struct timespec stamp;
            uint64_t tail;
        } observed = {0xabcd, {-1, -1}, 0xef01};
        if (syscall(SYS_clock_gettime, clock, &observed.stamp) != 0
            || observed.stamp.tv_sec < 0 || observed.stamp.tv_nsec < 0
            || observed.stamp.tv_nsec >= 1000000000
            || observed.head != 0xabcd || observed.tail != 0xef01) _exit(14);
        struct timespec first = observed.stamp;
        if (clock_gettime(clock, &observed.stamp) != 0
            || (clock != CLOCK_REALTIME && nano(observed.stamp) < nano(first))) _exit(15);
        errno = 0;
        if (syscall(SYS_clock_gettime, clock, (void *)(uintptr_t)1) != -1 || errno != EFAULT)
            _exit(16);
        (void)loop(clock, 0, 4096);
        for (int sample = 0; sample < SAMPLES; sample++) {
            uint64_t control, measured;
            if (sample % 2 == 0) {
                control = loop(clock, 1, ITERATIONS);
                measured = loop(clock, 0, ITERATIONS);
            } else {
                measured = loop(clock, 0, ITERATIONS);
                control = loop(clock, 1, ITERATIONS);
            }
            report_sample(clock, sample, control, measured);
        }
    }
    _exit(0);
}
