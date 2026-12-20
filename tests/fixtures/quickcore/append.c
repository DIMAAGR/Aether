// G11.13e. Run only in the collector's empty private working directory.
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define CHECK(condition) do { if (!(condition)) { \
    fprintf(stderr, "append: failed at line %d\n", __LINE__); return 1; \
} } while (0)

int main(void) {
    int fd = open("sample", O_RDWR | O_APPEND | O_CREAT | O_EXCL, 0600);
    CHECK(fd >= 0);
    int other = open("sample", O_RDWR);
    CHECK(other >= 0 && unlink("sample") == 0);
    CHECK(write(other, "ab", 2) == 2);
    CHECK(lseek(fd, 0, SEEK_CUR) == 0);
    CHECK(pwrite(fd, "c", 1, 0) == 1);
    CHECK(lseek(fd, 0, SEEK_CUR) == 0);
    char data[5];
    CHECK(pread(other, data, sizeof(data), 0) == 3 && !memcmp(data, "abc", 3));
    // The seek changes only the cursor. The Aether file limit is host policy.
    const off_t beyond = (1LL << 30) + 1;
    CHECK(lseek(fd, beyond, SEEK_SET) == beyond);
    CHECK(lseek(other, beyond, SEEK_SET) == beyond);
    CHECK(write(fd, "d", 1) == 1);
    CHECK(lseek(fd, 0, SEEK_CUR) == 4);
    CHECK(pwrite(other, "z", 1, 0) == 1);
    CHECK(lseek(other, 0, SEEK_CUR) == beyond);
    CHECK(pread(other, data, sizeof(data), 0) == 4 && !memcmp(data, "zbcd", 4));
    CHECK(close(fd) == 0 && close(other) == 0);
    puts("append pwrite=abc cursor=0 write=abcd cursor=4 regular=zbcd");
    return 0;
}
