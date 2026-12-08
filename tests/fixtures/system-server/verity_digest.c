// Oracle for Android's unsalted fs-verity v1 measurement. No privileged ioctl.
#include <libfsverity.h>
#include <stdio.h>
#include <stdlib.h>

static int supply(void *context, void *buf, size_t count) {
    size_t *offset = context;
    unsigned char *bytes = buf;
    for (size_t i = 0; i < count; ++i)
        bytes[i] = (unsigned char)(((*offset)++ * 31u + 7u) % 251u);
    return 0;
}

int main(void) {
    const size_t sizes[] = {0, 1, 4095, 4096, 4097, 524288, 524289, 1048576};
    for (size_t i = 0; i < sizeof(sizes)/sizeof(sizes[0]); ++i) {
        struct libfsverity_merkle_tree_params params = {
            .version = 1, .hash_algorithm = FS_VERITY_HASH_ALG_SHA256,
            .file_size = sizes[i], .block_size = 4096,
        };
        struct libfsverity_digest *digest = NULL;
        size_t offset = 0;
        if (libfsverity_compute_digest(&offset, supply, &params, &digest)
                || digest->digest_size != 32 || digest->digest_algorithm != 1
                || offset != sizes[i]) return 1;
        printf("%zu ", sizes[i]);
        for (size_t j = 0; j < digest->digest_size; ++j) printf("%02x", digest->digest[j]);
        puts("");
        free(digest);
    }
    return 0;
}
