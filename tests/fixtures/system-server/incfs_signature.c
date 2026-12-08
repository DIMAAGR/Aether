// Exercise the Android library on a readable regular archive outside IncFS.
#include <incfs_ndk.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    int fd = open(argv[1], O_RDONLY | O_CLOEXEC);
    if (fd < 0) { perror(argv[1]); return 3; }
    char signature[INCFS_MAX_SIGNATURE_SIZE];
    size_t size = sizeof(signature);
    int path_is_incremental = IncFs_IsIncFsPath(argv[1]);
    int fd_is_incremental = IncFs_IsIncFsFd(fd);
    int status = IncFs_UnsafeGetSignatureByPath(argv[1], signature, &size);
    close(fd);
    printf("path_incfs=%d fd_incfs=%d signature_status=%d\n",
           path_is_incremental, fd_is_incremental, status);
    return path_is_incremental || fd_is_incremental || status != -EINVAL;
}
