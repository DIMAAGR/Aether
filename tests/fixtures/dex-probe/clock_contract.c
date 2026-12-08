#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <sys/auxv.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>

static volatile sig_atomic_t resumed;

static void on_fault(int signal, siginfo_t *info, void *context) {
    ucontext_t *uc = context;
    resumed = signal == SIGSEGV && info->si_addr == NULL;
    uc->uc_mcontext.pc += 4;
}

static int valid(struct timespec value) {
    return value.tv_sec >= 0 && value.tv_nsec >= 0 && value.tv_nsec < 1000000000;
}

void inspect_entry(void) {
#ifndef AETHER_DIAGNOSTIC_CLOCK_CONTRACT
    if (getauxval(AT_CLKTCK) != 100 || sysconf(_SC_CLK_TCK) != 100) _exit(27);
    static const char ticks[] = "clock_ticks: AT_CLKTCK=100 sysconf=100\n";
    if (write(STDOUT_FILENO, ticks, sizeof ticks - 1) != sizeof ticks - 1) _exit(28);
#endif
    struct {
        uint64_t head;
        struct timespec value;
        uint64_t tail;
    } guarded = {0xabcd, {-1, -1}, 0xef01};
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &guarded.value) != 0 ||
        !valid(guarded.value) || guarded.head != 0xabcd || guarded.tail != 0xef01) _exit(10);
    const struct timespec before = guarded.value;
    errno = 0;
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID, (struct timespec *)(uintptr_t)1) != -1 ||
        errno != EFAULT) _exit(11);

#ifdef AETHER_DIAGNOSTIC_CLOCK_CONTRACT
    static const clockid_t invalid[] = {10, INT32_MAX, -1};
    for (unsigned i = 0; i < sizeof invalid / sizeof invalid[0]; ++i) {
        errno = 0;
        if (clock_gettime(invalid[i], (struct timespec *)(uintptr_t)1) != -1 ||
            errno != EINVAL) _exit(19);
    }
#endif
    const size_t size = 2 * 16384;
#ifdef AETHER_DIAGNOSTIC_CLOCK_CONTRACT
    unsigned char *area = mmap(NULL, size, PROT_READ | PROT_WRITE,
                               MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (area == MAP_FAILED) _exit(20);
    struct timespec *split = (struct timespec *)(area + 16384 - 8);
    if (clock_gettime(CLOCK_MONOTONIC, split) || !valid(*split)) _exit(21);
    const time_t seconds = split->tv_sec;
    if (mprotect(area + 16384, 16384, PROT_READ)) _exit(22);
    if (clock_gettime(CLOCK_MONOTONIC, split) != -1 || errno != EFAULT ||
        split->tv_sec != seconds) _exit(23);
    if (munmap(area + 16384, 16384)) _exit(24);
    if (clock_gettime(CLOCK_MONOTONIC, split) != -1 || errno != EFAULT ||
        split->tv_sec != seconds) _exit(25);
    if (munmap(area, 16384)) _exit(26);
#endif
    void *stack = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (stack == MAP_FAILED) _exit(12);
    stack_t alt = {.ss_sp = stack, .ss_size = size};
    // Linux ARM64 UAPI. Without SA_RESTORER the reference kernel chooses its
    // vDSO restorer, and Aether resumes through the Darwin signal frame.
    const struct {
        void (*handler)(int, siginfo_t *, void *);
        unsigned long flags;
        void (*restorer)(void);
        uint64_t mask;
    } action = {.handler = on_fault, .flags = SA_SIGINFO | SA_ONSTACK};
    if (sigaltstack(&alt, NULL) || syscall(SYS_rt_sigaction, SIGSEGV, &action, NULL, 8)) _exit(13);
    // Deliberate guest fault between the two successful observations.
    __asm__ volatile("mov x9, #0\n\tldr xzr, [x9]" ::: "x9", "memory");
    if (resumed != 1) _exit(14);

    for (volatile unsigned i = 0; i != 1000000; i++) {}
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &guarded.value) != 0 ||
        !valid(guarded.value) || guarded.head != 0xabcd || guarded.tail != 0xef01 ||
        guarded.value.tv_sec < before.tv_sec ||
        (guarded.value.tv_sec == before.tv_sec && guarded.value.tv_nsec <= before.tv_nsec)) _exit(15);

    uintptr_t vdso = getauxval(AT_SYSINFO_EHDR);
    if (vdso != 0) {
#ifdef AETHER_DIAGNOSTIC_CLOCK_CONTRACT
        static const char site[] = "clock_route: diagnostic ELF via AT_SYSINFO_EHDR\n";
#else
        // Offset taken from the DEX trace against the locked reference image.
        if (*(const uint32_t *)(vdso + 0x418) != UINT32_C(0xd4000001)) _exit(16);
        static const char site[] = "clock_route: vDSO +0x418 svc #0\n";
#endif
        if (write(STDOUT_FILENO, site, sizeof site - 1) != sizeof site - 1) _exit(17);
    } else {
        static const char site[] = "clock_route: no AT_SYSINFO_EHDR\n";
        if (write(STDOUT_FILENO, site, sizeof site - 1) != sizeof site - 1) _exit(17);
    }
    static const char result[] = "clock_cpu: 0 EFAULT timespec=16 canaries=ok advance=ok signal=resumed\n";
    if (write(STDOUT_FILENO, result, sizeof result - 1) != sizeof result - 1) _exit(18);
    _exit(0);
}
