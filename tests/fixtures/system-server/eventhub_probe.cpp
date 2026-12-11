// Construct and tear down the EventHub from the reference libinputreader.so.
#include "EventHub.h"

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <linux/capability.h>
#include <sys/prctl.h>
#include <unistd.h>

static bool stage(const char* message, bool gated) {
    std::puts(message);
    char go;
    return std::fflush(stdout) == 0 &&
            (!gated || (read(STDIN_FILENO, &go, 1) == 1 && go == 'G'));
}

static bool scan(android::EventHub& hub, bool headless) {
    bool virtualKeyboard = false;
    for (int batch = 0; batch < 16; ++batch) {
        for (const auto& event : hub.getEvents(0)) {
            if (event.type == android::EventHubInterface::DEVICE_ADDED) {
                const auto device = hub.getDeviceIdentifier(event.deviceId);
                if (device.name == "Virtual" && device.uniqueId == "<virtual>") {
                    virtualKeyboard = true;
                } else if (headless) {
                    std::fprintf(stderr, "unexpected headless input device: %s\n", device.name.c_str());
                    return false;
                }
            }
            if (event.type == android::EventHubInterface::FINISHED_DEVICE_SCAN) {
                return virtualKeyboard;
            }
        }
    }
    return false;
}

int main(int argc, char** argv) {
    const bool gated = argc == 2 && std::strcmp(argv[1], "gated") == 0;
    const int bound = prctl(PR_CAPBSET_READ, CAP_BLOCK_SUSPEND, 0, 0, 0);
    if (bound < 0 || (gated && bound != 0) ||
        prctl(PR_CAPBSET_READ, 256, 0, 0, 0) != -1 || errno != EINVAL) {
        std::perror("capability bounding set");
        return 1;
    }
    {
        android::EventHub hub;
        if (!stage("EventHub original: constructor returned", gated)) return 1;
        if (!scan(hub, gated) || !stage("EventHub original: scan found the virtual keyboard", gated)) {
            std::fputs("missing EventHub scan or virtual keyboard\n", stderr);
            return 1;
        }
        hub.wake();
        if (!stage("EventHub original: wake notified", gated)) return 1;
    }
    return stage("EventHub original: destructor returned", gated) ? 0 : 1;
}
