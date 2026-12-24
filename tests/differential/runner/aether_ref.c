/*
 * Runner de referência da suíte diferencial (AET-005).
 *
 * Executa no Android a mesma chamada que `aether call` e `aether probe`
 * fazem no Mac, mas carregando a biblioteca pelo linker do Android
 * (`dlopen`). A saída usa as mesmas linhas da CLI do Aether para que as
 * duas execuções possam ser comparadas campo a campo:
 *
 *   aether-ref call <biblioteca> <símbolo> [a [b]]   int64_t f(int64_t...)
 *   aether-ref abi-probe <biblioteca> <símbolo> <nove inteiros>
 *   aether-ref probe <biblioteca>                    int32_t aether_probe(void)
 *   aether-ref lifecycle <biblioteca> <símbolo>      int64_t f(int64_t (*)(int64_t))
 *   aether-ref linux-memory <roteiro>                syscalls de memória (AET-015)
 *
 * Como no Aether, a carga e a chamada acontecem num processo filho, e o pai
 * relata a saída ou o sinal. Códigos de saída: 0 sucesso, 2 uso, 3 entrada
 * rejeitada pelo linker, 4 falha do host, 5 filho encerrado por sinal.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/futex.h>
#include <sched.h>
#include <pthread.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <stdatomic.h>
#include <time.h>
#include <inttypes.h>
#include <link.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <sys/ucontext.h>
#include <sys/utsname.h>
#include <unistd.h>

enum { OK = 0, USAGE = 2, REJECTED = 3, HOST = 4, CHILD_SIGNALED = 5 };

static const char *signal_name(int sig) {
    switch (sig) {
    case SIGILL: return "SIGILL";
    case SIGTRAP: return "SIGTRAP";
    case SIGABRT: return "SIGABRT";
    case SIGBUS: return "SIGBUS";
    case SIGFPE: return "SIGFPE";
    case SIGSEGV: return "SIGSEGV";
    default: return "outro";
    }
}

static const char *fault_code_name(int sig, int code) {
    if (sig == SIGSEGV && code == SEGV_MAPERR) return "SEGV_MAPERR";
    if (sig == SIGSEGV && code == SEGV_ACCERR) return "SEGV_ACCERR";
    if (sig == SIGBUS && code == BUS_ADRALN) return "BUS_ADRALN";
    if (sig == SIGBUS && code == BUS_ADRERR) return "BUS_ADRERR";
    if (sig == SIGTRAP && code == TRAP_BRKPT) return "TRAP_BRKPT";
    if (sig == SIGILL && code == ILL_ILLOPC) return "ILL_ILLOPC";
    return "outro";
}

/* Intervalo carregado da biblioteca, para filtrar /proc/self/maps. */
static uintptr_t image_base;
static size_t image_size;

/* Escrita segura em handler de sinal: apenas `write` e formatação local. */
static void put(const char *s) {
    ssize_t ignored = write(STDOUT_FILENO, s, strlen(s));
    (void)ignored;
}

static void put_hex(uintptr_t v) {
    char buf[2 + 16 + 1];
    int i = sizeof(buf) - 1;
    buf[i] = '\0';
    do {
        buf[--i] = "0123456789abcdef"[v & 0xf];
        v >>= 4;
    } while (v && i > 2);
    buf[--i] = 'x';
    buf[--i] = '0';
    put(buf + i);
}

static void put_dec(long v) {
    char buf[24];
    int i = sizeof(buf) - 1;
    int negative = v < 0;
    unsigned long u = negative ? -(unsigned long)v : (unsigned long)v;
    buf[i] = '\0';
    do {
        buf[--i] = (char)('0' + u % 10);
        u /= 10;
    } while (u);
    if (negative) buf[--i] = '-';
    put(buf + i);
}

/*
 * Registra o código da falta e devolve o controle ao kernel. Com
 * SA_RESETHAND a disposição volta ao padrão, a instrução é reexecutada e o
 * processo termina pelo mesmo sinal, que o pai observa.
 */
static void on_fault(int sig, siginfo_t *info, void *context) {
    (void)context;
    uintptr_t address = (uintptr_t)info->si_addr;
    put("falta: ");
    put(signal_name(sig));
    put(" código ");
    put(fault_code_name(sig, info->si_code));
    put(" (");
    put_dec(info->si_code);
    put(")");
    if (image_size && address >= image_base && address - image_base < image_size) {
        put(" em +");
        put_hex(address - image_base);
    }
    put("\n");
}

struct lookup {
    const char *path;
    uintptr_t base;
    size_t size;
};

