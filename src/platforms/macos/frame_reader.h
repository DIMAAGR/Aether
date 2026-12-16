// Darwin only. The supervisor passes a private socket, never a guest path.
// Consume exactly one read right and one little-endian producer/frame pair.
// The caller owns the returned descriptor and must close it after mapping.
#include <sys/socket.h>
#include <sys/stat.h>
#include <fcntl.h>
#include <stdint.h>
#include <unistd.h>
#include <string.h>

static inline int aether_frame(int channel, uint32_t producer, int64_t *number) {
    uint8_t marker = 0;
    struct iovec data = {&marker, sizeof(marker)};
    union { struct cmsghdr align; unsigned char bytes[CMSG_SPACE(sizeof(int))]; } control;
    struct msghdr msg = {0};
    msg.msg_iov = &data;
    msg.msg_iovlen = 1;
    msg.msg_control = control.bytes;
    msg.msg_controllen = sizeof(control.bytes);
    ssize_t received = recvmsg(channel, &msg, 0);
    if (!received) return -2; // compositor withdrew the stream
    if (received != 1) return -1;
    struct cmsghdr *c = CMSG_FIRSTHDR(&msg);
    if (!c || c->cmsg_level != SOL_SOCKET || c->cmsg_type != SCM_RIGHTS ||
        c->cmsg_len != CMSG_LEN(sizeof(int))) return -1;
    int fd;
    memcpy(&fd, CMSG_DATA(c), sizeof(fd));
    struct stat st;
    uint32_t pid;
    if (marker == 1 && !(msg.msg_flags & MSG_CTRUNC) && !CMSG_NXTHDR(&msg,c) &&
        fcntl(fd,F_SETFD,FD_CLOEXEC) == 0 && (fcntl(fd,F_GETFL) & O_ACCMODE) == O_RDONLY &&
        fstat(fd,&st) == 0 && !(st.st_mode & S_IFMT) && !st.st_nlink &&
        st.st_size == ((1200 * 2667 * 4 + 16383) & ~16383) &&
        recv(channel,&pid,sizeof(pid),MSG_WAITALL) == sizeof(pid) && pid == producer &&
        recv(channel,number,sizeof(*number),MSG_WAITALL) == sizeof(*number)) return fd;
    close(fd);
    return -1;
}
