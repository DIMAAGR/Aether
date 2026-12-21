/* Owned process observation of Darwin RUSAGE_INFO_V6, no external target. */
#include <assert.h>
#include <errno.h>
#include <inttypes.h>
#include <libproc.h>
#include <stddef.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static void send_byte(int fd, char byte) {
    assert(write(fd, &byte, 1) == 1);
}

static char receive_byte(int fd) {
    char byte = 0;
    assert(read(fd, &byte, 1) == 1);
    return byte;
}

static uint64_t monotonic_ns(void) {
    struct timespec now;
    assert(clock_gettime(CLOCK_MONOTONIC, &now) == 0);
    return (uint64_t)now.tv_sec * UINT64_C(1000000000) + (uint64_t)now.tv_nsec;
}

static void child(int commands, int results) {
    send_byte(results, 'r');
    assert(receive_byte(commands) == 'b');
    const uint64_t deadline = monotonic_ns() + UINT64_C(100000000);
    volatile uint64_t checksum = 1;
    do {
        for (unsigned i = 0; i < 4096; i++)
            checksum = checksum * UINT64_C(6364136223846793005) + 1;
    } while (monotonic_ns() < deadline);
    send_byte(results, checksum ? 'd' : 'z');
    assert(receive_byte(commands) == 'q');
    _exit(0);
}

static int sample(pid_t pid, const char *label, struct rusage_info_v6 *out) {
    *out = (struct rusage_info_v6){0};
    errno = 0;
    int code = proc_pid_rusage(pid, RUSAGE_INFO_V6, (rusage_info_t *)out);
    int error = errno;
    printf("%s v6 status=%d errno=%d\n", label, code, error);
    if (code != 0)
        return 0;
    struct rusage_info_v2 v2 = {0};
    assert(proc_pid_rusage(pid, RUSAGE_INFO_V2, (rusage_info_t *)&v2) == 0);
    assert(out->ri_proc_start_abstime > 0 && out->ri_proc_start_abstime == v2.ri_proc_start_abstime);
    assert(out->ri_user_time <= v2.ri_user_time);
    printf("%s start=%" PRIu64 " user=%" PRIu64 " system=%" PRIu64
           " idle_wakeups=%" PRIu64 " interrupt_wakeups=%" PRIu64
           " energy_nj=%" PRIu64 " penergy_nj=%" PRIu64 " flags=%" PRIu64 "\n",
           label, out->ri_proc_start_abstime, out->ri_user_time, out->ri_system_time,
           out->ri_pkg_idle_wkups, out->ri_interrupt_wkups,
           out->ri_energy_nj, out->ri_penergy_nj, out->ri_flags);
    return 1;
}

int main(void) {
    printf("v2_size=%zu v6_size=%zu flavor=%u energy_offset=%zu penergy_offset=%zu flags_offset=%zu\n",
           sizeof(struct rusage_info_v2), sizeof(struct rusage_info_v6), (unsigned)RUSAGE_INFO_V6,
           offsetof(struct rusage_info_v6, ri_energy_nj), offsetof(struct rusage_info_v6, ri_penergy_nj),
           offsetof(struct rusage_info_v6, ri_flags));
    int commands[2], results[2];
    assert(pipe(commands) == 0 && pipe(results) == 0);
    pid_t pid = fork();
    assert(pid >= 0);
    if (!pid) {
        close(commands[1]); close(results[0]);
        child(commands[0], results[1]);
    }
    close(commands[0]); close(results[1]);
    assert(receive_byte(results[0]) == 'r');
    struct rusage_info_v6 start, idle, busy;
    int supported = sample(pid, "start", &start);
    struct timespec delay = {.tv_nsec = 50000000};
    assert(nanosleep(&delay, NULL) == 0);
    supported &= sample(pid, "idle", &idle);
    send_byte(commands[1], 'b');
    assert(receive_byte(results[0]) == 'd');
    supported &= sample(pid, "busy", &busy);
    send_byte(commands[1], 'q');
    close(commands[1]); close(results[0]);
    int status;
    assert(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 0);
    if (!supported) {
        puts("energy unavailable; child collected");
        return 2;
    }
    assert(start.ri_proc_start_abstime == idle.ri_proc_start_abstime &&
           idle.ri_proc_start_abstime == busy.ri_proc_start_abstime);
    assert(busy.ri_user_time > idle.ri_user_time);
    assert(start.ri_energy_nj <= idle.ri_energy_nj && idle.ri_energy_nj <= busy.ri_energy_nj);
    assert(start.ri_penergy_nj <= idle.ri_penergy_nj && idle.ri_penergy_nj <= busy.ri_penergy_nj);
    printf("idle_delta_nj=%" PRIu64 " busy_delta_nj=%" PRIu64 " child collected\n",
           idle.ri_energy_nj - start.ri_energy_nj, busy.ri_energy_nj - idle.ri_energy_nj);
    return 0;
}
