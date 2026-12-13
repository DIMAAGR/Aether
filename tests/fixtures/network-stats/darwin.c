// Loopback-only measurements of Darwin counters. No Android grants or host changes.
#include <arpa/inet.h>
#include <assert.h>
#include <errno.h>
#include <libproc.h>
#include <net/if.h>
#include <net/if_mib.h>
#include <netinet/tcp.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/sysctl.h>
#include <time.h>
#include <unistd.h>

static struct tcp_connection_info sample(int fd) {
    struct tcp_connection_info info = {};
    socklen_t len = sizeof(info);
    assert(getsockopt(fd, IPPROTO_TCP, TCP_CONNECTION_INFO, &info, &len) == 0);
    assert(len == sizeof(info));
    return info;
}

// Check the opaque handle only while a live descriptor pins the socket.
// Never export a Darwin kernel handle as an Android identifier.
static uint64_t identity(int fd) {
    struct socket_fdinfo info = {};
    assert(proc_pidfdinfo(getpid(), fd, PROC_PIDFDSOCKETINFO, &info, sizeof(info)) == sizeof(info));
    assert(info.psi.soi_family == AF_INET);
    return info.psi.soi_so;
}

static struct ifmibdata loopback(void) {
    int mib[] = {CTL_NET, PF_LINK, NETLINK_GENERIC, IFMIB_IFDATA, (int)if_nametoindex("lo0"), IFDATA_GENERAL};
    struct ifmibdata stats = {};
    size_t len = sizeof(stats);
    assert(sysctl(mib, 6, &stats, &len, NULL, 0) == 0 && len == sizeof(stats));
    return stats;
}

static void transfer(int from, int to, size_t len) {
    char sent[8192] = {}, received[8192];
    assert(send(from, sent, len, 0) == (ssize_t)len);
    assert(recv(to, received, len, MSG_WAITALL) == (ssize_t)len);
}

int main(void) {
    int server = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in addr = {.sin_len = sizeof(addr), .sin_family = AF_INET,
                               .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t size = sizeof(addr);
    assert(bind(server, (void*)&addr, size) == 0 && listen(server, 2) == 0);
    assert(getsockname(server, (void*)&addr, &size) == 0);
    int a[2], b[2];
    for (int i = 0; i < 2; ++i) {
        a[i] = socket(AF_INET, SOCK_STREAM, 0);
        assert(connect(a[i], (void*)&addr, size) == 0);
        b[i] = accept(server, NULL, NULL);
        assert(b[i] >= 0);
    }
    struct rusage start, end;
    struct tcp_connection_info idle = sample(a[0]), other = sample(a[1]);
    struct ifmibdata before = loopback();
    assert(getrusage(RUSAGE_SELF, &start) == 0);
    transfer(a[0], b[0], 4096);
    transfer(b[0], a[0], 1024);
    struct tcp_connection_info first = sample(a[0]), quiet = sample(a[1]);
    assert(quiet.tcpi_txbytes == other.tcpi_txbytes && quiet.tcpi_rxbytes == other.tcpi_rxbytes);
    transfer(a[1], b[1], 8192);
    struct tcp_connection_info second = sample(a[1]), again = sample(a[0]);
    assert(getrusage(RUSAGE_SELF, &end) == 0);
    struct ifmibdata after = loopback();
    printf("payload A=4096/1024 B=8192/0 tcp A=%llu/%llu B=%llu/%llu packets A=%llu/%llu\n",
           first.tcpi_txbytes-idle.tcpi_txbytes, first.tcpi_rxbytes-idle.tcpi_rxbytes,
           second.tcpi_txbytes-other.tcpi_txbytes, second.tcpi_rxbytes-other.tcpi_rxbytes,
           first.tcpi_txpackets-idle.tcpi_txpackets, first.tcpi_rxpackets-idle.tcpi_rxpackets);
    printf("lo0 bytes=%llu/%llu process messages=%ld/%ld\n",
           (unsigned long long)(after.ifmd_data.ifi_obytes-before.ifmd_data.ifi_obytes),
           (unsigned long long)(after.ifmd_data.ifi_ibytes-before.ifmd_data.ifi_ibytes),
           end.ru_msgsnd-start.ru_msgsnd, end.ru_msgrcv-start.ru_msgrcv);
    assert(first.tcpi_txbytes == again.tcpi_txbytes && first.tcpi_rxbytes == again.tcpi_rxbytes);
    assert(first.tcpi_txbytes-idle.tcpi_txbytes == 4096 && first.tcpi_rxbytes-idle.tcpi_rxbytes == 1024);
    assert(second.tcpi_txbytes-other.tcpi_txbytes == 8192 && second.tcpi_rxbytes == other.tcpi_rxbytes);
    for (int i = 0; i < 3; ++i) {
        uint64_t t = clock_gettime_nsec_np(CLOCK_MONOTONIC);
        for (int n = 0; n < 10000; ++n) (void)sample(a[0]);
        printf("TCP_CONNECTION_INFO ns/query=%llu\n", (clock_gettime_nsec_np(CLOCK_MONOTONIC)-t)/10000);
    }
    int alias = dup(a[0]);
    assert(alias >= 0);
    uint64_t original = identity(a[0]);
    assert(original && identity(alias) == original && identity(a[1]) != original);
    assert(dup2(a[1], a[0]) == a[0]);
    assert(identity(a[0]) == identity(a[1]) && identity(alias) == original);
    assert(sample(alias).tcpi_txbytes == first.tcpi_txbytes);
    assert(sample(a[0]).tcpi_txbytes == second.tcpi_txbytes);
    char byte;
    assert(recv(b[0], &byte, 1, MSG_DONTWAIT) == -1 && errno == EAGAIN);
    struct timeval limit = {.tv_sec = 2};
    assert(setsockopt(b[0], SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)) == 0);
    assert(close(alias) == 0);
    assert(recv(b[0], &byte, 1, 0) == 0);
    puts("socket identity: dup stable, dup2 reused FD, native counters preserved, last close EOF");
    int udp = socket(AF_INET, SOCK_DGRAM, 0);
    struct tcp_connection_info info;
    socklen_t len = sizeof(info);
    assert(udp >= 0 && getsockopt(udp, IPPROTO_TCP, TCP_CONNECTION_INFO, &info, &len) < 0);
    printf("UDP errno=%d\n", errno);
    close(udp);
    for (int i = 0; i < 2; ++i) { close(a[i]); close(b[i]); }
    assert(getsockopt(a[0], IPPROTO_TCP, TCP_CONNECTION_INFO, &info, &len) < 0 && errno == EBADF);
    close(server);
}
