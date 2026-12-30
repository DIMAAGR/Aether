// Opt-in external Darwin sampler. Never write thread handles, names or arguments.
// A slot is local to a PID and can be reused if the kernel reuses a handle.
#include <fcntl.h>
#include <libproc.h>
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <sys/resource.h>
#include <errno.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern char **environ;
enum { PROCESSES = 64, THREADS = 256 };
static struct {
    pid_t pid;
    uint64_t handles[THREADS];
    int count;
} slots[PROCESSES];
static int owners;
static unsigned lost;
static mach_timebase_info_data_t timebase;

static void threads(FILE *out, pid_t pid) {
    int owner = 0;
    while (owner < owners && slots[owner].pid != pid) owner++;
    if (owner == PROCESSES) { lost++; return; }
    if (owner == owners) slots[owners++].pid = pid;
    uint64_t keys[THREADS];
    int bytes = proc_pidinfo(pid, PROC_PIDLISTTHREADS, 0, keys, sizeof keys);
    if (bytes <= 0 || bytes == sizeof keys) lost++;
    int states[THREADS] = {0};
    for (int i = 0; i < bytes / (int)sizeof *keys; i++) {
        struct proc_threadinfo info;
        if (proc_pidinfo(pid, PROC_PIDTHREADINFO, keys[i], &info, sizeof info) != sizeof info) {
            lost++;
            continue;
        }
        int j = 0;
        while (j < slots[owner].count && slots[owner].handles[j] != keys[i]) j++;
        if (j == THREADS) { lost++; continue; }
        if (j == slots[owner].count) slots[owner].handles[slots[owner].count++] = keys[i];
        states[j] = info.pth_run_state;
    }
    for (int j = 0; j < slots[owner].count; j++) fprintf(out, "%s%d", j ? "," : "", states[j]);
}

static void sample(FILE *out, pid_t root) {
    pid_t tree[PROCESSES] = {root};
    int n = 1;
    fprintf(out, "[%llu,[", clock_gettime_nsec_np(CLOCK_UPTIME_RAW));
    for (int i = 0; i < n; i++) {
        fprintf(out, "%s[%d,[", i ? "," : "", tree[i]);
        threads(out, tree[i]);
        fprintf(out, "]]");
        pid_t children[PROCESSES];
        int count = proc_listchildpids(tree[i], children, sizeof children);
        if (count < 0 || count >= PROCESSES) lost++;
        for (int j = 0; j < count && j < PROCESSES; j++) {
            if (n == PROCESSES) { lost++; break; }
            if (children[j] > 0) tree[n++] = children[j];
        }
    }
    fprintf(out, "],[");
    // host_processor_info returns an out-of-line Mach allocation on success.
    processor_info_array_t data;
    mach_msg_type_number_t words;
    natural_t cpus;
    host_t host = mach_host_self();
    if (host_processor_info(host, PROCESSOR_CPU_LOAD_INFO, &cpus, &data, &words) == KERN_SUCCESS) {
        processor_cpu_load_info_t cpu = (processor_cpu_load_info_t)data;
        for (unsigned i = 0; i < cpus; i++) {
            natural_t *t = cpu[i].cpu_ticks;
            fprintf(out, "%s[%llu,%u]", i ? "," : "",
                    (uint64_t)t[CPU_STATE_USER] + t[CPU_STATE_SYSTEM] + t[CPU_STATE_NICE], t[CPU_STATE_IDLE]);
        }
        vm_deallocate(mach_task_self(), (vm_address_t)data, words * sizeof *data);
    } else lost++;
    mach_port_deallocate(mach_task_self(), host);
    // Keep the full scan envelope. Process counters are read sequentially.
    struct rusage_info_v2 usage[PROCESSES] = {0};
    for (int i = 0; i < n; i++) {
        if (proc_pid_rusage(tree[i], RUSAGE_INFO_V2, (rusage_info_t *)&usage[i])) {
            usage[i].ri_proc_start_abstime = 0;
            lost++;
        }
    }
    fprintf(out, "],%llu,[", clock_gettime_nsec_np(CLOCK_UPTIME_RAW));
    int written = 0;
    for (int i = 0; i < n; i++) {
        if (!usage[i].ri_proc_start_abstime) continue;
        __uint128_t ticks = (__uint128_t)usage[i].ri_user_time + usage[i].ri_system_time;
        uint64_t ns = ticks * timebase.numer / timebase.denom;
        fprintf(out, "%s[%d,%llu,%llu]", written++ ? "," : "", tree[i],
                usage[i].ri_proc_start_abstime, ns);
    }
    fprintf(out, "]]\n");
}

int main(int argc, char **argv) {
    if (argc < 3) return 64;
    if (mach_timebase_info(&timebase) != KERN_SUCCESS || !timebase.denom) return 71;
    int fd = open(argv[1], O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    if (fd < 0) return 73;
    FILE *out = fdopen(fd, "w");
    if (!out) return 74;
    pid_t child;
    if (posix_spawn(&child, argv[2], NULL, NULL, &argv[2], environ)) return 71;
    int status;
    pid_t result;
    unsigned remaining = 1500;
    for (;;) {
        result = waitpid(child, &status, remaining ? WNOHANG : 0);
        if (result < 0 && errno == EINTR) continue;
        if (result != 0) break;
        sample(out, child);
        remaining--;
        usleep(20000);
    }
    fprintf(stderr, "observer incomplete reads: %u\n", lost);
    if (result < 0 || ferror(out) || fclose(out)) return 74;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}
