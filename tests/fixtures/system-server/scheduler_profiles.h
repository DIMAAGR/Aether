// The result of every profile on the calling thread, on a live peer and on a
// thread that does not exist. Both sides of the differential print the same.
#pragma once
#include <limits.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

typedef long (*Profile)(long tid, int group);

static void scheduler_profiles(Profile cpuset, Profile group, long peer) {
    const Profile profiles[] = {cpuset, group};
    const char *const names[] = {"cpuset", "group"};
    const struct {
        const char *name;
        long tid;
    } targets[] = {{"own", syscall(SYS_gettid)}, {"peer", peer}, {"absent", INT_MAX}};
    for (int kind = 0; kind < 2; kind++)
        for (int policy = -1; policy <= 7; policy++)
            for (int target = 0; target < 3; target++)
                printf("profile: %s %d %s %s\n", names[kind], policy, targets[target].name,
                       profiles[kind](targets[target].tid, policy) == 0 ? "taken" : "refused");
}
