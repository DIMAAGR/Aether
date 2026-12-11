#include <errno.h>
#include <stdio.h>
#include <sys/timerfd.h>
#include <time.h>
#include <unistd.h>

int main(void) {
    int mono = timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK | TFD_CLOEXEC);
    if (mono < 0 || close(mono) < 0) return 1;
    const clockid_t wake_clocks[] = {CLOCK_REALTIME_ALARM, CLOCK_BOOTTIME_ALARM};
    for (size_t i = 0; i < sizeof(wake_clocks) / sizeof(wake_clocks[0]); i++) {
        int fd = timerfd_create(wake_clocks[i], TFD_TIMER_ABSTIME);
        if (fd >= 0 || errno != EINVAL) {
            fprintf(stderr, "invalid flags for clock=%d returned %d errno=%d\n", wake_clocks[i], fd, errno);
            if (fd >= 0) close(fd);
            return 2;
        }
        fd = timerfd_create(wake_clocks[i], TFD_NONBLOCK);
        if (fd >= 0 || errno != EPERM) {
            fprintf(stderr, "clock=%d returned %d errno=%d\n", wake_clocks[i], fd, errno);
            if (fd >= 0) close(fd);
            return 2;
        }
    }
    puts("timerfd: monotonic accepted, invalid flags rejected, both wakeup clocks denied with EPERM");
    return 0;
}
