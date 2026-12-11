// The Android reference uses libgui's stock DisplayEventReceiver and SurfaceFlinger.
#include <gui/DisplayEventReceiver.h>
#include <poll.h>
#include <stdio.h>
#include <time.h>

using android::DisplayEventReceiver;
using Source = android::gui::ISurfaceComposer::VsyncSource;

static int64_t monotonicNs(clockid_t clock = CLOCK_MONOTONIC) {
    timespec now{};
    if (clock_gettime(clock, &now) != 0) return -1;
    return now.tv_sec * 1000000000LL + now.tv_nsec;
}

// A hotplug on connection is normal. Only a VSync pulse satisfies the check.
static int nextPulse(DisplayEventReceiver& receiver, int waitMs, DisplayEventReceiver::Event& pulse) {
    const int64_t end = monotonicNs() + waitMs * 1000000LL;
    for (;;) {
        DisplayEventReceiver::Event pending[8];
        const auto count = receiver.getEvents(pending, 8);
        if (count < 0) return -1;
        for (int i = 0; i < count; ++i) {
            if (pending[i].header.type == DisplayEventReceiver::DISPLAY_EVENT_VSYNC) {
                pulse = pending[i];
                return 1;
            }
        }
        const auto remaining = end - monotonicNs();
        if (remaining <= 0) return 0;
        pollfd fd{receiver.getFd(), POLLIN, 0};
        if (poll(&fd, 1, (remaining + 999999) / 1000000) < 0) return -1;
    }
}

int main() {
    DisplayEventReceiver app(Source::eVsyncSourceApp);
    DisplayEventReceiver compositor(Source::eVsyncSourceSurfaceFlinger);
    if (app.initCheck() || compositor.initCheck()) {
        printf("init app=%d compositor=%d\n", app.initCheck(), compositor.initCheck());
        return 2;
    }
    DisplayEventReceiver::Event appPulse, compositorPulse;
    const auto idle = monotonicNs(CLOCK_THREAD_CPUTIME_ID);
    if (nextPulse(app, 100, appPulse) || nextPulse(compositor, 100, compositorPulse)) return 3;
    printf("idle quiet thread_cpu_ns=%lld\n", (long long)(monotonicNs(CLOCK_THREAD_CPUTIME_ID) - idle));
    int64_t previous = 0;
    for (int i = 0; i < 5; ++i) {
        const auto requested = monotonicNs();
        if (app.requestNextVsync() || compositor.requestNextVsync() ||
            nextPulse(app, 1000, appPulse) != 1 ||
            nextPulse(compositor, 1000, compositorPulse) != 1) return 4;
        const auto received = monotonicNs();
        const auto time = appPulse.header.timestamp;
        const auto interval = appPulse.vsync.vsyncData.frameInterval;
        const auto compositorTime = compositorPulse.header.timestamp;
        if (time <= previous || time > received || compositorTime > received || interval <= 0) return 5;
        printf("pulse count=%u interval=%lld request_latency_ns=%lld app_vs_compositor_ns=%lld\n",
               appPulse.vsync.count, (long long)interval, (long long)(received - requested),
               (long long)(time - compositorTime));
        previous = time;
    }
    {
        DisplayEventReceiver canceled(Source::eVsyncSourceApp);
        if (canceled.initCheck() || canceled.requestNextVsync()) return 6;
    }
    if (app.requestNextVsync() || nextPulse(app, 1000, appPulse) != 1) return 7;
    if (nextPulse(app, 100, appPulse) || nextPulse(compositor, 100, compositorPulse)) return 8;
    puts("one-shot ordering concurrency cancel idle ok");
}
