// AET-092: mecanismos de publicação de código no macOS ARM64.
//
// Cada modo publica a página RX do Native Probe (`libprobe.so`) por um
// mecanismo do host e chama `aether_probe`. O roteiro
// `code_publication.py` assina cópias deste executável com perfis distintos
// e observa o resultado, o sinal e o relatório do macOS. Nenhum modo usa
// uma região simultaneamente gravável e executável no thread que escreve,
// exceto onde o próprio mecanismo a exige (`MAP_JIT`), e o relatório mostra
// a proteção efetiva consultada ao kernel.
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <libkern/OSCacheControl.h>
#include <mach-o/loader.h>
#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

typedef int (*probe_fn)(void);

#define MOVZ_W0(value) (0x52800000u | ((uint32_t)(value) << 5))
#define BENCH_ROUNDS 31
#define CALLS 20000000ull
#define AET103_THREAD_CALLS 250000ull
#define TOGGLES 1000000ull
#define MPROTECTS 20000ull

static size_t page;
static unsigned char *image;
static size_t entry;

static void fail(const char *what) {
  printf("falha: %s: %s (errno %d)\n", what, strerror(errno), errno);
  fflush(stdout);
  exit(10);
}

static void pthread_failure(const char *what, int error) {
  fprintf(stderr, "%s: %s (pthread error %d)\n", what, strerror(error), error);
  exit(10);
}

static void load_image(const char *path) {
  int fd = open(path, O_RDONLY);
  struct stat st;
  if (fd < 0 || fstat(fd, &st) || (size_t)st.st_size != page)
    fail("imagem da página RX");
  image = malloc(page);
  if (read(fd, image, page) != (ssize_t)page)
    fail("leitura da imagem");
  close(fd);
}

static void protection(const char *label, const void *at) {
  mach_vm_address_t address = (uintptr_t)at;
  mach_vm_size_t size;
  vm_region_basic_info_data_64_t info;
  mach_msg_type_number_t count = VM_REGION_BASIC_INFO_COUNT_64;
  mach_port_t object = MACH_PORT_NULL;
  if (mach_vm_region(mach_task_self(), &address, &size, VM_REGION_BASIC_INFO_64,
                     (vm_region_info_t)&info, &count, &object) != KERN_SUCCESS)
    fail("mach_vm_region");
  printf("%s: %c%c%c (máxima %c%c%c)\n", label,
         info.protection & VM_PROT_READ ? 'r' : '-',
         info.protection & VM_PROT_WRITE ? 'w' : '-',
         info.protection & VM_PROT_EXECUTE ? 'x' : '-',
         info.max_protection & VM_PROT_READ ? 'r' : '-',
         info.max_protection & VM_PROT_WRITE ? 'w' : '-',
         info.max_protection & VM_PROT_EXECUTE ? 'x' : '-');
}

static void call(const char *label, unsigned char *code) {
  printf("chamada: %s\n", label);
  fflush(stdout);
  int result = ((probe_fn)(code + entry))();
  printf("retorno: %d\n", result);
  fflush(stdout);
}

static uint64_t now(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW); }

static uint64_t footprint(void) {
  task_vm_info_data_t info;
  mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
  if (task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count))
    fail("task_info");
  return info.phys_footprint;
}

static unsigned char *reserve(size_t pages) {
  unsigned char *base = mmap(NULL, pages * page, PROT_NONE,
                             MAP_PRIVATE | MAP_ANON, -1, 0);
  if (base == MAP_FAILED)
    fail("reserva PROT_NONE");
  return base;
}

// Caminho atual do runner: cópia em páginas anônimas, RW e depois RX.
static unsigned char *publish_anon(size_t pages) {
  unsigned char *p = mmap(NULL, pages * page, PROT_READ | PROT_WRITE,
                          MAP_PRIVATE | MAP_ANON, -1, 0);
  if (p == MAP_FAILED)
    fail("mmap RW");
  for (size_t i = 0; i < pages; i++)
    memcpy(p + i * page, image, page);
  if (mprotect(p, pages * page, PROT_READ | PROT_EXEC))
    fail("mprotect RX");
  sys_icache_invalidate(p, pages * page);
  return p;
}

