#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

extern uint64_t aether_bench_echo(uint64_t, uint64_t);
extern uint64_t aether_bench_body(uint64_t, uint64_t);

static uint64_t now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) return 0;
    return (uint64_t)t.tv_sec * UINT64_C(1000000000) + (uint64_t)t.tv_nsec;
}

int main(void) {
    puts("cenario\trodada\tchamadas\titeracoes_por_chamada\tandroid_ns\tchecksum");
    for (unsigned body = 0; body < 2; ++body) {
        uint64_t (*volatile target)(uint64_t, uint64_t) =
            body ? aether_bench_body : aether_bench_echo;
        const unsigned calls = body ? 512 : 4000000;
        const unsigned iterations = body ? 65536 : 1;
        for (unsigned round = 0; round < 44; ++round) {
            uint64_t state = UINT64_C(0x123456789abcdef0) ^ round;
            uint64_t start = now();
            for (unsigned call = 0; call < calls; ++call) state = target(state, iterations);
            uint64_t end = now();
            if (!start || end <= start) return 1;
            if (round >= 4) {
                printf("%s\t%u\t%u\t%u\t%" PRIu64 "\t%016" PRIx64 "\n",
                       body ? "corpo" : "entrada", round - 4, calls, iterations, end - start, state);
            }
        }
    }
}
