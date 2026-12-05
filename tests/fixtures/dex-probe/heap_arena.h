#ifndef AETHER_HEAP_ARENA_PROBE_H
#define AETHER_HEAP_ARENA_PROBE_H

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#define WINDOW UINT64_C(0x100000000)
#define PAGE (16 * 1024)
#define COMMIT (64 * 1024 * 1024)

#define REQUIRE(ok) do { \
    if (!(ok)) { \
        fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #ok); \
        exit(1); \
    } \
} while (0)

static inline uintptr_t expand(uintptr_t base, uint32_t offset)
{
    uintptr_t result;
    __asm__("add %0, %1, %w2, uxtw" : "=r"(result) : "r"(base), "r"(offset));
    return result;
}

static inline uintptr_t expand_nullable(uintptr_t base, uint32_t offset)
{
    return offset ? expand(base, offset) : 0;
}

static inline uint32_t compress(uintptr_t base, uintptr_t address)
{
    if (!address)
        return 0;
    REQUIRE(address >= base + PAGE && address - base < WINDOW);
    return (uint32_t)(address - base);
}

static inline uint32_t next_random(uint32_t *state)
{
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    return *state;
}

void heap_reclaim(uintptr_t start, size_t length);
void heap_snapshot(const char *phase, uintptr_t start, size_t length, size_t writable);
void heap_validate_fragmentation(uintptr_t base);
void heap_validate_gc_model(uintptr_t base);

#endif
