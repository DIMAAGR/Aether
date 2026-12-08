// Independent observer for the bootstrap service's Binder lifetime.
#include <android/binder_ibinder.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

extern AIBinder* AServiceManager_checkService(const char*) __attribute__((weak));

int main(int argc, char** argv) {
    if (argc != 2 || !AServiceManager_checkService) return 2;
    const char* name = "power";
    const char* state = argv[1];
    if (strncmp(state, "display-", 8) == 0) {
        name = "display";
        state += 8;
    }
    const bool ping = strcmp(state, "ping") == 0;
    const bool expected = ping || strcmp(state, "active") == 0;
    if (!expected && strcmp(state, "revoked") != 0) return 2;
    AIBinder* service = AServiceManager_checkService(name);
    if (!service) {
        printf("%s service absent\n", name);
        return expected ? 3 : 0;
    }
    if (!ping) {
        AIBinder_decStrong(service);
        printf("%s service registered\n", name);
        return expected ? 0 : 4;
    }
    binder_status_t result = AIBinder_ping(service);
    AIBinder_decStrong(service);
    printf("%s service ping=%d\n", name, result);
    return expected && result == STATUS_OK ? 0 : 4;
}
