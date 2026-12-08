// Metadata query only. The authorized reference shell does not read user records.
#include <fcntl.h>
#include <linux/stat.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(void) {
    const char *paths[] = {
        "/data/system/users/0.xml", "/data/system/users/0.xml.reservecopy",
        "/data/system/users/userlist.xml", "/data/system/users/userlist.xml.reservecopy",
        "/data/system/display-manager-state.xml",
    };
    for (size_t i = 0; i < sizeof(paths) / sizeof(paths[0]); i++) {
        struct statx info = {0};
        if (syscall(__NR_statx, AT_FDCWD, paths[i], AT_SYMLINK_NOFOLLOW,
                    STATX_BASIC_STATS, &info) < 0) {
            perror(paths[i]);
            return 1;
        }
        printf("%s uid=%u gid=%u mode=%o verity_support=%d verity_set=%d\n",
               paths[i], info.stx_uid, info.stx_gid, info.stx_mode,
               !!(info.stx_attributes_mask & STATX_ATTR_VERITY),
               !!(info.stx_attributes & STATX_ATTR_VERITY));
        const int user_record = i < 4;
        if (info.stx_uid != 1000 || info.stx_gid != 1000 ||
            info.stx_mode != (user_record ? 0100771 : 0100600) ||
            !(info.stx_attributes_mask & STATX_ATTR_VERITY) ||
            !!(info.stx_attributes & STATX_ATTR_VERITY) != user_record)
            return 2;
    }
    return 0;
}
