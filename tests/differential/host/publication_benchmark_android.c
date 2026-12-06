#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <time.h>
#include <unistd.h>

typedef uint32_t (*code_fn)(void);

enum { ROUNDS = 31, STEADY_CALLS = 2000000, THREAD_CALLS = 250000, TOGGLES = 1000 };

struct thread_work {
  code_fn code;
  pthread_barrier_t *barrier;
  uint64_t checksum;
};

static size_t page_size;

static void pthread_failure(const char *operation, int error) {
  fprintf(stderr, "%s: %s (pthread error %d)\n", operation, strerror(error), error);
  exit(3);
}

static void barrier_wait(pthread_barrier_t *barrier) {
  int result = pthread_barrier_wait(barrier);
  if (result != 0 && result != PTHREAD_BARRIER_SERIAL_THREAD)
    pthread_failure("pthread_barrier_wait", result);
}

static uint64_t now_ns(void) {
  struct timespec value;
  if (clock_gettime(CLOCK_MONOTONIC_RAW, &value) != 0) {
    perror("clock_gettime");
    exit(2);
  }
  return (uint64_t)value.tv_sec * 1000000000ull + (uint64_t)value.tv_nsec;
}

static void cpu_time(uint64_t *user_us, uint64_t *system_us) {
  struct rusage usage;
  if (getrusage(RUSAGE_SELF, &usage) != 0) {
    perror("getrusage");
    exit(2);
  }
  *user_us = (uint64_t)usage.ru_utime.tv_sec * 1000000ull + usage.ru_utime.tv_usec;
  *system_us = (uint64_t)usage.ru_stime.tv_sec * 1000000ull + usage.ru_stime.tv_usec;
}

static void memory_kb(uint64_t *rss, uint64_t *private_kb) {
  FILE *file = fopen("/proc/self/smaps_rollup", "r");
  if (file == NULL)
    perror("/proc/self/smaps_rollup");
  if (file == NULL)
    exit(3);
  char line[256];
  *rss = 0;
  *private_kb = 0;
  while (fgets(line, sizeof line, file) != NULL) {
    unsigned long long value;
    if (sscanf(line, "Rss: %llu kB", &value) == 1)
      *rss = value;
    else if (sscanf(line, "Private_Clean: %llu kB", &value) == 1)
      *private_kb += value;
    else if (sscanf(line, "Private_Dirty: %llu kB", &value) == 1)
      *private_kb += value;
  }
  fclose(file);
}

static void emit(size_t size, const char *mode, const char *operation,
                 unsigned threads, unsigned round, uint64_t elapsed,
                 uint64_t checksum, uint64_t user_us, uint64_t system_us,
                 uint64_t rss_kb, uint64_t private_kb) {
  printf("aet103\tandroid-linux-bionic\t%zu\t%s\t%s\t%u\t%u\t%" PRIu64
         "\t%" PRIu64 "\t%" PRIu64 "\t%" PRIu64 "\t%" PRIu64 "\t%" PRIu64 "\n",
         size, mode, operation, threads, round, elapsed, checksum, user_us,
         system_us, rss_kb, private_kb);
}

static void *thread_main(void *argument) {
  struct thread_work *work = argument;
  barrier_wait(work->barrier);
  uint64_t sum = 0;
  for (size_t i = 0; i < THREAD_CALLS; ++i)
    sum += work->code();
  work->checksum = sum;
  return NULL;
}

static uint64_t run_calls(code_fn code, size_t count) {
  uint64_t checksum = 0;
  for (size_t i = 0; i < count; ++i) {
    uint32_t value = code();
    if (value != 42) {
      fprintf(stderr, "checksum call mismatch: %u\n", value);
      exit(4);
    }
    checksum += value;
  }
  return checksum;
}