static int find_image(struct dl_phdr_info *info, size_t size, void *data) {
    (void)size;
    struct lookup *lookup = data;
    if (!info->dlpi_name || strcmp(info->dlpi_name, lookup->path) != 0) return 0;
    uintptr_t end = 0;
    for (int i = 0; i < info->dlpi_phnum; i++) {
        const ElfW(Phdr) *ph = &info->dlpi_phdr[i];
        if (ph->p_type == PT_LOAD && ph->p_vaddr + ph->p_memsz > end) end = ph->p_vaddr + ph->p_memsz;
    }
    uintptr_t page = (uintptr_t)sysconf(_SC_PAGESIZE);
    lookup->base = info->dlpi_addr;
    lookup->size = (end + page - 1) & ~(page - 1);
    return 1;
}

/*
 * Imprime as regiões de /proc/self/maps dentro do intervalo da imagem,
 * relativas à base e unindo vizinhas com a mesma proteção, como a consulta
 * por mach_vm_region do Aether. Retorna o número de regiões encontradas.
 */
static int print_regions(uintptr_t base, size_t size, const char *prefix, int *wx) {
    FILE *maps = fopen("/proc/self/maps", "r");
    if (!maps) return -1;
    char line[512];
    uintptr_t run_start = 0, run_end = 0;
    char run_perm[4] = "";
    int count = 0;
    *wx = 0;
    while (fgets(line, sizeof(line), maps)) {
        uintptr_t start, end;
        char perm[5];
        if (sscanf(line, "%" SCNxPTR "-%" SCNxPTR " %4s", &start, &end, perm) != 3) continue;
        uintptr_t lo = base, hi = base + size;
        if (end <= lo || start >= hi) continue;
        if (start < lo) start = lo;
        if (end > hi) end = hi;
        perm[3] = '\0';
        if (perm[1] == 'w' && perm[2] == 'x') *wx = 1;
        if (count && start == run_end && strcmp(perm, run_perm) == 0) {
            run_end = end;
            continue;
        }
        if (count && prefix)
            printf("%s  +0x%05" PRIxPTR "..+0x%05" PRIxPTR " %s\n", prefix, run_start - lo, run_end - lo, run_perm);
        run_start = start;
        run_end = end;
        strcpy(run_perm, perm);
        count++;
    }
    if (count && prefix)
        printf("%s  +0x%05" PRIxPTR "..+0x%05" PRIxPTR " %s\n", prefix, run_start - base, run_end - base, run_perm);
    fclose(maps);
    return count;
}

/* Proteção da pilha principal depois da carga, para os casos com
 * PT_GNU_STACK. */
static void print_stack(void) {
    FILE *maps = fopen("/proc/self/maps", "r");
    if (!maps) return;
    char line[512];
    while (fgets(line, sizeof(line), maps)) {
        char perm[5];
        if (strstr(line, "[stack]") && sscanf(line, "%*" SCNxPTR "-%*" SCNxPTR " %4s", perm) == 1) {
            perm[3] = '\0';
            printf("pilha: %s\n", perm);
        }
    }
    fclose(maps);
}

enum call_mode { CALL_INTEGERS, NATIVE_PROBE, ABI_PROBE, LIFECYCLE };

typedef int64_t (*abi_callback)(int64_t);
typedef int16_t (*mixed_function)(int8_t, uint16_t, int64_t, int64_t, int64_t,
                                  int64_t, int64_t, abi_callback, int8_t, uint16_t);

static int64_t measured_callback(int64_t value) {
    int64_t result = (int64_t)(2 * (uint64_t)value + 3);
    printf("abi: callback(%" PRId64 ") = %" PRId64 "\n", value, result);
    return result;
}

/* Chamado pelos finalizadores do convidado durante o dlclose. */
static int64_t finalizer(int64_t step) {
    printf("ciclo: finalizador %" PRId64 "\n", step);
    return step;
}

/*
 * Roteiro de memória (AET-015): as mesmas syscalls cruas que o convidado faz,
 * no formato de tests/fixtures/linux-memory/README.md. Todos os passos rodam
 * antes da primeira linha impressa, como no lado Mac.
 */
enum { MAX_STEPS = 64, LINE = 96 };

static int memory_value(const char *token, char labels[][16], const uint64_t *values, int count,
                        uint64_t *out) {
    char *end;
    if (token[0] == '@') {
        char name[16];
        const char *plus = strchr(token, '+');
        size_t len = plus ? (size_t)(plus - token - 1) : strlen(token + 1);
        if (len >= sizeof(name)) return -1;
        memcpy(name, token + 1, len);
        name[len] = '\0';
        for (int i = 0; i < count; i++) {
            if (strcmp(labels[i], name) == 0) {
                uint64_t offset = plus ? strtoull(plus + 1, &end, 0) : 0;
                if (plus && *end) return -1;
                *out = values[i] + offset;
                return 0;
            }
        }
        return -1;
    }
    *out = token[0] == '-' ? (uint64_t)strtoll(token, &end, 0) : strtoull(token, &end, 0);
    return *end ? -1 : 0;
}

