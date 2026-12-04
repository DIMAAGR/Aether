/*
 * Fixture AET-007 fora do recorte: um ponteiro para uma função exportada.
 *
 * O símbolo exportado pode ser interposto por outra biblioteca, então o
 * linker emite uma relocação simbólica (R_AARCH64_ABS64) em vez de uma
 * relativa. Resolver símbolos pertence à AET-008: o Aether precisa recusar
 * esta biblioteca antes do mapeamento.
 */
#include <stdint.h>

#define EXPORT __attribute__((visibility("default")))

typedef int64_t (*operation)(int64_t);

EXPORT int64_t aether_abs_target(int64_t v) { return v + 3; }

static operation const table[] = {aether_abs_target};

EXPORT int64_t aether_abs_call(int64_t v) {
    operation op = *(operation const volatile *)&table[0];
    return op(v);
}
