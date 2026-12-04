#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
int main(void) {
  size_t size = getpagesize();
  unsigned char *p =
      mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
  if (p == MAP_FAILED)
    return 1;
  p[0] = 42;
  if (mprotect(p, size, PROT_EXEC))
    return 2;
  mach_vm_address_t addr = (uintptr_t)p;
  mach_vm_size_t n;
  vm_region_basic_info_data_64_t info;
  mach_msg_type_number_t count = VM_REGION_BASIC_INFO_COUNT_64;
  mach_port_t obj = 0;
  if (mach_vm_region(mach_task_self(), &addr, &n, VM_REGION_BASIC_INFO_64,
                     (vm_region_info_t)&info, &count, &obj))
    return 3;
  int pid = fork(), st;
  if (pid < 0)
    return 4;
  if (!pid)
    _exit(*(volatile unsigned char *)p);
  if (waitpid(pid, &st, 0) < 0)
    return 5;
  printf("protection=%d read_exit=%d signal=%d\n", info.protection,
         WIFEXITED(st) ? WEXITSTATUS(st) : -1,
         WIFSIGNALED(st) ? WTERMSIG(st) : 0);
}
