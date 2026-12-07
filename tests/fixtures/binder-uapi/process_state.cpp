#include <binder/ProcessState.h>
#include <cstdio>
#include <cstring>

int main() {
    auto state = android::ProcessState::initWithDriver("/dev/binder");
    if (!state || strcmp(state->getDriverName().c_str(), "/dev/binder") != 0) return 1;
    if (state != android::ProcessState::selfOrNull()) return 2;
    if (state->setThreadPoolMaxThreadCount(3) != android::OK) return 3;
    std::puts("binder-uapi: upstream ProcessState initialized and configured");
    return 0;
}
