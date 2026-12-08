// Independent observer for the bootstrap service's Binder lifetime.
#include <android/binder_ibinder.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

extern AIBinder* AServiceManager_checkService(const char*) __attribute__((weak));

int main(int argc, char** argv) {
    if (argc != 2 || !AServiceManager_checkService) return 2;
    const bool ping = strcmp(argv[1], "ping") == 0;
    const bool expected = ping || strcmp(argv[1], "active") == 0;
    if (!expected && strcmp(argv[1], "revoked") != 0) return 2;
    AIBinder* service = AServiceManager_checkService("power");
    if (!service) {
        puts("power service absent");
        return expected ? 3 : 0;
    }
    if (!ping) {
        AIBinder_decStrong(service);
        puts("power service registered");
        return expected ? 0 : 4;
    }
    binder_status_t result = AIBinder_ping(service);
    AIBinder_decStrong(service);
    printf("power service ping=%d\n", result);
    return expected && result == STATUS_OK ? 0 : 4;
}
