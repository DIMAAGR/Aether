#include <errno.h>
#include <stdio.h>
#include <stdint.h>
#include <sys/epoll.h>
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
    int ep = epoll_create1(EPOLL_CLOEXEC);
    if (ep < 0) return 3;
    int rtc = timerfd_create(CLOCK_REALTIME, TFD_NONBLOCK);
    int elapsed = timerfd_create(CLOCK_BOOTTIME, TFD_NONBLOCK);
    struct epoll_event event = {.events = EPOLLIN, .data.u32 = 5};
    if (epoll_ctl(ep, EPOLL_CTL_ADD, rtc, &event)) return 4;
    event.data.u32 = 2;
    if (epoll_ctl(ep, EPOLL_CTL_ADD, elapsed, &event)) return 5;
    struct itimerspec zero = {0}, next = {0}, left;
    if (timerfd_settime(rtc, TFD_TIMER_ABSTIME | TFD_TIMER_CANCEL_ON_SET, &zero, NULL)) return 6;
    uint64_t count;
    if (read(rtc, &count, sizeof count) != -1 || errno != EAGAIN) return 7;
    if (clock_gettime(CLOCK_BOOTTIME, &next.it_value)) return 8;
    next.it_value.tv_sec += 60;
    if (timerfd_settime(elapsed, TFD_TIMER_ABSTIME, &next, NULL) ||
        timerfd_gettime(elapsed, &left) || left.it_value.tv_sec <= 0 ||
        left.it_value.tv_sec > 60 || left.it_interval.tv_sec || left.it_interval.tv_nsec) return 9;
    if (timerfd_settime(elapsed, TFD_TIMER_ABSTIME, &zero, NULL) ||
        timerfd_gettime(elapsed, &left) || left.it_value.tv_sec || left.it_value.tv_nsec ||
        epoll_wait(ep, &event, 1, 0)) return 10;
    next.it_value.tv_sec = 0;
    next.it_value.tv_nsec = 1;
    if (timerfd_settime(elapsed, TFD_TIMER_ABSTIME, &next, NULL) ||
        epoll_wait(ep, &event, 1, 1000) != 1 || event.data.u32 != 2 ||
        read(elapsed, &count, sizeof count) != sizeof count || count != 1) return 11;
    if (read(elapsed, &count, sizeof count) != -1 || errno != EAGAIN) return 12;
    if (close(elapsed) || close(rtc) || close(ep)) return 13;
    puts("timerfd: clock change watch idle, boottime query, disarm, rearm and single expiration via epoll");
    return 0;
}
