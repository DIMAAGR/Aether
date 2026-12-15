// Only temporary files, an explicitly transferred pipe and the parent loopback listener.
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <unistd.h>

static int fixture(const char *path) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return errno;
    char byte = 0;
    int ok = read(fd, &byte, 1) == 1 && byte == 'A';
    close(fd);
    return ok ? 0 : EIO;
}

int main(int argc, char **argv) {
    if (argc != 8) return 2;
    int inside = fixture(argv[1]), outside = fixture(argv[2]), indirect = fixture(argv[3]);
    int socket_fd = socket(AF_INET, SOCK_STREAM, 0);
    if (socket_fd < 0) return 3;
    struct sockaddr_in endpoint = {.sin_family = AF_INET, .sin_port = htons(atoi(argv[4])),
                                   .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    int network = connect(socket_fd, (struct sockaddr *)&endpoint, sizeof(endpoint)) ? errno : 0;
    close(socket_fd);
    int pipe_fd = atoi(argv[5]);
    char byte = 0;
    int admitted = read(pipe_fd, &byte, 1) == 1 && byte == 'P';
    close(pipe_fd);
    int absent = fcntl(atoi(argv[6]), F_GETFD) == -1 && errno == EBADF;
    printf("resource=%d external=%d indirect=%d loopback=%d pipe=%d absent=%d\n",
           inside, outside, indirect, network, admitted, absent);
    int expected = atoi(argv[7]) ? EPERM : 0;
    return inside || outside != expected || indirect != expected || network != expected || !admitted || !absent;
}
