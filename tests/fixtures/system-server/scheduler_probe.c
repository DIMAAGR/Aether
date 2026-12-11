#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <unistd.h>

#include "scheduler_profiles.h"

enum {
    SET_THREAD_CPUSET = 0x41455443,
    SET_THREAD_GROUP = 0x41455453,
    BACKGROUND = 0,
    FOREGROUND = 1,
    TOP_APP = 5,
    REALTIME = 6,
};

static atomic_int peer_tid;
static atomic_int release_peer;
static int peer_result;

static long set_group(long tid, int group) {
    return syscall(SYS_prctl, SET_THREAD_GROUP, tid, group, 0, 0);
}

static long set_cpuset(long tid, int group) {
    return syscall(SYS_prctl, SET_THREAD_CPUSET, tid, group, 0, 0);
}

static int cpuset_denied(long tid, int group, int expected) {
    return set_cpuset(tid, group) == -1 && errno == expected;
}

static void *peer(void *unused) {
    (void)unused;
    long tid = syscall(SYS_gettid);
    peer_result = (syscall(SYS_getpriority, PRIO_PROCESS, 0) != 22 ||
                   set_group(tid, BACKGROUND) != 0);
    atomic_store(&peer_tid, (int)tid);
    while (!atomic_load(&release_peer)) sched_yield();
    peer_result |= syscall(SYS_getpriority, PRIO_PROCESS, 0) != 22;
    return NULL;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    long tid = syscall(SYS_gettid);
    if (strcmp(argv[1], "shell") == 0) {
        long before = syscall(SYS_getpriority, PRIO_PROCESS, 0);
        if (!cpuset_denied(tid, 2, EACCES) || set_group(tid, TOP_APP) != -1 || errno != EACCES ||
            syscall(SYS_setpriority, PRIO_PROCESS, tid, -2) != -1 || errno != EACCES ||
            syscall(SYS_getpriority, PRIO_PROCESS, 0) != before) return 3;
        puts("scheduler: unprivileged thread unchanged");
        return 0;
    }

    if (syscall(SYS_setpriority, PRIO_PROCESS, tid, -2) != 0 ||
        set_group(tid, TOP_APP) != 0) return 4;
    puts("scheduler: top-app ready");
    fflush(stdout);
    if (getchar() != '\n' || syscall(SYS_getpriority, PRIO_PROCESS, tid) != 22) return 9;
    if (set_group(tid, INT_MAX) != -1 || errno != EINVAL ||
        set_group(tid, REALTIME) != -1 || errno != EOPNOTSUPP ||
        set_group(INT_MAX, TOP_APP) != -1 || errno != ESRCH) return 5;
    pthread_t other;
    if (pthread_create(&other, NULL, peer, NULL) != 0) return 6;
    while (atomic_load(&peer_tid) == 0) sched_yield();
    int result = 0;
    scheduler_profiles(set_cpuset, set_group, atomic_load(&peer_tid));
    if (!cpuset_denied(INT_MAX, 2, ESRCH) || !cpuset_denied(tid, INT_MAX, EINVAL) ||
        !cpuset_denied(atomic_load(&peer_tid), INT_MAX, EINVAL) ||
        set_group(atomic_load(&peer_tid), BACKGROUND) != 0 ||
        syscall(SYS_getpriority, PRIO_PROCESS, atomic_load(&peer_tid)) != 22 ||
        set_group(tid, FOREGROUND) != 0 || set_group(tid, TOP_APP) != 0 ||
        syscall(SYS_setpriority, PRIO_PROCESS, tid, 3) != 0 ||
        syscall(SYS_getpriority, PRIO_PROCESS, tid) != 17) result = 7;
    atomic_store(&release_peer, 1);
    if (pthread_join(other, NULL) != 0 || peer_result) return 8;
    if (result != 0) return result;
    puts("scheduler: top-app, peer background, relative priority and validation");
    return 0;
}
