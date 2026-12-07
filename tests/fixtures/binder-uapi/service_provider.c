// Isolated endpoint for the inherited BBinder ping contract.
#include <android/binder_ibinder.h>
#include <android/binder_status.h>
#include <stdio.h>

// This platform entry point is exported by the pinned Android 15 libbinder_ndk.
extern binder_status_t AServiceManager_addService(AIBinder *, const char *) __attribute__((weak));
extern void ABinderProcess_joinThreadPool(void) __attribute__((weak));


static void *create(void *owner) {
    return owner;
}

static void destroy(void *owner) {
    (void)owner;
}

static binder_status_t transact(AIBinder *binder, transaction_code_t code,
                                const AParcel *input, AParcel *output) {
    (void)binder;
    (void)code;
    (void)input;
    (void)output;
    return STATUS_UNKNOWN_TRANSACTION;
}

int main(void) {
    if (!AServiceManager_addService || !ABinderProcess_joinThreadPool) return 5;
    AIBinder_Class *contract = AIBinder_Class_define(
        "dev.aether.fixture.PingEndpoint", create, destroy, transact);
    if (!contract) return 1;
    AIBinder *service = AIBinder_new(contract, NULL);
    if (!service) return 2;
    binder_status_t status = AServiceManager_addService(service, "activity");
    if (status != STATUS_OK) {
        fprintf(stderr, "fixture provider addService status=%d\n", status);
        AIBinder_decStrong(service);
        return 3;
    }
    puts("binder-provider: registered upstream Binder endpoint");
    fflush(stdout);
    ABinderProcess_joinThreadPool();
    AIBinder_decStrong(service);
    return 4;
}
