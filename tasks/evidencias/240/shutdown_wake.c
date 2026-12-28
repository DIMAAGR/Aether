// Does a thread asleep in recv() wake when its AF_UNIX stream is shut down?
// usage: shutdown_wake ROUNDS MODE   (cc -O2 shutdown_wake.c)
//   1 shutdown(own copy, RDWR)   2 the same, with poll() before recv()
//   3 shutdown(peer, WR)         4 close(peer)         5 one more byte
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static int mode;

static void *reader(void *at) {
    int fd = *(int *)at;
    char b[64];
    for (;;) {
        if (mode == 2) {
            struct pollfd p = {fd, POLLIN, 0};
            poll(&p, 1, -1);
        }
        ssize_t n = recv(fd, b, sizeof b, mode == 2 ? MSG_DONTWAIT : 0);
        if (n <= 0 || b[0] == 'x') return 0;
        if (memchr(b, 'q', (size_t)n)) send(fd, "answer", 6, 0);
    }
}

int main(int count, char **words) {
    int rounds = count > 1 ? atoi(words[1]) : 20000;
    mode = count > 2 ? atoi(words[2]) : 1;
    for (int i = 0; i < rounds; i++) {
        int s[2];
        if (socketpair(AF_UNIX, SOCK_STREAM, 0, s)) return 2;
        int own = dup(s[0]);
        pthread_t t;
        pthread_create(&t, 0, reader, &s[0]);
        send(s[1], "q partial", 9, 0);
        char b[6];
        recv(s[1], b, 6, MSG_WAITALL);
        if (mode <= 2) shutdown(own, SHUT_RDWR);
        if (mode == 3) shutdown(s[1], SHUT_WR);
        if (mode == 4) { close(s[1]); s[1] = -1; }
        if (mode == 5) send(s[1], "x", 1, 0);
        int gone = 0;
        for (int k = 0; k < 2000 && !gone; k++) {
            nanosleep(&(struct timespec){0, 1000000}, 0);
            gone = pthread_kill(t, 0) != 0;
        }
        if (!gone) {
            struct pollfd p = {s[0], POLLIN, 0};
            int ready = poll(&p, 1, 0);
            printf("asleep for 2 s in round %d, while poll says %d\n", i, ready);
            return 1;
        }
        pthread_join(t, 0);
        close(s[0]);
        if (s[1] >= 0) close(s[1]);
        close(own);
    }
    printf("none in %d\n", rounds);
}
