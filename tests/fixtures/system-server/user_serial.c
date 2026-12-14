// Android reference only. Work on a fresh shell-owned directory, never /data/user.
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/xattr.h>
#include <unistd.h>

static int exercise(const char *dir) {
    char bytes[2];
    const char *key = "user.serial";
    if (getxattr(dir, key, NULL, 0) != -1 || errno != ENODATA) return 2;
    int absent = -errno;
    if (setxattr(dir, key, "42", 2, XATTR_CREATE)) return 3;
    if (setxattr(dir, key, "43", 2, XATTR_CREATE) != -1 || errno != EEXIST) return 4;
    int duplicate = -errno;
    if (getxattr(dir, key, NULL, 0) != 2) return 5;
    if (getxattr(dir, key, bytes, 1) != -1 || errno != ERANGE) return 6;
    printf("short=%d\n", -errno);
    if (getxattr(dir, key, bytes, sizeof(bytes)) != 2 || memcmp(bytes, "42", 2)) return 7;
    printf("user.serial absent=%d duplicate=%d serial=%.2s\n", absent, duplicate, bytes);
    return 0;
}

int main(void) {
    char dir[] = "/data/local/tmp/aether-user-XXXXXX";
    if (!mkdtemp(dir)) return 1;
    int result = exercise(dir);
    if (result) fprintf(stderr, "stage %d errno %d\n", result, errno);
    return rmdir(dir) ? 8 : result;
}
