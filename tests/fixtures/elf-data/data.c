/*
 * Fixture AET-006: dados inicializados, BSS e proteções de segmento.
 *
 * Tudo é estático e acessado por endereço relativo ao PC, então a
 * biblioteca continua sem relocações. `volatile` impede que o compilador
 * dobre as leituras em constantes ou troque os laços por `memset`.
 *
 * Cada chamada pela CLI roda em um processo novo: os valores iniciais vêm
 * sempre do arquivo (dados) ou de páginas zeradas (BSS).
 */
#include <stdint.h>

#define EXPORT __attribute__((visibility("default")))

/* 64 KiB: o BSS ocupa páginas de 16 KiB além do conteúdo do arquivo. */
#define BSS_WORDS 8192

static volatile int64_t counter = 40;                    /* .data */
static volatile int64_t table[4] = {1, 2, 3, 4};         /* .data */
static volatile int64_t zeroed[BSS_WORDS];               /* .bss */
static const volatile int64_t constant = 0x5a5a;         /* .rodata */

/* Alvo de escrita no código; `noinline` mantém o corpo no .text. */
__attribute__((noinline)) static int64_t code_target(void) { return 7; }

/* Dados inicializados: 40 + 1 + 2 + 3 + 4 = 50. */
EXPORT int64_t aether_data_sum(void) {
    return counter + table[0] + table[1] + table[2] + table[3];
}

/* Escreve em .data e relê: 40 + n. */
EXPORT int64_t aether_data_add(int64_t n) {
    counter += n;
    return counter;
}

/* Palavras diferentes de zero no BSS antes de qualquer escrita: 0. */
EXPORT int64_t aether_bss_nonzero(void) {
    int64_t nonzero = 0;
    for (int i = 0; i < BSS_WORDS; i++) nonzero += zeroed[i] != 0;
    return nonzero;
}

/* Escreve `v` em todo o BSS e devolve a soma relida: v * 8192. */
EXPORT int64_t aether_bss_fill(int64_t v) {
    int64_t sum = 0;
    for (int i = 0; i < BSS_WORDS; i++) zeroed[i] = v;
    for (int i = 0; i < BSS_WORDS; i++) sum += zeroed[i];
    return sum;
}

/* Lê o segmento somente leitura: 0x5a5a = 23130. */
EXPORT int64_t aether_rodata_read(void) {
    return constant;
}

/* Escreve no segmento somente leitura: precisa falhar no filho. */
EXPORT int64_t aether_rodata_write(void) {
    *(volatile int64_t *)&constant = 1;
    return constant;
}

/* Escreve no segmento de código: precisa falhar no filho. */
EXPORT int64_t aether_text_write(void) {
    *(volatile uint32_t *)(uintptr_t)&code_target = 0;
    return code_target();
}

/* Executa bytes do segmento de dados: precisa falhar no filho. */
EXPORT int64_t aether_data_execute(void) {
    return ((int64_t (*)(void))(uintptr_t)table)();
}
