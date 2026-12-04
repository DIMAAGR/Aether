#include <android/dlext.h>
#include <dlfcn.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

#define ROOT "/data/local/tmp/aether-diff/m03-namespace"
#define SONAME "libcollision.so"

typedef struct android_namespace_t namespace;
typedef namespace *(*create_namespace)(
    const char *, const char *, const char *, uint64_t, const char *,
    namespace *, const void *
);

static const uint64_t ISOLATED = 1;

void inspect_entry(void) {
    // A função interna recebe uma posição da imagem chamadora para resolver
    // seu namespace pai. A chamada pública equivalente faz essa extração.
    create_namespace create = (create_namespace)dlsym(
        RTLD_DEFAULT, "__loader_android_create_namespace"
    );
    if (create == NULL) _exit(101);

    namespace *left = create(
        "aether_left", NULL, ROOT "/left", ISOLATED, NULL, NULL, inspect_entry
    );
    namespace *right = create(
        "aether_right", NULL, ROOT "/right", ISOLATED, NULL, NULL, inspect_entry
    );
    if (left == NULL || right == NULL || left == right) _exit(102);

    const android_dlextinfo left_info = {
        .flags = ANDROID_DLEXT_USE_NAMESPACE,
        .library_namespace = left,
    };
    const android_dlextinfo right_info = {
        .flags = ANDROID_DLEXT_USE_NAMESPACE,
        .library_namespace = right,
    };
    void *first = android_dlopen_ext(SONAME, RTLD_NOW | RTLD_LOCAL, &left_info);
    void *second = android_dlopen_ext(SONAME, RTLD_NOW | RTLD_LOCAL, &right_info);
    if (first == NULL || second == NULL || first == second) _exit(103);

    int (*first_value)(void) = (int (*)(void))dlsym(first, "aether_namespace_value");
    int (*second_value)(void) = (int (*)(void))dlsym(second, "aether_namespace_value");
    if (first_value == NULL || second_value == NULL) _exit(104);
    const int a = first_value();
    const int b = second_value();
    if (a != 7 || b != 35) _exit(105);

    if (dlsym(first, "aether_namespace_hidden") != NULL) _exit(106);
    const char *hidden = dlerror();
    if (hidden == NULL || strstr(hidden, "undefined symbol: aether_namespace_hidden") == NULL) {
        _exit(107);
    }

    if (dlsym(RTLD_DEFAULT, "aether_namespace_value") != NULL) _exit(108);
    const char *other_scope = dlerror();
    if (other_scope == NULL || strstr(other_scope, "undefined symbol: aether_namespace_value") == NULL) {
        _exit(109);
    }

    void *outside = android_dlopen_ext(ROOT "/right/" SONAME, RTLD_NOW | RTLD_LOCAL, &left_info);
    if (outside != NULL) _exit(110);
    const char *denied = dlerror();
    if (denied == NULL || strstr(denied, "not accessible for the namespace \"aether_left\"") == NULL) {
        _exit(111);
    }
    _exit(a + b);
}
