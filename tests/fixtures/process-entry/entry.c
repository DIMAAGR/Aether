#include <elf.h>
#include <stdint.h>
#ifdef WITH_BIONIC
#include <unistd.h>
#endif

extern const char _start[] __attribute__((visibility("hidden")));
static int equal(const char *a, const char *b) {
    while (*a && *a == *b) { ++a; ++b; }
    return *a == *b;
}

static int inspect(const uintptr_t *sp) {
    if (((uintptr_t)sp & 15) || sp[0] != 2) return 201;
    const char *const *argv = (const char *const *)(sp + 1);
    if (!equal(argv[0], "aether-entry") || argv[1][1] || argv[2]) return 202;
    const char *const *env = argv + 3;
    if (!env[0] || env[1]) return 203;
    int option = equal(env[0], "AETHER_PROBE=5") ? 5 :
                 equal(env[0], "AETHER_PROBE=7") ? 7 : -1;
    if (option < 0 || argv[1][0] < '0' || argv[1][0] > '9') return 204;
    const Elf64_auxv_t *aux = (const Elf64_auxv_t *)(env + 2);
    const Elf64_Phdr *ph = 0;
    uintptr_t count = 0, entsize = 0, page = 0, base = 0, entry = 0;
    for (; aux->a_type != AT_NULL; ++aux) {
        uintptr_t v = aux->a_un.a_val;
        switch (aux->a_type) {
        case AT_PHDR: ph = (const Elf64_Phdr *)v; break;
        case AT_PHNUM: count = v; break;
        case AT_PHENT: entsize = v; break;
        case AT_PAGESZ: page = v; break;
        case AT_BASE: base = v; break;
        case AT_ENTRY: entry = v; break;
        }
    }
    if (!ph || !count || count > 64 || entsize != sizeof(*ph) || page != 16384 ||
        entry != (uintptr_t)_start || !base || *(const uint32_t *)base != 0x464c457f) return 205;
    for (uintptr_t i = 0; i < count; ++i) {
        if (ph[i].p_type != PT_PHDR) continue;
        const Elf64_Ehdr *eh = (const Elf64_Ehdr *)((uintptr_t)ph - ph[i].p_vaddr);
        if ((uintptr_t)eh + eh->e_entry != entry || eh->e_phnum != count ||
            (uintptr_t)eh + eh->e_phoff != (uintptr_t)ph) return 206;
        return 30 + 5 * (argv[1][0] - '0') + option;
    }
    return 207;
}

int inspect_entry(const uintptr_t *sp) {
    int result = inspect(sp);
#ifdef WITH_BIONIC
    _exit(getpagesize() == 16384 ? result : 208);
#else
    return result;
#endif
}