static unsigned char *map_jit(void *at, size_t pages) {
  int flags = MAP_PRIVATE | MAP_ANON | MAP_JIT | (at ? MAP_FIXED : 0);
  unsigned char *p = mmap(at, pages * page, PROT_READ | PROT_WRITE | PROT_EXEC,
                          flags, -1, 0);
  if (p == MAP_FAILED)
    fail("mmap MAP_JIT");
  return p;
}

static void jit_copy(unsigned char *p, size_t pages) {
  pthread_jit_write_protect_np(0);
  for (size_t i = 0; i < pages; i++)
    memcpy(p + i * page, image, page);
  pthread_jit_write_protect_np(1);
  sys_icache_invalidate(p, pages * page);
}

// Código Mach-O assinado: seção `__TEXT,__aether` do carregador gerado.
struct carrier {
  int fd;
  uint64_t offset, size;
  uint32_t sig_offset, sig_size;
};

static struct carrier open_carrier(const char *path) {
  struct carrier c = {.fd = open(path, O_RDONLY)};
  if (c.fd < 0)
    fail("abertura do Mach-O");
  struct mach_header_64 header;
  if (pread(c.fd, &header, sizeof header, 0) != sizeof header ||
      header.magic != MH_MAGIC_64)
    fail("cabeçalho Mach-O");
  unsigned char *commands = malloc(header.sizeofcmds);
  if (pread(c.fd, commands, header.sizeofcmds, sizeof header) !=
      (ssize_t)header.sizeofcmds)
    fail("comandos Mach-O");
  for (uint32_t i = 0, at = 0; i < header.ncmds; i++) {
    struct load_command *lc = (struct load_command *)(commands + at);
    if (lc->cmd == LC_SEGMENT_64) {
      struct segment_command_64 *seg = (struct segment_command_64 *)lc;
      struct section_64 *sect = (struct section_64 *)(seg + 1);
      for (uint32_t s = 0; s < seg->nsects; s++)
        if (!strncmp(sect[s].sectname, "__aether", 16)) {
          c.offset = sect[s].offset;
          c.size = sect[s].size;
        }
    } else if (lc->cmd == LC_CODE_SIGNATURE) {
      struct linkedit_data_command *sig = (struct linkedit_data_command *)lc;
      c.sig_offset = sig->dataoff;
      c.sig_size = sig->datasize;
    }
    at += lc->cmdsize;
  }
  free(commands);
  if (!c.size || c.offset % page || c.size % page)
    fail("seção __aether ausente ou desalinhada");
  return c;
}

static void register_signature(struct carrier *c) {
  fsignatures_t sig = {.fs_file_start = 0,
                       .fs_blob_start = (void *)(uintptr_t)c->sig_offset,
                       .fs_blob_size = c->sig_size};
  int rc = c->sig_size ? fcntl(c->fd, F_ADDFILESIGS_RETURN, &sig) : -1;
  printf("F_ADDFILESIGS_RETURN: %s\n", rc == 0 ? "aceito" : strerror(errno));
  char message[512] = "";
  fchecklv_t lv = {.lv_file_start = 0,
                   .lv_error_message_size = sizeof message,
                   .lv_error_message = message};
  rc = fcntl(c->fd, F_CHECK_LV, &lv);
  printf("F_CHECK_LV: %s%s%s\n", rc == 0 ? "aceito" : strerror(errno),
         message[0] ? " — " : "", message);
}

static unsigned char *map_carrier(struct carrier *c, unsigned char *at,
                                  size_t pages) {
  unsigned char *p = mmap(at, pages * page, PROT_READ | PROT_EXEC,
                          MAP_PRIVATE | MAP_FIXED, c->fd, (off_t)c->offset);
  if (p == MAP_FAILED)
    fail("mmap RX do Mach-O");
  return p;
}

static int write_callback(void *context) {
  memcpy(context, image, page);
  return 0;
}
PTHREAD_JIT_WRITE_ALLOW_CALLBACKS_NP(write_callback);

struct thread_call {
  unsigned char *code;
  int result;
  unsigned long calls;
};

