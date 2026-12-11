// The profiles of the original libprocessgroup, for the reference Android.
#include <dlfcn.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>

#include "scheduler_profiles.h"

static int (*set_cpuset)(int, int);
static int (*set_sched)(int, int);
static atomic_int peer_tid;
static atomic_int release_peer;

static long cpuset(long tid, int group) { return set_cpuset((int)tid, group); }
static long sched(long tid, int group) { return set_sched((int)tid, group); }

static void *peer(void *unused) {
    (void)unused;
    atomic_store(&peer_tid, gettid());
    while (!atomic_load(&release_peer)) usleep(1000);
    return NULL;
}

int main(void) {
    void *library = dlopen("libprocessgroup.so", RTLD_NOW);
    if (!library) return 1;
    set_cpuset = (int (*)(int, int))dlsym(library, "set_cpuset_policy");
    set_sched = (int (*)(int, int))dlsym(library, "set_sched_policy");
    pthread_t thread;
    if (!set_cpuset || !set_sched || pthread_create(&thread, NULL, peer, NULL) != 0) return 2;
    while (!atomic_load(&peer_tid)) usleep(1000);
    scheduler_profiles(cpuset, sched, atomic_load(&peer_tid));
    atomic_store(&release_peer, 1);
    return pthread_join(thread, NULL) == 0 ? 0 : 3;
}
