#include <stdint.h>

typedef int64_t (*callback)(int64_t);
extern int64_t checked_callback(callback cb, int64_t value);

// Pesos distintos tornam observáveis as trocas de posição. A mistura inclui
// os bits altos de c. A aritmética intermediária é módulo 2^64.
__attribute__((visibility("default")))
int16_t aether_abi_mix(int8_t a, uint16_t b, int64_t c, int64_t d, int64_t e,
                       int64_t f, int64_t g, callback cb, int8_t i, uint16_t j) {
    uint64_t sum = (uint64_t)a + 3u * b + 5u * (uint64_t)c + ((uint64_t)c >> 32)
                 + 7u * (uint64_t)d + 11u * (uint64_t)e + 13u * (uint64_t)f
                 + 17u * (uint64_t)g + 19u * (uint64_t)i + 23u * j;
    return (int16_t)checked_callback(cb, (int64_t)sum);
}
