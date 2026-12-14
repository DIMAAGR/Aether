// Exercise the timestamp ABI on our own file, never the device maintenance record.
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(void) {
    const char *path = "record";
    struct timespec times[2] = {{1700000000, 123456000}, {1700000001, 789000000}};
    if (syscall(SYS_utimensat, AT_FDCWD, path, times, 0) != -1 || errno != ENOENT) return 1;
    int fd = open(path, O_CREAT | O_EXCL | O_RDWR, 0600);
    if (fd < 0) return 2;
    if (syscall(SYS_utimensat, AT_FDCWD, path, times, 0)) return 3;
    times[1].tv_nsec = 1000000000;
    if (syscall(SYS_utimensat, AT_FDCWD, path, times, 0) != -1 || errno != EINVAL) return 4;
    if (syscall(SYS_utimensat, AT_FDCWD, path, (void *)1, 0) != -1 || errno != EFAULT) return 5;
    struct stat st;
    if (fstat(fd, &st) || st.st_atim.tv_sec != 1700000000 || st.st_atim.tv_nsec != 123456000 ||
        st.st_mtim.tv_sec != 1700000001 || st.st_mtim.tv_nsec != 789000000) return 6;
    printf("atime=%ld.%09ld mtime=%ld.%09ld ENOENT EINVAL EFAULT\n",
           st.st_atim.tv_sec, st.st_atim.tv_nsec, st.st_mtim.tv_sec, st.st_mtim.tv_nsec);
    if (close(fd) || unlink(path)) return 7;
    // JobStore updates the containing directory after committing its files.
    times[1].tv_nsec = 789000000;
    if (syscall(SYS_utimensat, AT_FDCWD, ".", times, 0)) return 8;
    if (stat(".", &st) || !S_ISDIR(st.st_mode) ||
        st.st_atim.tv_sec != 1700000000 || st.st_atim.tv_nsec != 123456000 ||
        st.st_mtim.tv_sec != 1700000001 || st.st_mtim.tv_nsec != 789000000) return 9;
    printf("directory atime=%ld.%09ld mtime=%ld.%09ld\n",
           st.st_atim.tv_sec, st.st_atim.tv_nsec, st.st_mtim.tv_sec, st.st_mtim.tv_nsec);
    return 0;
}
