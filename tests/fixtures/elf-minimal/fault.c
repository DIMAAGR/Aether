/* AET-003: gera um trap ARM64 para verificar o relatório do supervisor. */
#include <stdint.h>

__attribute__((visibility("default")))
int64_t aether_fixture_trap(void) {
    __builtin_trap();
}