static void run_round(const unsigned char *image, size_t size,
                     const char *mode, unsigned round) {
  const size_t pages = size / page_size;
  uint64_t user_before, system_before, user_after, system_after;
  uint64_t rss, private_kb;
  cpu_time(&user_before, &system_before);

  uint64_t start = now_ns();
  unsigned char *base = mmap(NULL, size, PROT_NONE,
                             MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
  if (base == MAP_FAILED) {
    perror("reserve mmap");
    exit(3);
  }
  uint64_t reserve_ns = now_ns() - start;
  emit(size, mode, "reserve", 0, round, reserve_ns, size, 0, 0, 0, 0);

  start = now_ns();
  if (mprotect(base, size, PROT_READ | PROT_WRITE) != 0) {
    perror("mprotect RW");
    exit(3);
  }
  uint64_t protect_rw_ns = now_ns() - start;
  emit(size, mode, "protect_rw", 0, round, protect_rw_ns, pages, 0, 0, 0, 0);

  unsigned char *touch_base = mmap(NULL, size, PROT_NONE,
                                   MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
  if (touch_base == MAP_FAILED ||
      mprotect(touch_base, size, PROT_READ | PROT_WRITE) != 0) {
    perror("first-touch mapping");
    exit(3);
  }
  start = now_ns();
  for (size_t offset = 0; offset < size; offset += page_size)
    touch_base[offset] = 0;
  emit(size, mode, "first_touch", 0, round, now_ns() - start, pages, 0, 0, 0, 0);
  if (munmap(touch_base, size) != 0) {
    perror("munmap first-touch mapping");
    exit(3);
  }

  uint64_t copy_ns = 0, protect_ns = 0, icache_ns = 0;
  if (strcmp(mode, "individual_page_calls") == 0) {
    for (size_t offset = 0; offset < size; offset += page_size) {
      start = now_ns();
      memcpy(base + offset, image + offset, page_size);
      copy_ns += now_ns() - start;

      start = now_ns();
      if (mprotect(base + offset, page_size, PROT_READ | PROT_EXEC) != 0) {
        perror("mprotect RX individual");
        exit(3);
      }
      protect_ns += now_ns() - start;

      start = now_ns();
      __builtin___clear_cache((char *)(base + offset),
                              (char *)(base + offset + page_size));
      icache_ns += now_ns() - start;
    }
  } else {
    start = now_ns();
    memcpy(base, image, size);
    copy_ns = now_ns() - start;

    start = now_ns();
    if (mprotect(base, size, PROT_READ | PROT_EXEC) != 0) {
      perror("mprotect RX");
      exit(3);
    }
    protect_ns = now_ns() - start;

    start = now_ns();
    __builtin___clear_cache((char *)base, (char *)(base + size));
    icache_ns = now_ns() - start;
  }
  emit(size, mode, "copy_code", 0, round, copy_ns, size, 0, 0, 0, 0);
  emit(size, mode, "protect_rx", 0, round, protect_ns, pages, 0, 0, 0, 0);
  emit(size, mode, "icache_invalidate", 0, round, icache_ns, pages, 0, 0, 0, 0);
  emit(size, mode, "publish_pipeline", 0, round,
       protect_rw_ns + copy_ns + protect_ns + icache_ns, pages, 0, 0, 0, 0);
  emit(size, mode, "publish_pipeline_total", 0, round,
       reserve_ns + protect_rw_ns + copy_ns + protect_ns + icache_ns,
       pages, 0, 0, 0, 0);

  start = now_ns();
  uint64_t checksum = 0;
  for (size_t page = 0; page < pages; ++page) {
    code_fn code = (code_fn)(base + page * page_size);
    uint32_t value = code();
    if (value != 42) {
      fprintf(stderr, "checksum first execution mismatch: %u\n", value);
      exit(4);
    }
    checksum += value;
  }
  uint64_t first_exec_ns = now_ns() - start;
  if (checksum != 42 * pages) {
    fprintf(stderr, "checksum first execution mismatch: %" PRIu64 "\n", checksum);
    exit(4);
  }
  memory_kb(&rss, &private_kb);
  emit(size, mode, "first_exec", 0, round, first_exec_ns, checksum, 0, 0,
       rss, private_kb);

  start = now_ns();
  checksum = run_calls((code_fn)base, STEADY_CALLS);
  uint64_t steady_ns = now_ns() - start;
  if (checksum != 42ull * STEADY_CALLS) {
    fprintf(stderr, "checksum steady execution mismatch: %" PRIu64 "\n", checksum);
    exit(4);
  }
  emit(size, mode, "steady_calls", 1, round, steady_ns, checksum, 0, 0,
       rss, private_kb);

  const unsigned thread_counts[] = {1, 2, 4, 8};
  for (size_t thread_index = 0;
       thread_index < sizeof thread_counts / sizeof thread_counts[0];
       ++thread_index) {
    unsigned count = thread_counts[thread_index];
    pthread_t workers[8];
    struct thread_work work[8] = {0};
    pthread_barrier_t barrier;
    start = now_ns();
    int error = pthread_barrier_init(&barrier, NULL, count + 1);
    if (error != 0)
      pthread_failure("pthread_barrier_init", error);
    for (unsigned i = 0; i < count; ++i) {
      work[i].code = (code_fn)base;
      work[i].barrier = &barrier;
      error = pthread_create(&workers[i], NULL, thread_main, &work[i]);
      if (error != 0)
        pthread_failure("pthread_create", error);
    }
    barrier_wait(&barrier);
    for (unsigned i = 0; i < count; ++i) {
      error = pthread_join(workers[i], NULL);
      if (error != 0)
        pthread_failure("pthread_join", error);
    }
    uint64_t elapsed = now_ns() - start;
    checksum = 0;
    for (unsigned i = 0; i < count; ++i)
      checksum += work[i].checksum;
    error = pthread_barrier_destroy(&barrier);
    if (error != 0)
      pthread_failure("pthread_barrier_destroy", error);
    if (checksum != 42ull * THREAD_CALLS * count) {
      fprintf(stderr, "checksum threaded execution mismatch\n");
      exit(4);
    }
    emit(size, mode, "threaded_calls", count, round, elapsed, checksum, 0, 0,
         rss, private_kb);
  }

  start = now_ns();
  if (mprotect(base, page_size, PROT_READ | PROT_WRITE) != 0) {
    perror("mprotect RW before toggle");
    exit(3);
  }
  for (unsigned i = 0; i < TOGGLES; ++i) {
    if (mprotect(base, page_size, PROT_READ | PROT_EXEC) != 0) {
      perror("mprotect RW/RX toggle");
      exit(3);
    }
    __builtin___clear_cache((char *)base, (char *)(base + page_size));
    if (mprotect(base, page_size, PROT_READ | PROT_WRITE) != 0) {
      perror("mprotect RX/RW toggle");
      exit(3);
    }
  }
  emit(size, mode, "rw_rx_rw_toggle_pair", 0, round,
       (now_ns() - start) / TOGGLES, TOGGLES, 0, 0, rss, private_kb);
  if (mprotect(base, page_size, PROT_READ | PROT_EXEC) != 0) {
    perror("mprotect RX after toggle");
    exit(3);
  }

  start = now_ns();
  if (munmap(base, size) != 0) {
    perror("munmap");
    exit(3);
  }
  emit(size, mode, "release", 0, round, now_ns() - start, size, 0, 0, 0, 0);
  cpu_time(&user_after, &system_after);
  emit(size, mode, "process_cpu", 0, round, 0, 0,
       user_after - user_before, system_after - system_before, 0, 0);
}

int main(int argc, char **argv) {
  if (argc != 3) {
    fprintf(stderr, "usage: %s <code-image> <batch|individual_page_calls>\n", argv[0]);
    return 2;
  }
  page_size = (size_t)sysconf(_SC_PAGESIZE);
  if (page_size != 16384) {
    fprintf(stderr, "expected 16 KiB pages, got %zu\n", page_size);
    return 2;
  }
  FILE *input = fopen(argv[1], "rb");
  if (input == NULL) {
    perror("fopen code image");
    return 2;
  }
  if (fseek(input, 0, SEEK_END) != 0) {
    perror("fseek");
    return 2;
  }
  long length = ftell(input);
  if (length <= 0 || (size_t)length % page_size != 0 || fseek(input, 0, SEEK_SET) != 0) {
    fprintf(stderr, "invalid image length\n");
    return 2;
  }
  size_t size = (size_t)length;
  unsigned char *image = malloc(size);
  if (image == NULL || fread(image, 1, size, input) != size) {
    perror("read code image");
    return 2;
  }
  fclose(input);
  printf("aet103\tmeta\tpage_size\t%zu\n", page_size);
  for (unsigned round = 0; round < ROUNDS; ++round)
    run_round(image, size, argv[2], round);
  free(image);
  return 0;
}
