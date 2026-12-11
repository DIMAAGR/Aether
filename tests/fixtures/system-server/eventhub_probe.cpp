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
        hub.wake();
        if (!stage("EventHub original: wake notified", gated)) return 1;
    }
    return stage("EventHub original: destructor returned", gated) ? 0 : 1;
}
