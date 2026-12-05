#include "heap_arena.h"

#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <sys/mman.h>

void heap_reclaim(uintptr_t start, size_t length)
{
    // The caller owns this subrange for the lifetime of the arena.
    mach_vm_address_t address = start;
    REQUIRE(mach_vm_map(mach_task_self(), &address, length, 0, VM_FLAGS_FIXED | VM_FLAGS_OVERWRITE,
                         MEMORY_OBJECT_NULL, 0, FALSE, VM_PROT_NONE, VM_PROT_READ | VM_PROT_WRITE,
                         VM_INHERIT_NONE) == KERN_SUCCESS);
    REQUIRE(address == start);
}

void heap_validate_fragmentation(uintptr_t base)
{
    enum { SLOTS = 2048, STEPS = 16000 };
    uintptr_t pool = base + 512 * 1024 * 1024;
    uint32_t owner[SLOTS] = {0};
    bool used[SLOTS] = {0};
    uint32_t rng = 0x6231aae1;
    size_t commits = 0, releases = 0, partial = 0, reused = 0;

    for (uint32_t step = 1; step <= STEPS; ++step) {
        size_t index = next_random(&rng) % SLOTS;
        size_t count = 1 + next_random(&rng) % 16;
        uint32_t old = owner[index];
        size_t end = index + 1;
        while (end < SLOTS && end < index + count && owner[end] == old)
            ++end;
        uintptr_t start = pool + index * PAGE;
        size_t length = (end - index) * PAGE;
        if (old != 0) {
            for (size_t i = index; i < end; ++i) {
                REQUIRE(*(volatile uint32_t *)(pool + i * PAGE) == old);
                owner[i] = 0;
            }
            partial += (index > 0 && owner[index - 1] == old) || (end < SLOTS && owner[end] == old);
            heap_reclaim(start, length);
            ++releases;
        } else {
            REQUIRE(mprotect((void *)start, length, PROT_READ | PROT_WRITE) == 0);
            for (size_t i = index; i < end; ++i) {
                volatile uint32_t *word = (volatile uint32_t *)(pool + i * PAGE);
                REQUIRE(*word == 0);
                reused += used[i];
                used[i] = true;
                *word = owner[i] = step;
            }
            ++commits;
        }
        if (index > 0 && owner[index - 1] != 0)
            REQUIRE(*(volatile uint32_t *)(start - PAGE) == owner[index - 1]);
        if (end < SLOTS && owner[end] != 0)
            REQUIRE(*(volatile uint32_t *)(pool + end * PAGE) == owner[end]);
    }
    REQUIRE(commits > 1000 && releases > 1000 && partial > 1000 && reused > SLOTS);
    size_t active = 0, free_runs = 0, largest_free = 0, free_run = 0;
    for (size_t i = 0; i < SLOTS; ++i) {
        if (owner[i]) {
            ++active;
            free_run = 0;
        } else {
            free_runs += free_run == 0;
            if (++free_run > largest_free)
                largest_free = free_run;
        }
    }
    heap_snapshot("fragmented", pool, SLOTS * PAGE, active * PAGE);
    heap_reclaim(pool, SLOTS * PAGE);
    heap_snapshot("fragment-reclaimed", pool, SLOTS * PAGE, 0);
    printf("fragmentation\tallocations=%zu\treleases=%zu\tpartial=%zu\treused_pages=%zu"
           "\tfree_pages=%zu\tfree_runs=%zu\tlargest_free_pages=%zu\tmetadata_bytes=%zu\tOK\n",
           commits, releases, partial, reused, SLOTS - active, free_runs, largest_free, sizeof(owner) + sizeof(used));
}

struct Object {
    _Atomic uint32_t lock_word;
    _Atomic uint32_t field;
    uint32_t payload;
    uint32_t padding;
};

enum { OBJECT_SHIFT = 3, CARD_SHIFT = 7 };
static const uint32_t forwarding = UINT32_C(0xc0000000);

