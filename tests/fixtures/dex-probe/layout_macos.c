#include <dlfcn.h>
#include <errno.h>
#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/sysctl.h>
#include <unistd.h>

#if !defined(__aarch64__)
#error This fixture requires native ARM64.
#endif

static const uintptr_t heap_start = 0x10000000;
static const size_t heap_size = 64 * 1024 * 1024;
static const size_t page_size = 16 * 1024;

static int query_region(mach_vm_address_t *start, mach_vm_size_t *size,
                     vm_region_basic_info_data_64_t *info)
{
    mach_msg_type_number_t count = VM_REGION_BASIC_INFO_COUNT_64;
    mach_port_t object = MACH_PORT_NULL;
    kern_return_t status = mach_vm_region(mach_task_self(), start, size,
                                          VM_REGION_BASIC_INFO_64,
                                          (vm_region_info_t)info, &count, &object);
    if (MACH_PORT_VALID(object))
        mach_port_deallocate(mach_task_self(), object);
    return status;
}

static int vacant(uintptr_t begin, size_t length)
{
    mach_vm_address_t start = begin;
    mach_vm_size_t size;
    vm_region_basic_info_data_64_t info;
    int status = query_region(&start, &size, &info);
    return status == KERN_INVALID_ADDRESS || (status == KERN_SUCCESS && start >= begin + length);
}

static int protected_as(uintptr_t begin, vm_prot_t protection)
{
    mach_vm_address_t start = begin;
    mach_vm_size_t size;
    vm_region_basic_info_data_64_t info;
    return query_region(&start, &size, &info) == KERN_SUCCESS && start <= begin &&
           start + size >= begin + heap_size && info.protection == protection;
}

static int verify_and_release(void *address)
{
    uintptr_t start = (uintptr_t)address;
    volatile uint32_t *memory = address;
    const size_t stride = page_size / sizeof(*memory);
    int status = 1;

    if (!protected_as(start, VM_PROT_READ | VM_PROT_WRITE)) {
        fprintf(stderr, "heap: proteção inicial diferente de RW\n");
        goto release;
    }
    for (size_t i = 0; i < heap_size / page_size; ++i)
        memory[i * stride] = (uint32_t)(42 ^ i);
    if (mprotect(address, heap_size, PROT_READ) != 0 || !protected_as(start, VM_PROT_READ)) {
        fprintf(stderr, "heap: transição RW → R falhou\n");
        goto release;
    }
    for (size_t i = 0; i < heap_size / page_size; ++i) {
        if (memory[i * stride] != (42 ^ i)) {
            fprintf(stderr, "heap: conteúdo incorreto na página %zu\n", i);
            goto release;
        }
    }
    if (mprotect(address, heap_size, PROT_READ | PROT_WRITE) != 0 ||
        !protected_as(start, VM_PROT_READ | VM_PROT_WRITE)) {
        fprintf(stderr, "heap: transição R → RW falhou\n");
        goto release;
    }
    memory[0] = 43;
    if (memory[0] != 43)
        goto release;
    printf("heap: %zu páginas verificadas, RW → R → RW, valor final 43\n", heap_size / page_size);
    status = 0;

release:
    if (munmap(address, heap_size) != 0 || !vacant(start, heap_size)) {
        fprintf(stderr, "heap: liberação não confirmada\n");
        return 1;
    }
    puts("heap: liberação confirmada");
    return status;
}

int main(int argc, char **argv)
{
    int translated = 0;
    size_t translated_size = sizeof(translated);
    if ((sysctlbyname("sysctl.proc_translated", &translated, &translated_size, NULL, 0) == -1 &&
         errno != ENOENT) || translated || sysconf(_SC_PAGESIZE) != (long)page_size) {
        fprintf(stderr, "perfil inesperado, requer ARM64 nativo e páginas de 16 KiB\n");
        return 1;
    }
    puts("main: ARM64 nativo, páginas de 16 KiB");

    int high_control = argc == 2 && strcmp(argv[1], "high") == 0;
    if (argc != 1 && !high_control)
        return 1;

    // SPI de observação exclusiva desta fixture. O runtime não depende dela.
    const void *(*cache_range)(size_t *) = dlsym(RTLD_DEFAULT, "_dyld_get_shared_cache_range");
    size_t cache_size = 0;
    uintptr_t cache_start = cache_range ? (uintptr_t)cache_range(&cache_size) : 0;
    if (!cache_start || !cache_size || cache_size > UINTPTR_MAX - cache_start ||
        (cache_start < heap_start + heap_size && cache_start + cache_size > heap_start)) {
        fprintf(stderr, "dyld: cache indeterminado ou em conflito com o heap\n");
        return 1;
    }
    int cache_above_reservation = cache_start >= UINT64_C(0x200000000);
    printf("dyld: sem conflito com o heap, cache acima de 8 GiB=%s\n",
           cache_above_reservation ? "sim" : "não");

    if (high_control) {
        void *address = mmap(NULL, heap_size, PROT_READ | PROT_WRITE,
                             MAP_PRIVATE | MAP_ANON, -1, 0);
        if (address == MAP_FAILED) {
            perror("mmap de controle");
            return 1;
        }
        if ((uintptr_t)address >= UINT64_C(0x100000000))
            return verify_and_release(address);
        munmap(address, heap_size);
        fprintf(stderr, "controle alto recebeu endereço baixo\n");
        return 1;
    }

    // Registra a forma de mmap que o ART tentou antes do pedido fixo.
    void *hint = (void *)heap_start;
    void *address = mmap(hint, heap_size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (address == MAP_FAILED) {
        printf("mmap(hint): errno=%d\n", errno);
    } else {
        printf("mmap(hint): %s\n", address == hint ? "endereço solicitado" : "endereço alternativo");
        if (munmap(address, heap_size) != 0) {
            perror("munmap da preferência");
            return 1;
        }
    }

    // A fixture é um processo dedicado. Antes de MAP_FIXED, verifique que o intervalo
    // inteiro está vago e fora do cache, para nunca substituir um mapeamento existente.
    if (!vacant(heap_start, heap_size)) {
        fprintf(stderr, "heap: intervalo fixo ocupado\n");
        return 1;
    }
    void *fixed = mmap(hint, heap_size, PROT_READ | PROT_WRITE,
                       MAP_PRIVATE | MAP_ANON | MAP_FIXED, -1, 0);
    if (fixed == MAP_FAILED) {
        printf("mmap(MAP_FIXED): errno=%d\n", errno);
        return 3;
    }
    if (fixed != hint) {
        munmap(fixed, heap_size);
        fprintf(stderr, "heap: endereço fixo diferente do pedido\n");
        return 1;
    }
    puts("mmap(MAP_FIXED): 64 MiB em 0x10000000");
    if (verify_and_release(fixed) != 0)
        return 1;
    if (!cache_above_reservation) {
        fprintf(stderr, "layout do dyld divergente\n");
        return 1;
    }
    return 0;
}