static void *call_in_thread(void *argument) {
  struct thread_call *t = argument;
  for (unsigned long i = 0; i < t->calls; i++)
    t->result = ((probe_fn)(t->code + entry))();
  return NULL;
}

static int other_thread(unsigned char *code, unsigned long calls) {
  struct thread_call t = {.code = code, .calls = calls};
  pthread_t thread;
  if (pthread_create(&thread, NULL, call_in_thread, &t) ||
      pthread_join(thread, NULL))
    fail("thread");
  return t.result;
}

static int compare(const void *a, const void *b) {
  uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
  return (x > y) - (x < y);
}

static uint64_t median(uint64_t *values) {
  qsort(values, BENCH_ROUNDS, sizeof *values, compare);
  return values[BENCH_ROUNDS / 2];
}

struct aet103_thread_work {
  probe_fn function;
  pthread_mutex_t *start_mutex;
  pthread_cond_t *start_condition;
  unsigned *arrived;
  unsigned participants;
  uint64_t checksum;
};

static void aet103_wait_for_start(struct aet103_thread_work *work) {
  int error = pthread_mutex_lock(work->start_mutex);
  if (error != 0)
    pthread_failure("pthread_mutex_lock AET-103", error);
  ++*work->arrived;
  if (*work->arrived == work->participants) {
    error = pthread_cond_broadcast(work->start_condition);
    if (error != 0)
      pthread_failure("pthread_cond_broadcast AET-103", error);
  } else {
    while (*work->arrived < work->participants) {
      error = pthread_cond_wait(work->start_condition, work->start_mutex);
      if (error != 0)
        pthread_failure("pthread_cond_wait AET-103", error);
    }
  }
  error = pthread_mutex_unlock(work->start_mutex);
  if (error != 0)
    pthread_failure("pthread_mutex_unlock AET-103", error);
}

static void *aet103_thread_main(void *argument) {
  struct aet103_thread_work *work = argument;
  aet103_wait_for_start(work);
  uint64_t checksum = 0;
  for (uint64_t i = 0; i < AET103_THREAD_CALLS; i++) {
    int value = work->function();
    if (value != 42)
      fail("retorno inesperado na chamada concorrente AET-103");
    checksum += (uint64_t)value;
  }
  work->checksum = checksum;
  return NULL;
}

static void touch(unsigned char *p, size_t pages) {
  for (size_t i = 0; i < pages; i++)
    if (((probe_fn)(p + i * page + entry))() != 42)
      fail("retorno inesperado na medição");
}

