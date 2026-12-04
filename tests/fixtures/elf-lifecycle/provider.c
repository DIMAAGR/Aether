#include <stdint.h>

typedef int64_t (*report_fn)(int64_t);

static int64_t trace;
static report_fn report;

// Cada inicializador acrescenta um dígito: a ordem fica no valor final.
__attribute__((visibility("default")))
int64_t aether_lifecycle_record(int64_t step) {
    trace = trace * 10 + step;
    return trace;
}

// Guarda o callback do host para o finalizador e devolve a ordem observada.
__attribute__((visibility("default")))
int64_t aether_lifecycle_observe(report_fn callback) {
    report = callback;
    return trace;
}

// O linker do Android entrega argc, argv e envp aos inicializadores.
__attribute__((constructor))
static void provider_init(int argc, char **argv, char **envp) {
    aether_lifecycle_record(argc > 0 && argv && argv[0] && envp ? 1 : 9);
}

__attribute__((destructor))
static void provider_fini(void) {
    if (report) report(6);
}
