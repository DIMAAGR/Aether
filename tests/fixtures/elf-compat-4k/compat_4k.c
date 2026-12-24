/* Fixture da AET-061 / ADR 109: biblioteca ELF Android ARM64 linkada com
 * páginas de 4 KiB (`-z max-page-size=4096`) exercitando:
 * - código executável (`R-X`) + `ADRP` ARM64;
 * - tabela `PT_GNU_RELRO` relocada com `R_AARCH64_RELATIVE` cobrindo o limite
 *   da página de 16 KiB (como nas bibliotecas reais do microG e ES File Explorer);
 * - estado mutável em `.data`/`.bss` pós-RELRO em página de 16 KiB separada.
 */
#include <stdint.h>

typedef int64_t (*op_fn)(int64_t, int64_t);

static int64_t add_op(int64_t a, int64_t b) { return a + b; }
static int64_t mul_op(int64_t a, int64_t b) { return a * b; }

/* Tabela em `.data.rel.ro` com relocações `R_AARCH64_RELATIVE`, estendendo
 * o prefixo RELRO além da fronteira de 16 KiB de modo que o segmento `.data`
 * mutável comece numa página de 16 KiB disjunta de `.text`. */
struct RelroTable {
    op_fn ops[2];
    const void * const pad[2048];
};

__attribute__((used, section(".data.rel.ro")))
static const struct RelroTable RELRO_TABLE = {
    .ops = { add_op, mul_op },
    .pad = { (const void *)&add_op, (const void *)&mul_op },
};

/* Variável mutável em `.data` pós-RELRO: prova que páginas `RW-` continuam
 * graváveis depois que `RELRO` e `R-X` foram selados sob W^X. */
static int64_t mutable_acc = 10;

__attribute__((visibility("default")))
int64_t aether_compat4k_eval(int64_t a, int64_t b) {
    int64_t sum = RELRO_TABLE.ops[0](a, b);
    int64_t prod = RELRO_TABLE.ops[1](a, b);
    mutable_acc += sum;
    return mutable_acc + prod;
}
