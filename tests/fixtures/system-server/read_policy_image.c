// Read one policy artifact from a read-only, digest-pinned AET-004 partition.
#include <ext2fs/ext2fs.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc != 5) return 1;
    ext2_filsys fs;
    if (ext2fs_open2(argv[1], argv[2], 0, 0, 0, unix_io_manager, &fs)) return 2;
    ext2_ino_t inode;
    if (ext2fs_namei(fs, EXT2_ROOT_INO, EXT2_ROOT_INO, argv[3], &inode)) return 3;
    struct ext2_xattr_handle *attrs;
    void *label;
    size_t len;
    if (ext2fs_xattrs_open(fs, inode, &attrs) || ext2fs_xattrs_read(attrs) ||
        ext2fs_xattr_get(attrs, "security.selinux", &label, &len)) return 4;
    size_t expected = strlen(argv[4]);
    if (len != expected + 1 || memcmp(label, argv[4], len)) return 5;
    fprintf(stderr, "%s %s\n", argv[3], argv[4]);
    ext2fs_free_mem(&label);
    ext2fs_xattrs_close(&attrs);
    ext2_file_t file;
    if (ext2fs_file_open(fs, inode, 0, &file)) return 6;
    char buf[8192];
    unsigned int count;
    do {
        if (ext2fs_file_read(file, buf, sizeof(buf), &count) ||
            fwrite(buf, 1, count, stdout) != count) return 7;
    } while (count);
    return ext2fs_file_close(file) || ext2fs_close(fs);
}