static void memory_protection(uint64_t address, char *out, size_t size) {
    snprintf(out, size, "protecao ausente");
    FILE *maps = fopen("/proc/self/maps", "r");
    if (!maps) return;
    char line[512];
    while (fgets(line, sizeof(line), maps)) {
        unsigned long start, end;
        char perms[5];
        if (sscanf(line, "%lx-%lx %4s", &start, &end, perms) == 3 && address >= start &&
            address < end) {
            snprintf(out, size, "protecao %.3s", perms);
            break;
        }
    }
    fclose(maps);
}

/* Mesma instrução e retomada do lado macOS em signal_context.rs. */
extern uint64_t aether_signal_fault(uintptr_t address);
__asm__(".pushsection .text\n"
        ".balign 4\n"
        "aether_signal_fault:\n"
        "ldr x0, [x0]\n"
        "ret\n"
        ".popsection\n");

static volatile sig_atomic_t signal_ok;
static uintptr_t signal_stack;
static size_t signal_stack_size;

static void signal_handler(int sig, siginfo_t *info, void *opaque) {
    ucontext_t *context = opaque;
    const uintptr_t here = (uintptr_t)&context;
    sigset_t mask;
    signal_ok = sig == SIGSEGV && info->si_signo == SIGSEGV && !info->si_addr &&
        context->uc_mcontext.pc == (uintptr_t)aether_signal_fault &&
        here >= signal_stack && here < signal_stack + signal_stack_size &&
        sigprocmask(SIG_SETMASK, NULL, &mask) == 0 && sigismember(&mask, SIGUSR1) == 1;
    context->uc_mcontext.regs[0] = 42;
    context->uc_mcontext.pc += 4;
}

