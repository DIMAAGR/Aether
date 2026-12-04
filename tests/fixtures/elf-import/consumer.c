#include <stdint.h>

__attribute__((visibility("default"))) extern int64_t aether_scale(int64_t);
static int64_t (*const operation)(int64_t) = aether_scale;

__attribute__((visibility("default")))
int64_t aether_import(int64_t value) {
    // O slot pertence ao ELF e é selado por RELRO depois da vinculação.
    int64_t (*target)(int64_t) = *(int64_t (*const volatile *)(int64_t))&operation;
    return target(value) + 2;
}
