// Cada processo usa a libc do seu SO. Somente a janela ARM64 é idêntica.
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#include <time.h>

struct worker {
    uintptr_t value;
    _Atomic unsigned ready;
    uintptr_t readings[2];
    unsigned result;
    unsigned destructor;
};

static struct {
    struct worker threads[2];
    _Atomic unsigned resume;
} *shared;
static pthread_key_t key;
static _Thread_local uintptr_t host_value;
extern unsigned tls_window(uintptr_t *, _Atomic unsigned *, _Atomic unsigned *,
                           unsigned (*)(uintptr_t *), uintptr_t *);
extern const unsigned char tls_window_end[];
typedef __typeof__(&tls_window) window_fn;
static window_fn selected;

static unsigned callback(uintptr_t *cell) {
    return pthread_getspecific(key) == cell && host_value == *cell;
}

static void destroy(void *cell) {
    for (int i = 0; i < 2; ++i)
        if (cell == &shared->threads[i].value) shared->threads[i].destructor++;
}

static void *worker_main(void *arg) {
    struct worker *w = arg;
    host_value = w->value;
    if (pthread_setspecific(key, &w->value)) _exit(21);
    w->result = selected(&w->value, &w->ready, &shared->resume, callback, w->readings);
    if (!callback(&w->value)) _exit(22);
    return NULL;
}

static int run_threads(void) {
    pthread_t threads[2];
    if (pthread_key_create(&key, destroy)) return 20;
    for (int i = 0; i < 2; ++i)
        if (pthread_create(&threads[i], NULL, worker_main, &shared->threads[i])) return 23;
    for (int i = 0; i < 2; ++i)
        if (pthread_join(threads[i], NULL)) return 24;
    return pthread_key_delete(key) ? 25 : 0;
}

static int wait_child(pid_t pid, int flags, int *status) {
    for (int i = 0; i < 5000; ++i) {
        pid_t result = waitpid(pid, status, flags | WNOHANG);
        if (result == pid) return 0;
        if (result < 0 && errno != EINTR) return -1;
        usleep(1000);
    }
    return -1;
}

int run_window(window_fn fn) {
    selected = fn;
    shared = mmap(NULL, sizeof(*shared), PROT_READ | PROT_WRITE,
                  MAP_SHARED | MAP_ANON, -1, 0);
    if (shared == MAP_FAILED || !atomic_is_lock_free(&shared->resume)) return 1;
    shared->threads[0].value = 41;
    shared->threads[1].value = 73;
    pid_t pid = fork();
    if (pid < 0) return 2;
    if (pid == 0) _exit(run_threads());
    int status = 0;
    for (int i = 0; i < 5000; ++i) {
        if (atomic_load(&shared->threads[0].ready) && atomic_load(&shared->threads[1].ready)) break;
        usleep(1000);
    }
    if (!atomic_load(&shared->threads[0].ready) || !atomic_load(&shared->threads[1].ready))
        goto failed;
    if (kill(pid, SIGSTOP) || wait_child(pid, WUNTRACED, &status)) goto failed;
    if (!WIFSTOPPED(status) || WSTOPSIG(status) != SIGSTOP) return 3;
    atomic_store(&shared->resume, 1);
    if (kill(pid, SIGCONT) || wait_child(pid, 0, &status)) goto failed;
    if (!WIFEXITED(status) || WEXITSTATUS(status)) return 4;
    // Confere os bytes vinculados da função realmente chamada em cada ABI.
    uintptr_t begin = (uintptr_t)tls_window, end = (uintptr_t)tls_window_end;
    if (end <= begin || end - begin > 1024) return 6;
    printf("window=");
    for (uintptr_t pc = begin; pc < end; ++pc) printf("%02x", *(const unsigned char *)pc);
    puts("");
    for (int i = 0; i < 2; ++i) {
        const struct worker *w = &shared->threads[i];
        printf("thread=%d value=%lu immediate=%u callback=%u resumed=%u initial_value=%lu resumed_value=%lu destructor=%u\n",
               i, (unsigned long)w->value, w->result & 1, (w->result >> 1) & 1,
               (w->result >> 2) & 1, (unsigned long)w->readings[0],
               (unsigned long)w->readings[1], w->destructor);
    }
    return munmap(shared, sizeof(*shared)) != 0;
failed:
    kill(pid, SIGKILL);
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR) {}
    return 5;
}

static unsigned no_op(uintptr_t *cell) {
    return *cell == 41;
}

// Mede a janela completa, incluindo as transições e um callback síncrono.
// `divergences` conta as iterações em que a escrita imediata ou o callback
// falharam. No macOS, a janela original escreve no TPIDR_EL0 do próprio host,
// e o XNU pode substituí-lo entre o msr e o mrs seguinte (R01): o controle
// nativo registra essas divergências, enquanto a janela adaptada exige zero.
uint64_t bench_window(window_fn fn, unsigned iterations, unsigned *divergences) {
    _Atomic unsigned ready = 0, resume = 1;
    uintptr_t value = 41, readings[2] = {0};
    struct timespec a, b;
    *divergences = 0;
    if (clock_gettime(CLOCK_MONOTONIC, &a)) return 0;
    for (unsigned i = 0; i < iterations; ++i)
        *divergences += (fn(&value, &ready, &resume, no_op, readings) & 3) != 3;
    if (clock_gettime(CLOCK_MONOTONIC, &b)) return 0;
    return (uint64_t)(b.tv_sec - a.tv_sec) * 1000000000 + b.tv_nsec - a.tv_nsec;
}

#ifndef AETHER_LIBRARY
int main(void) {
    return run_window(tls_window);
}
#endif
