// The guest side of the lmkd cases, driven line by line through stdin. It runs
// unchanged on Android and on Aether.
//   idle MIB      hold MIB megabytes of memory until stdin closes
//   client PATH   exchange packets with the lmkd socket at PATH
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

static int idle(size_t size) {
    char *memory = malloc(size + 1);
    if (memory == NULL) return 1;
    for (size_t i = 0; i < size; i += 4096) memory[i] = (char)(i >> 12);
    printf("ready %d\n", getpid());
    char byte;
    while (read(0, &byte, 1) > 0) {
    }
    return memory[0];
}

static int client(const char *path) {
    struct sockaddr_un address = {.sun_family = AF_UNIX};
    if (strlen(path) >= sizeof(address.sun_path)) return 1;
    strcpy(address.sun_path, path);
    int fd = socket(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&address, sizeof(address)) != 0) {
        printf("refused %d\n", errno);
        return 0;
    }
    printf("ready %d\n", getpid());
    char line[1024];
    while (fgets(line, sizeof(line), stdin) != NULL) {
        unsigned char packet[256];
        int wait;
        if (strncmp(line, "send ", 5) == 0) {
            size_t count = 0;
            unsigned byte;
            while (count < sizeof(packet) && sscanf(line + 5 + 2 * count, "%2x", &byte) == 1)
                packet[count++] = (unsigned char)byte;
            // As liblmkd_utils does.
            ssize_t sent = write(fd, packet, count);
            if (sent < 0) printf("error %d\n", errno);
            else printf("sent %zd\n", sent);
        } else if (sscanf(line, "recv %d", &wait) == 1) {
            struct pollfd ready = {.fd = fd, .events = POLLIN};
            int status = poll(&ready, 1, wait);
            if (status <= 0) {
                puts(status == 0 ? "none" : "error");
                continue;
            }
            ssize_t count = read(fd, packet, sizeof(packet));
            if (count <= 0) {
                puts("closed");
                continue;
            }
            fputs("recv ", stdout);
            for (ssize_t i = 0; i < count; i++) printf("%02x", packet[i]);
            putchar('\n');
        } else {
            return 2;
        }
    }
    return 0;
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IOLBF, 0);
    signal(SIGPIPE, SIG_IGN);
    if (argc == 3 && strcmp(argv[1], "idle") == 0) return idle(strtoul(argv[2], NULL, 10) << 20);
    if (argc == 3 && strcmp(argv[1], "client") == 0) return client(argv[2]);
    return 2;
}