static int signal_probe(void) {
    signal_stack_size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    void *memory = mmap(NULL, signal_stack_size, PROT_READ | PROT_WRITE,
                        MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (memory == MAP_FAILED) return 1;
    signal_stack = (uintptr_t)memory;
    stack_t alt = {.ss_sp = memory, .ss_size = signal_stack_size};
    if (sigaltstack(&alt, NULL) != 0) return 2;
    sigset_t mask;
    sigemptyset(&mask);
    sigaddset(&mask, SIGUSR2);
    if (sigprocmask(SIG_SETMASK, &mask, NULL) != 0) return 3;
    struct sigaction action = {.sa_sigaction = signal_handler, .sa_flags = SA_ONSTACK | SA_SIGINFO};
    sigemptyset(&action.sa_mask);
    sigaddset(&action.sa_mask, SIGUSR1);
    if (sigaction(SIGSEGV, &action, NULL) != 0) return 4;
    action.sa_flags |= 0xc00; /* SA_UNSUPPORTED | SA_EXPOSE_TAGBITS. */
    struct sigaction current = {};
    if (sigaction(SIGSEGV, &action, NULL) != 0 || sigaction(SIGSEGV, NULL, &current) != 0 ||
        current.sa_flags != (SA_ONSTACK | SA_SIGINFO | 0x800)) return 9;
    if (aether_signal_fault(0) != 42 || !signal_ok) return 5;
    if (sigprocmask(SIG_SETMASK, NULL, &mask) != 0 || sigismember(&mask, SIGUSR2) != 1 ||
        sigismember(&mask, SIGUSR1) != 0 || sigismember(&mask, SIGSEGV) != 0) return 6;
    pid_t pid = fork();
    if (pid == 0) {
        signal(SIGSEGV, SIG_DFL);
        aether_signal_fault(0);
        _exit(99);
    }
    int status = 0;
    if (pid < 0 || waitpid(pid, &status, 0) != pid || !WIFSIGNALED(status) ||
        WTERMSIG(status) != SIGSEGV) return 7;
    alt.ss_flags = SS_DISABLE;
    return sigaltstack(&alt, NULL) != 0 || munmap(memory, signal_stack_size) != 0 ? 8 : 0;
}

struct file_reader {
    pthread_barrier_t *start;
    int fd;
    char *byte;
    int ok;
};

static void *read_concurrently(void *opaque) {
    struct file_reader *reader = opaque;
    pthread_barrier_wait(reader->start);
    reader->ok = syscall(__NR_read, reader->fd, reader->byte, 1) == 1 && *reader->byte == '#' &&
        syscall(__NR_read, reader->fd, reader->byte, 1) == 1 && *reader->byte == ' ';
    return NULL;
}

static int file_concurrent(int first, int second, char *buffer) {
    pthread_barrier_t start;
    if (pthread_barrier_init(&start, NULL, 2) != 0) return 1;
    struct file_reader readers[] = {{&start, first, buffer, 0}, {&start, second, buffer + 1, 0}};
    pthread_t threads[2];
    for (int i = 0; i < 2; ++i)
        if (pthread_create(&threads[i], NULL, read_concurrently, &readers[i]) != 0) _exit(4);
    for (int i = 0; i < 2; ++i)
        if (pthread_join(threads[i], NULL) != 0) return 2;
    return pthread_barrier_destroy(&start) != 0 || !readers[0].ok || !readers[1].ok;
}

struct thread_words {
    _Atomic unsigned gate, child_tid;
    int pid;
    _Atomic int success;
};

static int linux_thread(void *arg) {
    struct thread_words *w = arg;
    long tid = syscall(__NR_gettid);
    if (tid <= 0 || tid == w->pid || syscall(__NR_getpid) != w->pid ||
        syscall(__NR_set_tid_address, &w->child_tid) != tid) return 1;
    atomic_store(&w->child_tid, (unsigned)tid);
    if (syscall(__NR_futex, &w->gate, FUTEX_WAIT_PRIVATE, 0, NULL) != 0) return 2;
    if (syscall(__NR_gettid) != tid) return 3;
    atomic_store(&w->success, 1);
    return 0;
}

static int threads_probe(void) {
    struct thread_words *w = mmap(NULL, 16384, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    void *stack = mmap(NULL, 65536, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (w == MAP_FAILED || stack == MAP_FAILED) return 1;
    w->pid = getpid();
    if (syscall(__NR_gettid) != w->pid) return 2;
    struct timespec timeout = { .tv_nsec = 25000000 };
    if (syscall(__NR_futex, &w->gate, FUTEX_WAIT_PRIVATE, 1, &timeout) != -1 || errno != EAGAIN ||
        syscall(__NR_futex, (char *)&w->gate + 1, FUTEX_WAIT_PRIVATE, 0, &timeout) != -1 || errno != EINVAL ||
        syscall(__NR_futex, &w->gate, FUTEX_WAIT_PRIVATE, 0, (void *)1) != -1 || errno != EFAULT) return 3;
    struct timespec before, after;
    if (clock_gettime(CLOCK_MONOTONIC, &before) ||
        syscall(__NR_futex, &w->gate, FUTEX_WAIT_PRIVATE, 0, &timeout) != -1 || errno != ETIMEDOUT ||
        clock_gettime(CLOCK_MONOTONIC, &after)) return 4;
    long elapsed = (after.tv_sec-before.tv_sec)*1000000000 + after.tv_nsec-before.tv_nsec;
    if (elapsed < timeout.tv_nsec) return 5;
    printf("memoria: futex_erros EAGAIN EINVAL EFAULT ETIMEDOUT\n");

    int child = clone(linux_thread, (char *)stack + 65536,
                      CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD, w);
    if (child < 0) return 6;
    // O filho usa apenas syscalls e seus atomics. O timeout do runner contém falhas.
    while (atomic_load(&w->child_tid) == 0) sched_yield();
    long count;
    while ((count = syscall(__NR_futex, &w->gate, FUTEX_WAKE_PRIVATE, 1)) == 0) sched_yield();
    if (count != 1) return 7;
    struct timespec exit_timeout = { .tv_sec = 2 };
    long result = syscall(__NR_futex, &w->child_tid, FUTEX_WAIT, child, &exit_timeout);
    if ((result != 0 && errno != EAGAIN) || atomic_load(&w->child_tid) != 0 ||
        !atomic_load(&w->success) || syscall(__NR_futex, &w->gate, FUTEX_WAKE_PRIVATE, 1) != 0 ||
        syscall(__NR_gettid) != w->pid) return 8;
    printf("memoria: threads tid distinto, wake 1, clear_child_tid zero\n");
    return munmap(stack, 65536) || munmap(w, 16384);
}

static int memory_script(const char *path) {
    static char labels[MAX_STEPS][16];
    static uint64_t values[MAX_STEPS];
    static char lines[MAX_STEPS][LINE];
    char text[256];
    int count = 0;
    long last = 0;
    FILE *script = fopen(path, "r");
    if (!script) {
        printf("erro: roteiro: %s\n", strerror(errno));
        return HOST;
    }
    while (fgets(text, sizeof(text), script)) {
        char *comment = strchr(text, '#');
        if (comment) *comment = '\0';
        char *tokens[9];
        int n = 0;
        for (char *t = strtok(text, " \t\n"); t && n < 9; t = strtok(NULL, " \t\n")) tokens[n++] = t;
        if (n == 0) continue;
        if (n < 2 || count == MAX_STEPS || strlen(tokens[0]) >= sizeof(labels[0])) {
            printf("erro: passo inválido\n");
            return HOST;
        }
        uint64_t a[6] = {0};
        for (int i = 2; i < n; i++) {
            if (i - 2 >= 6 || memory_value(tokens[i], labels, values, count, &a[i - 2]) != 0) {
                printf("erro: valor inválido: %s\n", tokens[i]);
                return HOST;
            }
        }
        const char *op = tokens[1];
        int args = n - 2;
        char *out = lines[count];
        long r;
        snprintf(labels[count], sizeof(labels[0]), "%s", tokens[0]);
        values[count] = 0;
        if (strcmp(op, "sinal") == 0 && args == 0) {
            int status = signal_probe();
            if (status != 0) {
                printf("erro: sinais: %d\n", status);
                return 4;
            }
            snprintf(out, LINE, "sinal SIGSEGV pilha=alt mascara=ok contexto=ok retorno=42 sem_handler=SIGSEGV");
        } else if (strcmp(op, "runtime") == 0 && args == 1) {
            struct utsname *uts = (struct utsname *)(uintptr_t)a[0];
            if (syscall(__NR_uname, uts) != 0 || strcmp(uts->sysname, "Linux") != 0 ||
                strcmp(uts->machine, "aarch64") != 0) return HOST;
            struct timespec now;
            if (syscall(__NR_clock_gettime, CLOCK_REALTIME, &now) != 0 ||
                now.tv_sec < 1700000000 || now.tv_nsec < 0 || now.tv_nsec >= 1000000000)
                return HOST;
            char name[16] = {0};
            if (syscall(__NR_prctl, PR_SET_NAME, "m03-probe", 0, 0, 0) != 0 ||
                syscall(__NR_prctl, PR_GET_NAME, name, 0, 0, 0) != 0 ||
                strcmp(name, "m03-probe") != 0) return HOST;
            snprintf(out, LINE, "runtime Linux aarch64 realtime nome=ok");
        } else if ((strcmp(op, "madvise") == 0 || strcmp(op, "msync") == 0 ||
                    strcmp(op, "seek") == 0) && args == 3) {
            long nr = strcmp(op, "madvise") == 0 ? __NR_madvise :
                      strcmp(op, "msync") == 0 ? __NR_msync : __NR_lseek;
            r = syscall(nr, a[0], a[1], a[2]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if (strcmp(op, "chamada") == 0 && args >= 1) {
            for (int i = args; i < (int)(sizeof a / sizeof *a); i++) a[i] = 0;
            r = syscall((long)a[0], a[1], a[2], a[3], a[4], a[5]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "chamada erro %d", errno);
            else snprintf(out, LINE, "chamada %ld", r);
        } else if ((strcmp(op, "grava32") == 0 || strcmp(op, "grava64") == 0) && args == 2) {
            if (op[5] == '3') *(volatile uint32_t *)(uintptr_t)a[0] = (uint32_t)a[1];
            else *(volatile uint64_t *)(uintptr_t)a[0] = (uint64_t)a[1];
            snprintf(out, LINE, "%s ok", op);
        } else if (strcmp(op, "tempo") == 0 && args == 1) {
            struct timespec *after = (struct timespec *)(uintptr_t)a[0];
            struct timespec before;
            if (syscall(__NR_clock_gettime, CLOCK_MONOTONIC_COARSE, &before) != 0) return HOST;
            const struct timespec delay = {.tv_nsec = 30000000};
            if (nanosleep(&delay, NULL) != 0 ||
                syscall(__NR_clock_gettime, CLOCK_MONOTONIC_COARSE, after) != 0) return HOST;
            int64_t elapsed = (after->tv_sec - before.tv_sec) * INT64_C(1000000000) +
                              (after->tv_nsec - before.tv_nsec);
            if (elapsed < 10000000 || after->tv_nsec < 0 || after->tv_nsec >= 1000000000)
                return HOST;
            snprintf(out, LINE, "tempo intervalo monotônico");
        } else if (strcmp(op, "concorrencia") == 0 && args == 3) {
            if (file_concurrent((int)a[0], (int)a[1], (char *)(uintptr_t)a[2]) != 0)
                return HOST;
            snprintf(out, LINE, "concorrencia cursores independentes");
        } else if (strcmp(op, "threads") == 0 && args == 0) {
            int status = threads_probe();
            if (status) {
                printf("erro: threads: %d\n",status);
                return HOST;
            }
            snprintf(out, LINE, "threads ok");
        } else if (strcmp(op, "pagina") == 0 && args == 0) {
            snprintf(out, LINE, "pagina %ld", sysconf(_SC_PAGESIZE));
        } else if (strcmp(op, "mmap") == 0 && args == 6) {
            r = syscall(__NR_mmap, a[0], a[1], a[2], a[3], a[4], a[5]);
            last = r == -1 ? -errno : 0;
            if (r == -1) {
                snprintf(out, LINE, "mmap erro %d", errno);
            } else {
                values[count] = (uint64_t)r;
                int fixed = (a[3] & MAP_FIXED) != 0;
                if ((uint64_t)r % (uint64_t)sysconf(_SC_PAGESIZE) != 0 || (fixed && (uint64_t)r != a[0]))
                    snprintf(out, LINE, "mmap endereco inesperado %#lx", r);
                else
                    snprintf(out, LINE, fixed ? "mmap endereco fixo" : "mmap endereco");
            }
        } else if ((strcmp(op, "mprotect") == 0 && args == 3) || (strcmp(op, "munmap") == 0 && args == 2)) {
            r = op[1] == 'u' ? syscall(__NR_munmap, a[0], a[1]) : syscall(__NR_mprotect, a[0], a[1], a[2]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if ((strcmp(op, "abre") == 0 || strcmp(op, "abre_path") == 0 || strcmp(op, "abre_rx") == 0 || strcmp(op, "fora") == 0 || strcmp(op, "abre_urandom") == 0 || strcmp(op, "abre_null") == 0) && args == 1) {
            const char *name = path;
            if (strcmp(op, "fora") == 0) name = "/data/local/tmp/aether-diff/m02-nao-publicado";
            if (strcmp(op, "abre_rx") == 0) name = "/data/local/tmp/aether-diff/m02-native-probe.so";
            if (strcmp(op, "abre_urandom") == 0) name = "/dev/urandom";
            if (strcmp(op, "abre_null") == 0) name = "/dev/null";
            int flags = O_CLOEXEC | (strcmp(op, "abre_path") == 0 ? O_PATH : O_RDONLY);
            r = syscall(__NR_openat, AT_FDCWD, name, flags, 0);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "abre erro %d", errno);
            else {
                values[count] = (uint64_t)r;
                snprintf(out, LINE, "abre descritor");
            }
        } else if ((strcmp(op, "acessa") == 0 || strcmp(op, "acessa_fora") == 0) && args == 2) {
            const char *name = strcmp(op, "acessa") == 0 ? "/dev/urandom" : "/data/local/tmp/aether-diff/m02-nao-publicado";
            r = syscall(__NR_faccessat, AT_FDCWD, name, a[1]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "acesso erro %d", errno);
            else snprintf(out, LINE, "acesso %ld", r);
        } else if ((strcmp(op, "rng") == 0 && args == 3) || (strcmp(op, "scheduler") == 0 && args == 1)) {
            r = syscall(strcmp(op, "rng") == 0 ? __NR_getrandom : __NR_sched_getscheduler, a[0], a[1], a[2]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if (strcmp(op, "entropia") == 0 && args == 2) {
            int distinct = memcmp((const void *)(uintptr_t)a[0], (const void *)(uintptr_t)a[1], 40) != 0;
            snprintf(out, LINE, "amostras distintas %s", distinct ? "true" : "false");
        } else if (strcmp(op, "flags") == 0 && args == 2) {
            r = syscall(__NR_fcntl, a[0], a[1], 0);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "flags erro %d", errno);
            else snprintf(out, LINE, "flags %ld", r);
        } else if (strcmp(op, "link") == 0 && args == 4) {
            char source[48];
            snprintf(source, sizeof(source), "/proc/self/fd/%llu", (unsigned long long)a[0]);
            r = syscall(__NR_readlinkat, AT_FDCWD, source, a[2], a[3]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "link erro %d", errno);
            else {
                size_t expected = strlen(path);
                if (a[3] < expected) expected = a[3];
                if ((size_t)r != expected || memcmp((void *)(uintptr_t)a[2], path, expected)) return HOST;
                snprintf(out, LINE, "link alvo da fixture");
            }
        } else if ((strcmp(op, "readlink_urandom") == 0 || strcmp(op, "readlink_null") == 0) && args == 3) {
            const char *name = strcmp(op, "readlink_urandom") == 0 ? "/dev/urandom" : "/dev/null";
            r = syscall(__NR_readlinkat, AT_FDCWD, name, a[1], a[2]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if ((strcmp(op, "stat_path") == 0 || strcmp(op, "stat_urandom") == 0 || strcmp(op, "stat_null") == 0) && args == 2) {
            const char *name = path;
            if (strcmp(op, "stat_urandom") == 0) name = "/dev/urandom";
            if (strcmp(op, "stat_null") == 0) name = "/dev/null";
            r = syscall(__NR_newfstatat, AT_FDCWD, name, a[0], 0);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if (strcmp(op, "stat") == 0 && args == 2) {
            r = syscall(__NR_fstat, a[0], a[1]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "stat erro %d", errno);
            else {
                const struct stat *st = (const struct stat *)(uintptr_t)a[1];
                snprintf(out, LINE, "stat tipo %o tamanho %lld", st->st_mode & S_IFMT, (long long)st->st_size);
            }
        } else if ((strcmp(op, "fecha") == 0 && args == 1) ||
                   (strcmp(op, "read") == 0 && args == 3) ||
                   (strcmp(op, "pread") == 0 && args == 4)) {
            long number = strcmp(op, "fecha") == 0 ? __NR_close :
                          strcmp(op, "read") == 0 ? __NR_read : __NR_pread64;
            r = syscall(number, a[0], a[1], a[2], a[3]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "%s erro %d", op, errno);
            else snprintf(out, LINE, "%s %ld", op, r);
        } else if (strcmp(op, "chama") == 0 && args == 1) {
            uint32_t (*entry)(void) = (uint32_t (*)(void))(uintptr_t)a[0];
            snprintf(out, LINE, "chama %u",entry());
        } else if (strcmp(op, "set_tid_address") == 0 && args == 1) {
            r = syscall(__NR_set_tid_address, a[0]);
            if (r <= 0 || r != syscall(__NR_gettid) || r != getpid()) {
                printf("erro: set_tid_address não devolveu o tid inicial\n");
                return HOST;
            }
            last = 0;
            snprintf(out, LINE, "set_tid_address tid inicial");
        } else if (strcmp(op, "mremap") == 0 && args == 5) {
            r = syscall(__NR_mremap, a[0], a[1], a[2], a[3], a[4]);
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "mremap erro %d", errno);
            else {
                values[count] = (uint64_t)r;
                snprintf(out, LINE, (a[3] & MREMAP_FIXED) && (uint64_t)r == a[4] ? "mremap endereco fixo"
                                                                                : "mremap endereco");
            }
        } else if (strcmp(op, "nomeia") == 0 && args == 2) {
            r = syscall(__NR_prctl, PR_SET_VMA, PR_SET_VMA_ANON_NAME, a[0], a[1], "aether");
            last = r == -1 ? -errno : 0;
            if (r == -1) snprintf(out, LINE, "nomeia erro %d", errno);
            else snprintf(out, LINE, "nomeia %ld", r);
        } else if (strcmp(op, "protecao") == 0 && args == 1) {
            memory_protection(a[0], out, LINE);
        } else if (strcmp(op, "escreve") == 0 && args == 1) {
            *(volatile uint8_t *)(uintptr_t)a[0] = 0x5a;
            snprintf(out, LINE, "escreve ok");
        } else if (strcmp(op, "le") == 0 && args == 1) {
            snprintf(out, LINE, "le %u", *(volatile uint8_t *)(uintptr_t)a[0]);
        } else {
            printf("erro: passo inválido: %s\n", op);
            return HOST;
        }
        count++;
    }
    fclose(script);
    for (int i = 0; i < count; i++) printf("memoria: %s %s\n", labels[i], lines[i]);
    printf("retorno: %ld\n", last);
    return OK;
}

static int child(enum call_mode mode, const char *path, const char *symbol, int argc, char **args) {
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!handle) {
        printf("erro: dlopen: %s\n", dlerror());
        return REJECTED;
    }
    struct lookup lookup = {path, 0, 0};
    if (!dl_iterate_phdr(find_image, &lookup)) {
        printf("erro: host: imagem carregada não encontrada em dl_iterate_phdr\n");
        return HOST;
    }
    image_base = lookup.base;
    image_size = lookup.size;

    void *function = dlsym(handle, symbol);
    if (!function) {
        printf("erro: símbolo: %s\n", dlerror());
        return REJECTED;
    }
    printf("mapeamento: %zu bytes em 0x%" PRIxPTR "\n", image_size, image_base);
    int wx = 0;
    if (print_regions(image_base, image_size, "", &wx) < 0) {
        printf("erro: host: /proc/self/maps: %s\n", strerror(errno));
        return HOST;
    }
    printf(wx ? "W^X: região gravável e executável\n" : "W^X: nenhuma região gravável e executável\n");
    struct lookup provider = {0};
    /* Símbolo do provedor irmão, quando o caso declara um. */
    const char *provided = strcmp(symbol, "aether_import") == 0 ? "aether_scale"
                         : mode == LIFECYCLE ? "aether_lifecycle_record" : NULL;
    if (provided) {
        Dl_info info;
        void *scale = dlsym(handle, provided);
        if (!scale || !dladdr(scale, &info)) return HOST;
        provider.path = info.dli_fname;
        const char *basename = strrchr(provider.path, '/');
        const char *consumer = strrchr(path, '/');
        if (!basename || !consumer || strcmp(basename, "/libaether_provider.so") != 0 ||
            basename - provider.path != consumer - path ||
            strncmp(path, provider.path, consumer - path) != 0 ||
            !dl_iterate_phdr(find_image, &provider)) return HOST;
        printf("provedor | mapeamento: %zu bytes\n", provider.size);
        if (print_regions(provider.base, provider.size, "provedor | ", &wx) <= 0 || wx) return HOST;
    }
    print_stack();

    int64_t values[9] = {0};
    for (int i = 0; i < argc; i++) {
        char *end = NULL;
        errno = 0;
        values[i] = strtoll(args[i], &end, 10);
        if (errno || end == args[i] || *end) return USAGE;
    }
    printf("chamada: %s(", symbol);
    for (int i = 0; i < argc; i++) {
        if (mode == ABI_PROBE && i == 7) printf(", callback");
        printf(i ? ", %" PRId64 : "%" PRId64, values[i]);
    }
    printf(")\n");
    fflush(stdout);

    struct sigaction action;
    memset(&action, 0, sizeof(action));
    action.sa_sigaction = on_fault;
    action.sa_flags = SA_SIGINFO | SA_RESETHAND;
    sigemptyset(&action.sa_mask);
    int faults[] = {SIGSEGV, SIGBUS, SIGTRAP, SIGILL, SIGFPE};
    for (size_t i = 0; i < sizeof(faults) / sizeof(faults[0]); i++) sigaction(faults[i], &action, NULL);

    int64_t result;
    if (mode == ABI_PROBE) {
        if (values[0] < INT8_MIN || values[0] > INT8_MAX ||
            values[7] < INT8_MIN || values[7] > INT8_MAX ||
            values[1] < 0 || values[1] > UINT16_MAX ||
            values[8] < 0 || values[8] > UINT16_MAX) return USAGE;
        result = ((mixed_function)function)(values[0], values[1], values[2], values[3],
                values[4], values[5], values[6], measured_callback, values[7], values[8]);
    } else if (mode == LIFECYCLE) {
        result = ((int64_t(*)(abi_callback))function)(finalizer);
    } else if (mode == NATIVE_PROBE) {
        result = ((int32_t(*)(void))function)();
    } else if (argc == 0) {
        result = ((int64_t(*)(void))function)();
    } else if (argc == 1) {
        result = ((int64_t(*)(int64_t))function)(values[0]);
    } else {
        result = ((int64_t(*)(int64_t, int64_t))function)(values[0], values[1]);
    }
    printf("retorno: %" PRId64 "\n", result);

    if (dlclose(handle) != 0) {
        printf("erro: host: dlclose: %s\n", dlerror());
        return HOST;
    }
    if (provider.size) {
        if (print_regions(provider.base, provider.size, NULL, &wx) != 0) return HOST;
        printf("provedor | mapeamentos liberados: %zu bytes, nenhuma região restante no intervalo\n", provider.size);
    }
    int remaining = print_regions(image_base, image_size, NULL, &wx);
    if (remaining == 0)
        printf("mapeamentos liberados: %zu bytes, nenhuma região restante no intervalo\n", image_size);
    else
        printf("liberação: %d região(ões) continuam no intervalo após dlclose\n", remaining);
    return OK;
}

int main(int argc, char **argv) {
    if (argc == 3 && strcmp(argv[1], "fs-info") == 0) {
        struct statfs info = {0};
        _Static_assert(sizeof(info) == 120, "statfs ARM64");
        if (statfs(argv[2], &info) != 0) return 1;
        const unsigned char *bytes = (const unsigned char *)&info;
        for (size_t n = 0; n < sizeof(info); ++n) printf("%02x", bytes[n]);
        putchar('\n');
        return 0;
    }
    int process = argc == 5 && strcmp(argv[1], "process") == 0;
    int probe = argc == 3 && strcmp(argv[1], "probe") == 0;
    int call = argc >= 4 && argc <= 6 && strcmp(argv[1], "call") == 0;
    int abi = argc == 13 && strcmp(argv[1], "abi-probe") == 0;
    int lifecycle = argc == 4 && strcmp(argv[1], "lifecycle") == 0;
    int memory = argc == 3 && strcmp(argv[1], "linux-memory") == 0;
    if (!process && !probe && !call && !abi && !lifecycle && !memory) {
        fprintf(stderr, "uso: aether-ref call <biblioteca> <símbolo> [a [b]] | probe <biblioteca> | abi-probe <biblioteca> <símbolo> <nove inteiros> | lifecycle <biblioteca> <símbolo> | linux-memory <roteiro>\n");
        return USAGE;
    }
    printf("página: %ld\n", sysconf(_SC_PAGESIZE));
    fflush(stdout);

    pid_t pid = fork();
    if (pid < 0) {
        printf("erro: host: fork: %s\n", strerror(errno));
        return HOST;
    }
    if (pid == 0) {
        if (process) {
            char *const args[] = {"aether-entry", argv[3], NULL};
            char *const env[] = {argv[4], NULL};
            execve(argv[2], args, env);
            int error = errno;
            dprintf(STDERR_FILENO, "erro: execve errno=%d\n", error);
            // 253 é reservado ao execve; as fixtures retornam 0..208.
            _exit(error == ENOENT ? 253 : 254);
        }
        int code = memory ? memory_script(argv[2])
                 : probe ? child(NATIVE_PROBE, argv[2], "aether_probe", 0, NULL)
                         : lifecycle ? child(LIFECYCLE, argv[2], argv[3], 0, NULL)
                         : child(abi ? ABI_PROBE : CALL_INTEGERS, argv[2], argv[3], argc - 4, argv + 4);
        fflush(stdout);
        _exit(code);
    }
    int status;
    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) {
            printf("erro: host: waitpid: %s\n", strerror(errno));
            return HOST;
        }
    }
    if (WIFSIGNALED(status)) {
        int sig = WTERMSIG(status);
        printf("filho %d: encerrado por %s (%d)\n", pid, signal_name(sig), sig);
        return CHILD_SIGNALED;
    }
    if (process) {
        int value = WEXITSTATUS(status);
        puts("processo: término confirmado por waitpid");
        if (value == 253) return 3;
        if (value == 254) return HOST;
        printf("retorno: %d\n", value);
        return OK;
    }
    printf("filho %d: saída %d\n", pid, WEXITSTATUS(status));
    return WEXITSTATUS(status);
}
