/*
 * Fixture AET-001: biblioteca ELF Android ARM64 mínima.
 *
 * Restrições do primeiro marco: nenhuma dependência externa, TLS,
 * inicializador ou syscall. A função é pura e usa apenas registradores
 * (AAPCS64: argumentos em x0 e x1, retorno em x0).
 *
 * O multiplicador distingue a ordem dos argumentos, e o par com valor
 * negativo confere a extensão de sinal em 64 bits.
 */
#include <stdint.h>

__attribute__((visibility("default")))
int64_t aether_fixture_combine(int64_t a, int64_t b) {
    return a * 1000 + b;
}
