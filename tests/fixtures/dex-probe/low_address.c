/* AET-024. Prova descartável da faixa de endereços usada pelo heap ART. */
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>

#if defined(__APPLE__)
#include <mach/mach.h>
#include <mach/mach_vm.h>
#endif

static const size_t page = 16384;
static const uintptr_t wanted = UINT64_C(0x14000000);

static int test_mmap(int flags, const char *name) {
    errno = 0;
    void *mapping = mmap((void *)wanted, page, PROT_READ | PROT_WRITE,
                         MAP_PRIVATE | MAP_ANONYMOUS | flags, -1, 0);
    if (mapping == MAP_FAILED) {
        printf("%s: falha errno=%d\n", name, errno);
        return 0;
    }
    volatile uint32_t *word = mapping;
    *word = 42;
    uint32_t value = *word;
    printf("%s: endereço=%p baixo=%d valor=%u\n", name, mapping,
           (uintptr_t)mapping < UINT64_C(0x100000000), value);
    return munmap(mapping, page) == 0 && value == 42 ? 0 : 1;
}

int main(void) {
    puts("main: entrou");
    fflush(stdout);
#if defined(__APPLE__)
    // A consulta verifica que o alvo do teste POSIX não substitui uma
    // região existente. O processo filho não cria threads ou outras regiões
    // concorrentes durante a prova.
    mach_vm_address_t first = wanted;
    mach_vm_size_t length = 0;
    vm_region_basic_info_data_64_t info;
    mach_msg_type_number_t count = VM_REGION_BASIC_INFO_COUNT_64;
    mach_port_t object = MACH_PORT_NULL;
    kern_return_t kr = mach_vm_region(mach_task_self(), &first, &length,
                                     VM_REGION_BASIC_INFO_64,
                                     (vm_region_info_t)&info, &count, &object);
    if (object != MACH_PORT_NULL) {
        mach_port_deallocate(mach_task_self(), object);
    }
    if (kr != KERN_SUCCESS || first < wanted + page) {
        fprintf(stderr, "região de teste ocupada ou consulta indisponível\n");
        return 2;
    }
    printf("mach_vm_region: próxima região=%#llx\n", (unsigned long long)first);
    mach_vm_address_t address = wanted;
    kr = mach_vm_allocate(mach_task_self(), &address, page, VM_FLAGS_FIXED);
    printf("mach_vm_allocate(VM_FLAGS_FIXED): kernel_return=%d\n", kr);
    if (kr == KERN_SUCCESS && mach_vm_deallocate(mach_task_self(), address, page) != KERN_SUCCESS) {
        return 2;
    }
    return test_mmap(MAP_FIXED, "mmap(MAP_FIXED)") || test_mmap(0, "mmap(hint)");
#else
    return test_mmap(MAP_FIXED_NOREPLACE, "mmap(MAP_FIXED_NOREPLACE)") || test_mmap(0, "mmap(hint)");
#endif
}
