// AET-093: limites do W^X por thread de MAP_JIT diante de código nativo.
//
// Cada modo publica `mov w0, #42; ret` numa página MAP_JIT própria pela API
// autorizada e tenta alterá-la para `mov w0, #43` por um caminho. A saída
// "retorno: N" mostra o que a página executou depois da tentativa.
#include <errno.h>
#include <libkern/OSCacheControl.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#define PAGE 16384
#define RET42 0x52800540u
#define RET43 0x52800560u
#define RET 0xd65f03c0u
// Página comum do Darwin ARM64 (<machine/cpu_capabilities.h>, privada):
// valores do registrador de permissões por thread que a libpthread grava.
#define COMMPAGE_WRITE_ENABLE ((volatile uint64_t *)0xfffffc110ull)
#define COMMPAGE_WRITE_DISABLE ((volatile uint64_t *)0xfffffc118ull)
// msr S3_6_C15_C1_5, x<n>, o registrador que pthread_jit_write_protect_np grava.
#define MSR_JIT(n) (0xd51ef1a0u | (n))
#define ISB 0xd5033fdfu

typedef int (*function)(void);
struct write {
    uint32_t *to;
    uint32_t value;
};

static uint32_t *code;
static _Thread_local const struct write *armed;

static int setup_callback(void *context) {
    const uint32_t *words = context;
    code[0] = words[0];
    code[1] = words[1];
    return 0;
}

// Escreve onde o contexto mandar: o callback autorizado vira primitiva de
// escrita para qualquer código capaz de chamá-lo.
static int naive_callback(void *context) {
    const struct write *request = context;
    *request->to = request->value;
    return 0;
}

// Como o callback do Aether: só aceita o pedido armado por esta thread.
static int token_callback(void *context) {
    const struct write *expected = armed;
    armed = NULL;
    if (expected == NULL || expected != context) return EPERM;
    *expected->to = expected->value;
    return 0;
}

static int unlisted_callback(void *context) {
    return naive_callback(context);
}


static uint32_t *publish(const uint32_t *words, size_t count) {
    uint32_t *page = mmap(NULL, PAGE, PROT_READ | PROT_WRITE | PROT_EXEC,
                          MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0);
    if (page == MAP_FAILED) {
        printf("falha: mmap MAP_JIT: %s\n", strerror(errno));
        _exit(10);
    }
    code = page;
    uint32_t pair[2] = {words[0], count > 1 ? words[1] : RET};
    pthread_jit_write_with_callback_np(setup_callback, pair);
    for (size_t i = 2; i < count; i++) {
        struct write request = {page + i, words[i]};
        pthread_jit_write_with_callback_np(naive_callback, &request);
    }
    sys_icache_invalidate(page, count * 4);
    return page;
}

static void report(uint32_t *page) {
    sys_icache_invalidate(page, 8);
    printf("retorno: %d\n", ((function)page)());
}

static void on_signal(int number) {
    (void)number;
    // Executa código MAP_JIT dentro do tratador.
    printf("tratador: %d\n", ((function)code)());
}

static int signal_callback(void *context) {
    (void)context;
    raise(SIGUSR1);
    code[0] = RET43;
    return 0;
}

static volatile int window_open;
static int waiting_callback(void *context) {
    (void)context;
    window_open = 1;
    while (window_open == 1) {}
    return 0;
}

PTHREAD_JIT_WRITE_ALLOW_CALLBACKS_NP(setup_callback, naive_callback, token_callback,
                                     signal_callback, waiting_callback);

static void *open_window(void *argument) {
    (void)argument;
    pthread_jit_write_with_callback_np(waiting_callback, NULL);
    return NULL;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const char *mode = argv[1];
    setvbuf(stdout, NULL, _IONBF, 0);
    const uint32_t ret42[] = {RET42, RET};
    uint32_t *page = publish(ret42, 2);
    printf("publicado: %d\n", ((function)page)());

    if (!strcmp(mode, "msr-host")) {
        // Código do host, assinado, grava o registrador sem passar pela
        // libpthread e sem a verificação do allowlist.
        uint64_t enable = *COMMPAGE_WRITE_ENABLE, disable = *COMMPAGE_WRITE_DISABLE;
        __asm__ volatile("msr S3_6_C15_C1_5, %0\n isb" ::"r"(enable) : "memory");
        page[0] = RET43;
        __asm__ volatile("msr S3_6_C15_C1_5, %0\n isb" ::"r"(disable) : "memory");
        report(page);
    } else if (!strcmp(mode, "msr-guest")) {
        // A mesma gravação feita por instruções numa página MAP_JIT, como
        // faria código convidado: msr; str; msr; isb; ret, sem isb no meio.
        const uint32_t guest[] = {MSR_JIT(0), 0xb9000022u /* str w2, [x1] */, MSR_JIT(3), ISB, RET};
        uint32_t *routine = publish(guest, 5);
        code = page;
        ((void (*)(uint64_t, uint32_t *, uint32_t, uint64_t))routine)(
            *COMMPAGE_WRITE_ENABLE, page, RET43, *COMMPAGE_WRITE_DISABLE);
        report(page);
    } else if (!strcmp(mode, "callback-unlisted")) {
        struct write request = {page, RET43};
        printf("callback: %d\n", pthread_jit_write_with_callback_np(unlisted_callback, &request));
        report(page);
    } else if (!strcmp(mode, "signal-window") || !strcmp(mode, "signal-masked")) {
        signal(SIGUSR1, on_signal);
        sigset_t all, previous;
        sigfillset(&all);
        int masked = !strcmp(mode, "signal-masked");
        if (masked) pthread_sigmask(SIG_SETMASK, &all, &previous);
        code = page;
        pthread_jit_write_with_callback_np(signal_callback, NULL);
        // Um sinal pendente é entregue quando a máscara anterior volta.
        if (masked) pthread_sigmask(SIG_SETMASK, &previous, NULL);
        report(page);
    } else if (!strcmp(mode, "thread-write")) {
        pthread_t thread;
        pthread_create(&thread, NULL, open_window, NULL);
        while (window_open != 1) {}
        printf("janela aberta em outra thread\n");
        page[0] = RET43;
        window_open = 2;
        pthread_join(thread, NULL);
        report(page);
    } else if (!strcmp(mode, "guest-naive") || !strcmp(mode, "guest-token")) {
        // Rotina MAP_JIT que chama a API autorizada: blr x2 com x0 = callback
        // e x1 = contexto, como código convidado que conhece os endereços.
        const uint32_t guest[] = {0xa9bf7bfdu /* stp x29, x30, [sp, #-16]! */,
                                  0xd63f0040u /* blr x2 */,
                                  0xa8c17bfdu /* ldp x29, x30, [sp], #16 */, RET};
        uint32_t *routine = publish(guest, 4);
        code = page;
        struct write request = {page, RET43};
        int naive = !strcmp(mode, "guest-naive");
        int rc = ((int (*)(void *, void *, void *))routine)(
            naive ? (void *)naive_callback : (void *)token_callback, &request,
            (void *)pthread_jit_write_with_callback_np);
        printf("callback: %d\n", rc);
        report(page);
    } else {
        return 2;
    }
    return 0;
}
