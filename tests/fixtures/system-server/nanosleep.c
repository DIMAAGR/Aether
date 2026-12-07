#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static int64_t nanos(const struct timespec stamp) {
    return stamp.tv_sec * INT64_C(1000000000) + stamp.tv_nsec;
}

int main(void) {
    struct timespec timeout = {.tv_sec = -1};
    if (syscall(SYS_nanosleep, &timeout, NULL) != -1 || errno != EINVAL) return 1;
    timeout = (struct timespec){.tv_nsec = 1000000000};
    if (syscall(SYS_nanosleep, &timeout, NULL) != -1 || errno != EINVAL) return 2;
    if (syscall(SYS_nanosleep, (void *)(uintptr_t)1, NULL) != -1 || errno != EFAULT) return 3;

    struct timespec before, after;
    timeout = (struct timespec){.tv_nsec = 2000000};
    if (clock_gettime(CLOCK_MONOTONIC, &before) != 0 ||
        syscall(SYS_nanosleep, &timeout, &timeout) != 0 ||
        clock_gettime(CLOCK_MONOTONIC, &after) != 0 ||
        nanos(after) - nanos(before) < nanos(timeout) ||
        timeout.tv_sec != 0 || timeout.tv_nsec != 2000000) return 4;

    timeout = (struct timespec){0};
    if (syscall(SYS_nanosleep, &timeout, (void *)(uintptr_t)1) != 0) return 5;
    puts("nanosleep: relative wait, preserved remainder, EINVAL, EFAULT");
    return 0;
}