// This fixture exercises typed carriers and publish order, with its own small object graph.
// Poisoned slots and forwarding words have different encodings.
static void barrier_write(uintptr_t base, struct Object *owner, struct Object *target, uint8_t *cards)
{
    uint32_t offset = compress(base, (uintptr_t)target);
    atomic_store_explicit(&owner->field, 0u - offset, memory_order_release);
    cards[compress(base, (uintptr_t)owner) >> CARD_SHIFT] = 1;
}

static struct Object *barrier_read(uintptr_t base, uint32_t offset)
{
    struct Object *obj = (struct Object *)expand_nullable(base, offset);
    if (obj) {
        uint32_t state = atomic_load_explicit(&obj->lock_word, memory_order_acquire);
        if ((state & forwarding) == forwarding)
            obj = (struct Object *)expand(base, (state & ~forwarding) << OBJECT_SHIFT);
    }
    return obj;
}

void heap_validate_gc_model(uintptr_t base)
{
    struct Object *old = (struct Object *)(base + 2 * PAGE);
    struct Object *moved = (struct Object *)(base + 3 * PAGE);
    struct Object *parent = (struct Object *)(base + 4 * PAGE);
    uint8_t cards[5 * PAGE >> CARD_SHIFT] = {0};

    heap_reclaim((uintptr_t)old, PAGE);
    REQUIRE(mprotect(old, PAGE, PROT_READ | PROT_WRITE) == 0);
    atomic_init(&old->lock_word, 0);
    atomic_init(&old->field, 0);
    atomic_init(&moved->lock_word, 0);
    atomic_init(&moved->field, 0);
    atomic_init(&parent->lock_word, 0);
    atomic_init(&parent->field, 0);
    old->payload = 42;
    uint32_t root = compress(base, (uintptr_t)old);
    uint32_t destination = compress(base, (uintptr_t)moved);
    REQUIRE((destination & ((1u << OBJECT_SHIFT) - 1)) == 0);
    barrier_write(base, parent, old, cards);
    uint32_t stored = atomic_load_explicit(&parent->field, memory_order_acquire);
    REQUIRE(stored != root && 0u - stored == root);
    REQUIRE(barrier_read(base, root) == old && barrier_read(base, 0u - stored) == old);

    moved->payload = old->payload;
    atomic_store_explicit(&moved->field, atomic_load_explicit(&old->field, memory_order_acquire),
                          memory_order_relaxed);
    atomic_store_explicit(&old->lock_word, forwarding | (destination >> OBJECT_SHIFT), memory_order_release);
    REQUIRE(barrier_read(base, root) == moved && barrier_read(base, 0u - stored)->payload == 42);
    root = compress(base, (uintptr_t)barrier_read(base, root));
    REQUIRE(root == destination);
    barrier_write(base, parent, moved, cards);
    REQUIRE(atomic_load_explicit(&parent->field, memory_order_acquire) == 0u - root);
    REQUIRE(cards[(4 * PAGE) >> CARD_SHIFT] == 1 && cards[(3 * PAGE) >> CARD_SHIFT] == 0);
    barrier_write(base, parent, NULL, cards);
    REQUIRE(barrier_read(base, 0u - atomic_load_explicit(&parent->field, memory_order_acquire)) == NULL);
    heap_snapshot("gc-model-old-live", (uintptr_t)old, PAGE, PAGE);
    heap_reclaim((uintptr_t)old, PAGE);
    heap_snapshot("gc-model-old-reclaimed", (uintptr_t)old, PAGE, 0);
    REQUIRE(((struct Object *)expand(base, root))->payload == 42);
    REQUIRE(mprotect(old, PAGE, PROT_READ | PROT_WRITE) == 0);
    puts("gc-model\tmove\tforward\tcard\tpoison\tread-write-barriers\tnull\tOK");
}
