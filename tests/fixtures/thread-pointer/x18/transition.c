// Mede a troca de ABI x18 integrada ao acesso de TLS (AET-090, AET-091).
// Precisa do entitlement com.apple.security.custom-x18-abi-toggle; sem ele o
// bench recusa no Gate In com status 3. Nenhuma biblioteca é chamada com o modo
// ativo: os relógios ficam fora do intervalo, e os sinais ficam bloqueados.
#include <Security/Security.h>
#include <os/arch/arm64.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern uint64_t *bench_descriptor(void);
extern uint64_t bench_tlv(uint64_t n);
extern uint64_t bench_tlv_x18(uint64_t n, uint64_t x18, uint64_t *x18_out);
extern uint64_t bench_toggle_frame(uint64_t n, uint64_t x18);
extern void bench_toggle(uint64_t n);
extern uint64_t bench_tsd_x18(uint64_t n, uint64_t x18, uint64_t *x18_out, uint64_t key,
                              uint64_t offset);
extern void bench_empty(uint64_t n);

enum { N = 1000000, ROUNDS = 11 };
static const uint64_t GUEST_X18 = 0x5ca1ab1e0000d00dULL;
static const uint64_t VALUE = 0x7e5700001234ULL;

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC_RAW, &t);
    return t.tv_sec * 1e9 + t.tv_nsec;
}

static int has_entitlement(void) {
    SecTaskRef task = SecTaskCreateFromSelf(NULL);
    if (!task) return 0;
    CFTypeRef value = SecTaskCopyValueForEntitlement(
        task, CFSTR("com.apple.security.custom-x18-abi-toggle"), NULL);
    int granted = value && CFGetTypeID(value) == CFBooleanGetTypeID() &&
                  CFBooleanGetValue((CFBooleanRef)value);
    if (value) CFRelease(value);
    CFRelease(task);
    return granted;
}

static int cmp(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

int main(void) {
    uint64_t *desc = bench_descriptor();
    uint64_t *cell = ((uint64_t *(*)(uint64_t *))desc[0])(desc);
    *cell = VALUE;
    uint32_t key = ((uint32_t *)desc)[2], offset = ((uint32_t *)desc)[3];
    // Gate In: o entitlement é conferido antes da primeira troca. Sem ele, a
    // troca parece funcionar, o kernel desfaz o modo depois e envia SIGTRAP;
    // com os sinais bloqueados, a troca seguinte cai no `brk` da troca
    // repetida e se repete sem fim.
    if (!has_entitlement()) {
        printf("custom_x18_disponivel=0\n");
        return 3;
    }
    sigset_t all, old;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, &old);
    const char *names[] = {"vazio", "tlv", "troca", "quadro_troca", "tlv_troca", "tsd_custom"};
    double samples[6][ROUNDS];
    int failures = 0;
    for (int r = 0; r < ROUNDS; r++) {
        for (int k = 0; k < 6; k++) {
            uint64_t out = 0, x18 = 0;
            int custom = k >= 2;
            double t = now();
            if (custom) os_set_custom_x18_abi_enabled(true);
            switch (k) {
            case 0: bench_empty(N); break;
            case 1: out = bench_tlv(N); break;
            case 2: bench_toggle(N); break;
            case 3: x18 = bench_toggle_frame(N, GUEST_X18); break;
            case 4: out = bench_tlv_x18(N, GUEST_X18, &x18); break;
            case 5: out = bench_tsd_x18(N, GUEST_X18, &x18, key, offset); break;
            }
            if (custom) os_set_custom_x18_abi_enabled(false);
            samples[k][r] = (now() - t) / N;
            if ((k == 1 || k == 4 || k == 5) && out != VALUE) failures++;
            if (k >= 3 && x18 != GUEST_X18) failures++;
        }
    }
    pthread_sigmask(SIG_SETMASK, &old, NULL);
    printf("custom_x18_disponivel=1 iteracoes=%d rodadas=%d falhas=%d\n", N, ROUNDS, failures);
    for (int k = 0; k < 6; k++) {
        printf("cenario=%s amostras_ns=", names[k]);
        for (int r = 0; r < ROUNDS; r++) printf("%s%.3f", r ? "," : "", samples[k][r]);
        qsort(samples[k], ROUNDS, sizeof(double), cmp);
        printf(" mediana_ns=%.3f min_ns=%.3f max_ns=%.3f\n", samples[k][ROUNDS / 2], samples[k][0],
               samples[k][ROUNDS - 1]);
    }
    return failures != 0;
}
