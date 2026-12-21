/* Passive observation of the Darwin host statistics ABI and units. */
#include <assert.h>
#include <inttypes.h>
#include <mach/mach.h>
#include <mach/host_info.h>
#include <mach/vm_statistics.h>
#include <stdio.h>
#include <sys/sysctl.h>
#include <unistd.h>

static vm_statistics64_data_t observe(mach_port_t host,
                                      mach_msg_type_number_t request,
                                      uint64_t page, uint64_t total) {
    vm_statistics64_data_t vm = {0};
    mach_msg_type_number_t count = request;
    kern_return_t result = host_statistics64(host, HOST_VM_INFO64,
                                             (host_info64_t)&vm, &count);
    printf("request=%u returned=%u words status=%d\n", request, count, result);
    assert(result == KERN_SUCCESS);
    assert(count >= HOST_VM_INFO64_REV0_COUNT && count <= request);
    uint64_t free_bytes = (uint64_t)vm.free_count * page;
    uint64_t speculative_bytes = (uint64_t)vm.speculative_count * page;
    assert(speculative_bytes <= free_bytes && free_bytes <= total);
    printf("free_bytes=%" PRIu64 " speculative_bytes=%" PRIu64 "\n",
           free_bytes, speculative_bytes);
    if (count >= HOST_VM_INFO64_REV1_COUNT) {
        assert(vm.total_uncompressed_pages_in_compressor <= UINT64_MAX / page);
        printf("compressor_bytes=%" PRIu64 " uncompressed_equivalent_bytes=%" PRIu64
               " compressions_pages=%" PRIu64 " decompressions_pages=%" PRIu64
               " swapins_pages=%" PRIu64 " swapouts_pages=%" PRIu64 "\n",
               (uint64_t)vm.compressor_page_count * page,
               vm.total_uncompressed_pages_in_compressor * page,
               vm.compressions, vm.decompressions, vm.swapins, vm.swapouts);
    }
    return vm;
}

int main(void) {
    long size = sysconf(_SC_PAGESIZE);
    assert(size > 0);
    uint64_t total;
    size_t length = sizeof(total);
    assert(sysctlbyname("hw.memsize", &total, &length, NULL, 0) == 0);
    assert(length == sizeof(total) && total > (uint64_t)size);
    struct xsw_usage swap;
    length = sizeof(swap);
    assert(sysctlbyname("vm.swapusage", &swap, &length, NULL, 0) == 0);
    assert(length == sizeof(swap));
    assert(swap.xsu_used <= swap.xsu_total && swap.xsu_avail <= swap.xsu_total);
    printf("page=%ld total_bytes=%" PRIu64 " swap_struct_bytes=%zu "
           "swap_total_bytes=%" PRIu64 " swap_used_bytes=%" PRIu64
           " swap_free_bytes=%" PRIu64 " swap_page=%u\n",
           size, total, length, swap.xsu_total, swap.xsu_used, swap.xsu_avail,
           swap.xsu_pagesize);
    mach_port_t host = mach_host_self();
    assert(MACH_PORT_VALID(host));
    vm_statistics64_data_t first = observe(host, HOST_VM_INFO64_REV1_COUNT, (uint64_t)size, total);
    observe(host, HOST_VM_INFO64_REV0_COUNT, (uint64_t)size, total);
    vm_statistics64_data_t second = observe(host, HOST_VM_INFO64_COUNT, (uint64_t)size, total);
    assert(second.compressions >= first.compressions);
    assert(second.decompressions >= first.decompressions);
    assert(second.swapins >= first.swapins && second.swapouts >= first.swapouts);
    assert(mach_port_deallocate(mach_task_self(), host) == KERN_SUCCESS);
}