// Publica `pages` páginas por rodada e mede publicação, primeira execução de
// cada página, chamada em regime e footprint físico.
static void bench(const char *kind, const char *carrier_path) {
  struct carrier c = {0};
  size_t pages = 64;
  int is_jit = !strcmp(kind, "jit");
  int is_aet103_carrier = !strcmp(kind, "aet103-carrier");
  int is_carrier = !strcmp(kind, "carrier") || is_aet103_carrier;
  if (is_carrier) {
    c = open_carrier(carrier_path);
    pages = c.size / page;
    uint64_t t0 = now();
    register_signature(&c);
    printf("registro da assinatura: %llu ns\n", now() - t0);
  }
  uint64_t publish[BENCH_ROUNDS], first[BENCH_ROUNDS];
  for (int r = 0; r < BENCH_ROUNDS; r++) {
    uint64_t footprint_before = is_aet103_carrier ? footprint() : 0;
    uint64_t reserve_start = now();
    unsigned char *base = is_carrier ? reserve(pages) : NULL;
    uint64_t reserve_ns = now() - reserve_start;
    uint64_t t0 = now();
    unsigned char *p = is_carrier ? map_carrier(&c, base, pages)
                       : is_jit   ? map_jit(NULL, pages)
                                  : publish_anon(pages);
    if (is_jit)
      jit_copy(p, pages);
    uint64_t t1 = now();
    touch(p, pages);
    uint64_t t2 = now();
    if (is_aet103_carrier) {
      uint64_t footprint_after = footprint();
      int64_t delta_kb = ((int64_t)footprint_after -
                          (int64_t)footprint_before) / 1024;
      printf("aet103\tmacho-signed\t%zu\tbatch\tphys_footprint_delta\t0\t%d\t0\t0"
             "\t0\t0\t0\t0\t%lld\n",
             pages * page, r, (long long)delta_kb);
    }
    publish[r] = (t1 - t0) / pages;
    first[r] = (t2 - t1) / pages;
    if (is_aet103_carrier) {
      printf("aet103\tmacho-signed\t%zu\tbatch\treserve\t0\t%d\t%llu\t%zu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, reserve_ns, pages * page);
      printf("aet103\tmacho-signed\t%zu\tbatch\tpublish_pipeline\t0\t%d\t%llu\t%zu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, t1 - t0, pages);
      printf("aet103\tmacho-signed\t%zu\tbatch\tpublish_pipeline_total\t0\t%d\t%llu\t%zu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, reserve_ns + t1 - t0, pages);
      printf("aet103\tmacho-signed\t%zu\tbatch\tfirst_exec\t0\t%d\t%llu\t%llu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, t2 - t1, (unsigned long long)pages * 42);
    }
    if (r == 0)
      printf("primeira rodada: publicação %llu ns/página, primeira execução "
             "%llu ns/página\n",
             publish[0], first[0]);
    uint64_t release_start = now();
    munmap(p, pages * page);
    if (is_aet103_carrier)
      printf("aet103\tmacho-signed\t%zu\tbatch\trelease\t0\t%d\t%llu\t%zu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, now() - release_start, pages * page);
  }
  printf("mediana de %d rodadas com %zu páginas: publicação %llu ns/página, "
         "primeira execução %llu ns/página\n",
         BENCH_ROUNDS, pages, median(publish), median(first));

  uint64_t before = footprint();
  unsigned char *base = is_carrier ? reserve(pages) : NULL;
  unsigned char *p = is_carrier ? map_carrier(&c, base, pages)
                     : is_jit   ? map_jit(NULL, pages)
                                : publish_anon(pages);
  if (is_jit)
    jit_copy(p, pages);
  touch(p, pages);
  uint64_t after = footprint();
  printf("footprint físico: %+lld KiB para %zu KiB de código\n",
         (long long)(((int64_t)after - (int64_t)before) / 1024),
         pages * page / 1024);

  probe_fn fn = (probe_fn)(p + entry);
  uint64_t steady[BENCH_ROUNDS];
  unsigned long long call_count = is_aet103_carrier ? 2000000ull : CALLS;
  for (int r = 0; r < BENCH_ROUNDS; ++r) {
    uint64_t checksum = 0;
    uint64_t t0 = now();
    for (unsigned long long i = 0; i < call_count; i++) {
      int value = fn();
      if (value != 42)
        fail("retorno inesperado");
      checksum += (uint64_t)value;
    }
    steady[r] = now() - t0;
    if (is_aet103_carrier)
      printf("aet103\tmacho-signed\t%zu\tbatch\tsteady_calls\t1\t%d\t%llu\t%llu"
             "\t0\t0\t0\t0\t0\n",
             pages * page, r, steady[r], checksum);
  }
  if (is_aet103_carrier) {
    const unsigned thread_counts[] = {1, 2, 4, 8};
    for (size_t thread_index = 0;
         thread_index < sizeof thread_counts / sizeof thread_counts[0];
         ++thread_index) {
      unsigned count = thread_counts[thread_index];
      for (int r = 0; r < BENCH_ROUNDS; r++) {
        pthread_t workers[8];
        struct aet103_thread_work work[8] = {0};
        pthread_mutex_t start_mutex;
        pthread_cond_t start_condition;
        unsigned arrived = 0;
        int error = pthread_mutex_init(&start_mutex, NULL);
        if (error != 0)
          pthread_failure("pthread_mutex_init AET-103", error);
        error = pthread_cond_init(&start_condition, NULL);
        if (error != 0)
          pthread_failure("pthread_cond_init AET-103", error);
        uint64_t t0 = now();
        for (unsigned i = 0; i < count; i++) {
          work[i].function = fn;
          work[i].start_mutex = &start_mutex;
          work[i].start_condition = &start_condition;
          work[i].arrived = &arrived;
          work[i].participants = count + 1;
          error = pthread_create(&workers[i], NULL, aet103_thread_main, &work[i]);
          if (error != 0)
            pthread_failure("pthread_create AET-103", error);
        }
        struct aet103_thread_work main_work = {
            .start_mutex = &start_mutex,
            .start_condition = &start_condition,
            .arrived = &arrived,
            .participants = count + 1,
        };
        aet103_wait_for_start(&main_work);
        for (unsigned i = 0; i < count; i++) {
          error = pthread_join(workers[i], NULL);
          if (error != 0)
            pthread_failure("pthread_join AET-103", error);
        }
        uint64_t elapsed = now() - t0;
        uint64_t checksum = 0;
        for (unsigned i = 0; i < count; i++)
          checksum += work[i].checksum;
        if (checksum != 42ull * AET103_THREAD_CALLS * count)
          fail("checksum concorrente AET-103");
        error = pthread_cond_destroy(&start_condition);
        if (error != 0)
          pthread_failure("pthread_cond_destroy AET-103", error);
        error = pthread_mutex_destroy(&start_mutex);
        if (error != 0)
          pthread_failure("pthread_mutex_destroy AET-103", error);
        printf("aet103\tmacho-signed\t%zu\tbatch\tthreaded_calls\t%u\t%d\t%llu\t%llu"
               "\t0\t0\t0\t0\t0\n",
               pages * page, count, r, elapsed, checksum);
      }
    }
  }
  printf("chamada em regime: %.3f ns\n",
         (double)median(steady) / call_count);

  if (is_jit) {
    uint64_t t0 = now();
    for (unsigned long long i = 0; i < TOGGLES; i++) {
      pthread_jit_write_protect_np(0);
      pthread_jit_write_protect_np(1);
    }
    printf("alternância W→X por thread: %.2f ns por par\n",
           (double)(now() - t0) / TOGGLES);
  } else if (!is_carrier) {
    uint64_t t0 = now();
    for (unsigned long long i = 0; i < MPROTECTS; i++) {
      if (mprotect(p, page, PROT_READ | PROT_WRITE) ||
          mprotect(p, page, PROT_READ | PROT_EXEC))
        fail("mprotect");
      sys_icache_invalidate(p, page);
    }
    printf("mprotect RW→RX de uma página: %.0f ns por par\n",
           (double)(now() - t0) / MPROTECTS);
  }
}

int main(int argc, char **argv) {
  page = (size_t)getpagesize();
  if (argc < 4) {
    fprintf(stderr, "uso: %s modo imagem entrada [mach-o|arquivo]\n", argv[0]);
    return 2;
  }
  const char *mode = argv[1], *extra = argc > 4 ? argv[4] : NULL;
  load_image(argv[2]);
  entry = strtoul(argv[3], NULL, 0);
  printf("modo: %s\npágina: %zu\njit suportado: %d\n", mode, page,
         pthread_jit_write_protect_supported_np());

  if (!strcmp(mode, "anon")) {
    unsigned char *p = publish_anon(1);
    protection("região", p);
    call("anônima RW→RX", p);
  } else if (!strcmp(mode, "jit") || !strcmp(mode, "jit-fixed")) {
    unsigned char *at = mode[3] ? reserve(3) + page : NULL;
    unsigned char *p = map_jit(at, 1);
    printf("MAP_JIT: %s\n", at ? "MAP_FIXED dentro da reserva" : "livre");
    jit_copy(p, 1);
    protection("região", p);
    call("MAP_JIT", p);
  } else if (!strcmp(mode, "jit-hint")) {
    // Posição de texto ELF entre segmentos: furo numa reserva e dica sem
    // MAP_FIXED.
    unsigned char *base = reserve(3), *at = base + page;
    if (munmap(at, page))
      fail("munmap do furo");
    unsigned char *p = mmap(at, page, PROT_READ | PROT_WRITE | PROT_EXEC,
                            MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0);
    if (p == MAP_FAILED)
      fail("mmap MAP_JIT com dica");
    printf("MAP_JIT com dica: %s\n",
           p == at ? "no furo pedido" : "fora do furo pedido");
    jit_copy(p, 1);
    protection("região", p);
    call("MAP_JIT no furo", p);
  } else if (!strcmp(mode, "jit-carve")) {
    // Imagem inteira em MAP_JIT, com as páginas de dados substituídas.
    unsigned char *p = map_jit(NULL, 3);
    jit_copy(p + page, 1);
    unsigned char *data[2] = {p, p + 2 * page};
    for (int i = 0; i < 2; i++) {
      unsigned char *q = mmap(data[i], page, PROT_READ | PROT_WRITE,
                              MAP_PRIVATE | MAP_ANON | MAP_FIXED, -1, 0);
      printf("dados MAP_FIXED sobre MAP_JIT: %s\n",
             q == data[i] ? "aceito" : strerror(errno));
    }
    protection("dados antes", p);
    protection("código", p + page);
    protection("dados depois", p + 2 * page);
    p[0] = 1;
    p[2 * page] = 2;
    printf("escrita nos dados em modo de execução: %d %d\n", p[0], p[2 * page]);
    call("MAP_JIT entre dados", p + page);
  } else if (!strcmp(mode, "jit-two")) {
    unsigned char *a = map_jit(NULL, 1), *b = map_jit(NULL, 1);
    jit_copy(a, 1);
    jit_copy(b, 1);
    call("primeira região MAP_JIT", a);
    call("segunda região MAP_JIT", b);
  } else if (!strcmp(mode, "jit-mprotect")) {
    // Contrato de visão única do ART: RX → gravável → RX.
    unsigned char *p = map_jit(NULL, 1);
    jit_copy(p, 1);
    printf("mprotect RX: %s\n",
           mprotect(p, page, PROT_READ | PROT_EXEC) ? strerror(errno) : "aceito");
    protection("após RX", p);
    call("MAP_JIT selado em RX", p);
    printf("mprotect RWX: %s\n",
           mprotect(p, page, PROT_READ | PROT_WRITE | PROT_EXEC) ? strerror(errno)
                                                                 : "aceito");
    printf("mprotect RW: %s\n",
           mprotect(p, page, PROT_READ | PROT_WRITE) ? strerror(errno) : "aceito");
    protection("após pedidos de escrita", p);
  } else if (!strcmp(mode, "jit-thread")) {
    unsigned char *p = map_jit(NULL, 1);
    jit_copy(p, 1);
    printf("outra thread: %d\n", other_thread(p, 1));
    pthread_jit_write_protect_np(0);
    printf("outra thread durante a janela de escrita desta: %d em 100000 "
           "chamadas\n",
           other_thread(p, 100000));
    uint32_t replacement = MOVZ_W0(43);
    memcpy(p + entry, &replacement, sizeof replacement);
    pthread_jit_write_protect_np(1);
    sys_icache_invalidate(p + entry, sizeof replacement);
    printf("outra thread após invalidação: %d\n", other_thread(p, 1));
    call("thread que escreveu", p);
  } else if (!strcmp(mode, "jit-write-in-exec")) {
    unsigned char *p = map_jit(NULL, 1);
    jit_copy(p, 1);
    printf("escrita com a thread em modo de execução\n");
    fflush(stdout);
    ((volatile unsigned char *)p)[entry] = 0;
    printf("escrita concluída\n");
  } else if (!strcmp(mode, "jit-exec-in-write")) {
    unsigned char *p = map_jit(NULL, 1);
    jit_copy(p, 1);
    pthread_jit_write_protect_np(0);
    call("com a thread em modo de escrita", p);
  } else if (!strcmp(mode, "jit-callback")) {
    unsigned char *p = map_jit(NULL, 1);
    int rc = pthread_jit_write_with_callback_np(write_callback, p);
    sys_icache_invalidate(p, page);
    printf("callback autorizado: %d\n", rc);
    call("MAP_JIT por callback", p);
  } else if (!strcmp(mode, "dual-shm")) {
    // Contrato de visão dupla do ART (memfd): RW e RX do mesmo objeto.
    char name[64];
    snprintf(name, sizeof name, "/aet092.%d", getpid());
    int fd = shm_open(name, O_RDWR | O_CREAT | O_EXCL, 0600);
    if (fd < 0)
      fail("shm_open");
    shm_unlink(name);
    if (ftruncate(fd, (off_t)page))
      fail("ftruncate");
    unsigned char *rw = mmap(NULL, page, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (rw == MAP_FAILED)
      fail("visão RW");
    unsigned char *rx = mmap(NULL, page, PROT_READ | PROT_EXEC, MAP_SHARED, fd, 0);
    if (rx == MAP_FAILED)
      fail("visão RX");
    memcpy(rw, image, page);
    sys_icache_invalidate(rx, page);
    protection("visão gravável", rw);
    protection("visão executável", rx);
    call("visão RX de memória compartilhada", rx);
  } else if (!strcmp(mode, "dual-remap") || !strcmp(mode, "jit-remap")) {
    int jit = mode[0] == 'j';
    unsigned char *rw = jit ? map_jit(NULL, 1)
                            : mmap(NULL, page, PROT_READ | PROT_WRITE,
                                   MAP_PRIVATE | MAP_ANON, -1, 0);
    if (rw == MAP_FAILED)
      fail("visão RW");
    mach_vm_address_t rx = 0;
    vm_prot_t current, maximum;
    kern_return_t kr = mach_vm_remap(
        mach_task_self(), &rx, page, 0, VM_FLAGS_ANYWHERE, mach_task_self(),
        (uintptr_t)rw, FALSE, &current, &maximum, VM_INHERIT_NONE);
    if (kr) {
      printf("falha: mach_vm_remap: %s\n", mach_error_string(kr));
      return 10;
    }
    printf("mach_vm_remap: aceito\n");
    printf("mprotect RX do alias: %s\n",
           mprotect((void *)rx, page, PROT_READ | PROT_EXEC) ? strerror(errno)
                                                             : "aceito");
    if (jit)
      jit_copy(rw, 1);
    else
      memcpy(rw, image, page);
    sys_icache_invalidate((void *)rx, page);
    protection("visão gravável", rw);
    protection("alias executável", (void *)rx);
    call("alias RX", (unsigned char *)rx);
  } else if (!strcmp(mode, "file-raw")) {
    int fd = open(extra, O_RDONLY);
    if (fd < 0)
      fail("abertura do arquivo sem assinatura");
    unsigned char *base = reserve(3);
    unsigned char *p = mmap(base + page, page, PROT_READ | PROT_EXEC,
                            MAP_PRIVATE | MAP_FIXED, fd, 0);
    if (p == MAP_FAILED)
      fail("mmap RX do arquivo sem assinatura");
    protection("região", p);
    call("arquivo sem assinatura", p);
  } else if (!strcmp(mode, "carrier") || !strcmp(mode, "carrier-nosig")) {
    struct carrier c = open_carrier(extra);
    printf("seção __aether: offset 0x%llx, %llu bytes; assinatura %u bytes\n",
           c.offset, c.size, c.sig_size);
    if (!strcmp(mode, "carrier"))
      register_signature(&c);
    unsigned char *base = reserve(3);
    unsigned char *p = map_carrier(&c, base + page, 1);
    protection("região", p);
    call("página do Mach-O assinado na reserva", p);
  } else if (!strcmp(mode, "dlopen")) {
    void *handle = dlopen(extra, RTLD_NOW | RTLD_LOCAL);
    if (!handle) {
      printf("dlopen: %s\n", dlerror());
      return 10;
    }
    unsigned char *p = dlsym(handle, "aether_carrier");
    if (!p) {
      printf("dlsym: %s\n", dlerror());
      return 10;
    }
    protection("região", p);
    call("Mach-O carregado pelo dyld", p);
  } else if (!strncmp(mode, "bench-", 6)) {
    bench(mode + 6, extra);
  } else {
    fprintf(stderr, "modo desconhecido: %s\n", mode);
    return 2;
  }
  return 0;
}
