// Which loaded object serves each symbol that a library imports (AET-153).
// Reads the library's own relocations through dl_iterate_phdr: for every
// jump slot or GOT entry naming a symbol, dladdr of the bound address gives
// the object that the linker chose. Android binds every import at load, so
// the slot already holds the final address. Read-only: nothing is called.
// Also counts the loaded instances of libandroid_runtime.so.
#include <dlfcn.h>
#include <elf.h>
#include <jni.h>
#include <link.h>
#include <stdio.h>
#include <string.h>

struct query {
    const char *library;
    const char *symbol;
    const char *server;
    int found;
    int runtimes;
};

static int ends_with(const char *path, const char *name) {
    size_t a = path ? strlen(path) : 0, b = strlen(name);
    return a >= b && strcmp(path + a - b, name) == 0 && (a == b || path[a - b - 1] == '/');
}

static const char *bound(ElfW(Addr) base, const ElfW(Rela) *rela, size_t size,
                         const ElfW(Sym) *symtab, const char *strtab, const char *symbol) {
    for (size_t i = 0; i < size / sizeof *rela; i++) {
        size_t index = ELF64_R_SYM(rela[i].r_info);
        unsigned type = ELF64_R_TYPE(rela[i].r_info);
        if (!index || (type != R_AARCH64_JUMP_SLOT && type != R_AARCH64_GLOB_DAT)) continue;
        if (strcmp(strtab + symtab[index].st_name, symbol) != 0) continue;
        void *target = *(void **)(base + rela[i].r_offset);
        Dl_info info;
        if (!target || !dladdr(target, &info) || !info.dli_fname) return "unbound";
        const char *slash = strrchr(info.dli_fname, '/');
        return slash ? slash + 1 : info.dli_fname;
    }
    return NULL;
}

static ElfW(Addr) address(ElfW(Addr) base, ElfW(Addr) value) {
    return value < base ? base + value : value;
}

static int visit(struct dl_phdr_info *object, size_t size, void *data) {
    (void)size;
    struct query *query = data;
    if (ends_with(object->dlpi_name, "libandroid_runtime.so")) query->runtimes++;
    if (query->found || !ends_with(object->dlpi_name, query->library)) return 0;
    query->found = 1;
    const ElfW(Dyn) *dynamic = NULL;
    for (int i = 0; i < object->dlpi_phnum; i++) {
        if (object->dlpi_phdr[i].p_type == PT_DYNAMIC) {
            dynamic = (const ElfW(Dyn) *)(object->dlpi_addr + object->dlpi_phdr[i].p_vaddr);
        }
    }
    if (!dynamic) return 0;
    ElfW(Addr) base = object->dlpi_addr, symtab = 0, strtab = 0, jmprel = 0, rela = 0;
    size_t jmpsize = 0, relasize = 0;
    for (const ElfW(Dyn) *d = dynamic; d->d_tag != DT_NULL; d++) {
        switch (d->d_tag) {
        case DT_SYMTAB: symtab = address(base, d->d_un.d_ptr); break;
        case DT_STRTAB: strtab = address(base, d->d_un.d_ptr); break;
        case DT_JMPREL: jmprel = address(base, d->d_un.d_ptr); break;
        case DT_PLTRELSZ: jmpsize = d->d_un.d_val; break;
        case DT_RELA: rela = address(base, d->d_un.d_ptr); break;
        case DT_RELASZ: relasize = d->d_un.d_val; break;
        }
    }
    if (!symtab || !strtab) return 0;
    const char *server = NULL;
    if (jmprel) {
        server = bound(base, (const ElfW(Rela) *)jmprel, jmpsize, (const ElfW(Sym) *)symtab,
                       (const char *)strtab, query->symbol);
    }
    if (!server && rela) {
        server = bound(base, (const ElfW(Rela) *)rela, relasize, (const ElfW(Sym) *)symtab,
                       (const char *)strtab, query->symbol);
    }
    query->server = server ? server : "absent";
    return 0;
}

JNIEXPORT jstring JNICALL
Java_dev_aether_visualprobes_MediaActivity_binding(JNIEnv *env, jclass type, jstring library,
                                                  jobjectArray symbols) {
    (void)type;
    char result[1024] = {0};
    const char *name = (*env)->GetStringUTFChars(env, library, NULL);
    if (!name) return NULL;
    int runtimes = 0, found = 0;
    jsize count = (*env)->GetArrayLength(env, symbols);
    for (jsize i = 0; i < count; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, symbols, i);
        const char *symbol = (*env)->GetStringUTFChars(env, item, NULL);
        struct query query = {name, symbol, "absent", 0, 0};
        dl_iterate_phdr(visit, &query);
        runtimes = query.runtimes;
        found = query.found;
        // Itanium names: _ZN7android<length><name>E... keeps the helper's name readable.
        const char *start = symbol + strlen("_ZN7android");
        while (*start >= '0' && *start <= '9') start++;
        size_t length = strcspn(start, "E");
        size_t used = strlen(result);
        snprintf(result + used, sizeof result - used, "%s%.*s=%s", used ? " " : "", (int)length,
                 start, query.server);
        (*env)->ReleaseStringUTFChars(env, item, symbol);
        (*env)->DeleteLocalRef(env, item);
    }
    size_t used = strlen(result);
    snprintf(result + used, sizeof result - used, " loaded=%d runtimes=%d", found, runtimes);
    (*env)->ReleaseStringUTFChars(env, library, name);
    return (*env)->NewStringUTF(env, result);
}
