/* Own, synchronized child: compare open FD slots to allocated capacity. */
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <stdio.h>
#include <sys/wait.h>
#include <unistd.h>

struct observation {
    unsigned capacity;
    int open;
};

static struct observation observe(pid_t pid, const char *label) {
    struct proc_bsdinfo bsd;
    assert(proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &bsd, sizeof(bsd)) == (int)sizeof(bsd));
    assert(bsd.pbi_pid == (unsigned)pid && bsd.pbi_ppid == (unsigned)getpid());
    struct proc_fdinfo list[256];
    int bytes = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, list, sizeof(list));
    assert(bytes > 0 && bytes < (int)sizeof(list) && bytes % (int)sizeof(list[0]) == 0);
    int count = bytes / sizeof(list[0]);
    for (int i = 0; i < count; i++) {
        assert(list[i].proc_fd >= 0);
        for (int j = 0; j < i; j++) {
            assert(list[i].proc_fd != list[j].proc_fd);
        }
    }
    /* A full one-record buffer cannot distinguish a complete list from a prefix. */
    assert(proc_pidinfo(pid, PROC_PIDLISTFDS, 0, list, sizeof(list[0])) == (int)sizeof(list[0]));
    printf("%s open=%d capacity=%u\n", label, count, bsd.pbi_nfiles);
    return (struct observation){bsd.pbi_nfiles, count};
}

static void send_byte(int fd, char byte) {
    assert(write(fd, &byte, 1) == 1);
}

static char receive_byte(int fd) {
    char byte;
    assert(read(fd, &byte, 1) == 1);
    return byte;
}

static void child(int commands, int ready) {
    int file = -1, alias = -1, distant = -1;
    send_byte(ready, 'r');
    for (;;) {
        char command;
        ssize_t n = read(commands, &command, 1);
        if (n == 0) _exit(0);
        assert(n == 1);
        switch (command) {
            case 'o':
                file = open("/dev/null", O_RDONLY);
                assert(file >= 0);
                alias = dup(file);
                distant = fcntl(file, F_DUPFD, 64);
                assert(alias >= 0 && alias != file && distant >= 64);
                break;
            case 'c':
                assert(close(alias) == 0);
                break;
            case 'r': {
                int reopened = dup(file);
                assert(reopened == alias);
                alias = reopened;
                break;
            }
            case 'x':
                assert(close(file) == 0 && close(alias) == 0 && close(distant) == 0);
                break;
            default:
                assert(0);
        }
        send_byte(ready, command);
    }
}

static struct observation step(pid_t pid, int commands, int ready, char command, const char *label) {
    send_byte(commands, command);
    assert(receive_byte(ready) == command);
    return observe(pid, label);
}

int main(void) {
    int commands[2], ready[2];
    assert(pipe(commands) == 0 && pipe(ready) == 0);
    pid_t pid = fork();
    assert(pid >= 0);
    if (pid == 0) {
        close(commands[1]);
        close(ready[0]);
        child(commands[0], ready[1]);
    }
    close(commands[0]);
    close(ready[1]);
    assert(receive_byte(ready[0]) == 'r');
    struct observation baseline = observe(pid, "baseline");
    struct observation added = step(pid, commands[1], ready[0], 'o', "open+dup+high");
    struct observation removed = step(pid, commands[1], ready[0], 'c', "close-middle");
    struct observation reopened = step(pid, commands[1], ready[0], 'r', "reopen");
    struct observation retired = step(pid, commands[1], ready[0], 'x', "close-all");
    close(commands[1]);
    close(ready[0]);
    int status;
    assert(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 0);
    assert(added.open == baseline.open + 3 && added.capacity >= 65);
    assert(removed.open == added.open - 1 && removed.capacity == added.capacity);
    assert(reopened.open == added.open && reopened.capacity == added.capacity);
    assert(retired.open == baseline.open && retired.capacity == added.capacity);
    assert(retired.capacity > (unsigned)retired.open);
    return 0;
}
