#include <dlfcn.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

typedef int (*validate_fn)(void);
typedef unsigned char *(*sha256_fn)(const unsigned char *, size_t, unsigned char *);

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "usage: %s LIBCRYPTO\n", argv[0]);
        return 2;
    }
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (library == NULL) {
        fprintf(stderr, "%s\n", dlerror());
        return 3;
    }
    validate_fn integrity = (validate_fn)dlsym(library, "BORINGSSL_integrity_test");
    validate_fn mode = (validate_fn)dlsym(library, "FIPS_mode");
    sha256_fn digest = (sha256_fn)dlsym(library, "SHA256");
    static const unsigned char expected[] = {
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea,
        0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
        0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c,
        0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
    };
    unsigned char result[sizeof(expected)];
    if (integrity == NULL || mode == NULL || digest == NULL || mode() != 1
            || integrity() != 1 || digest((const unsigned char *)"abc", 3, result) != result
            || memcmp(result, expected, sizeof(expected)) != 0) {
        fprintf(stderr, "BoringSSL mode, integrity check, or SHA-256 vector failed\n");
        dlclose(library);
        return 4;
    }
    if (dlclose(library) != 0) {
        fprintf(stderr, "%s\n", dlerror());
        return 5;
    }
    puts("boringssl: integrity and SHA-256 vector passed");
    return 0;
}
