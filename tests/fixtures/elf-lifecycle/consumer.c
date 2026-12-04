#include <stdint.h>

typedef int64_t (*report_fn)(int64_t);

__attribute__((visibility("default"))) extern int64_t aether_lifecycle_record(int64_t);
__attribute__((visibility("default"))) extern int64_t aether_lifecycle_observe(report_fn);

// Ponteiros em RELRO, vinculados por ABS64 antes dos inicializadores (sem PLT).
static int64_t (*const record)(int64_t) = aether_lifecycle_record;
static int64_t (*const observe)(report_fn) = aether_lifecycle_observe;
static report_fn report;

static int64_t call_record(int64_t step) {
    return (*(int64_t (*const volatile *)(int64_t))&record)(step);
}

static int valid(int argc, char **argv, char **envp) {
    return argc > 0 && argv && argv[0] && envp;
}

// Prioridades distintas fixam a ordem dos dois slots de DT_INIT_ARRAY.
__attribute__((constructor(101)))
static void consumer_first(int argc, char **argv, char **envp) {
    call_record(valid(argc, argv, envp) ? 2 : 9);
}

__attribute__((constructor(102)))
static void consumer_second(int argc, char **argv, char **envp) {
    call_record(valid(argc, argv, envp) ? 3 : 9);
}

// DT_FINI_ARRAY roda em ordem inversa: 4 antes de 5.
__attribute__((destructor(101)))
static void consumer_last(void) {
    if (report) report(5);
}

__attribute__((destructor(102)))
static void consumer_early(void) {
    if (report) report(4);
}

__attribute__((visibility("default")))
int64_t aether_lifecycle(report_fn callback) {
    report = callback;
    return (*(int64_t (*const volatile *)(report_fn))&observe)(callback);
}
