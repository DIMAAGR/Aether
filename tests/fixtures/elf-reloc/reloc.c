/*
 * Fixture AET-007: relocações relativas e RELRO.
 *
 * Os ponteiros abaixo são inicializados com endereços da própria
 * biblioteca. Como os alvos são locais, o linker emite relocações
 * relativas (base de carga + addend), sem resolução de símbolos. As
 * tabelas constantes ficam em `.data.rel.ro`, coberta por PT_GNU_RELRO: o
 * loader escreve nelas durante a relocação e depois as torna somente
 * leitura. O ponteiro mutável fica em `.data`, que continua gravável.
 *
 * Cada ponteiro é lido pelo seu próprio tipo, por um lvalue `volatile`,
 * para que o compilador não troque o valor relocado por uma constante
 * conhecida em tempo de compilação. A escrita proibida no RELRO é uma
 * instrução `str` explícita: escrever em C num objeto `const` seria
 * comportamento indefinido, e o compilador poderia removê-la.
 */
#include <stdint.h>

#define EXPORT __attribute__((visibility("default")))

/* Leitura volátil de `slot` no tipo declarado. */
#define READ(slot) (*(__typeof__(slot) const volatile *)&(slot))

extern const char __ehdr_start[];

static int64_t add_one(int64_t v) { return v + 1; }
static int64_t twice(int64_t v) { return v * 2; }

static int64_t counter = 40;
static const char greeting[] = "aether";

typedef int64_t (*operation)(int64_t);

/* .data.rel.ro: relocações relativas, protegidas por RELRO. */
static operation const operations[] = {add_one, twice};
static const char *const text = greeting;
static int64_t *const counter_ptr = &counter;

/* .data: relocação relativa em região que continua gravável. */
static int64_t *mutable_ptr = &counter;

/* Aplica a operação `index` (0 ou 1) a `value` pela tabela relocada. */
EXPORT int64_t aether_reloc_apply(int64_t index, int64_t value) {
    return READ(operations[index & 1])(value);
}

/* Endereço relocado da entrada `index` menos a base de carga: o endereço
 * virtual da função no ELF, igual ao addend da relocação. A base vem de
 * `__ehdr_start`, lido pela entrada do GOT, que também é relocada. */
EXPORT int64_t aether_reloc_offset(int64_t index) {
    uintptr_t entry = (uintptr_t)READ(operations[index & 1]);
    return (int64_t)(entry - (uintptr_t)__ehdr_start);
}

/* Lê a string por um ponteiro relocado: soma dos bytes de "aether". */
EXPORT int64_t aether_reloc_string(void) {
    const char *s = READ(text);
    int64_t sum = 0;
    while (*s) sum += (unsigned char)*s++;
    return sum;
}

/* Lê `counter` pelo ponteiro relocado em RELRO e pelo de `.data`. */
EXPORT int64_t aether_reloc_data(void) {
    return *READ(counter_ptr) + *READ(mutable_ptr);
}

/* Escreve o ponteiro de `.data` e o valor apontado, e confirma que a página
 * continua gravável depois que RELRO foi aplicado. */
EXPORT int64_t aether_reloc_data_write(int64_t value) {
    *(int64_t *volatile *)&mutable_ptr = &counter;
    *READ(mutable_ptr) = value;
    return *READ(counter_ptr);
}

/* Escreve na tabela protegida por RELRO: precisa causar falta de acesso.
 * O `str` grava no endereço de `operations[0]`. */
EXPORT int64_t aether_relro_write(void) {
    operation value = twice;
    __asm__ volatile("str %0, [%1]" : : "r"(value), "r"(&operations[0]) : "memory");
    return 0;
}
