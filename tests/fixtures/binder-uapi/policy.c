#include <sepol/policydb/services.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int decide(const char *source, const char *target, const char *class_name,
                  const char *permission) {
    sepol_security_id_t caller, object;
    sepol_security_class_t class_id = 0;
    sepol_access_vector_t requested = 0;
    struct sepol_av_decision decision = {0};
    if (sepol_context_to_sid(source, strlen(source) + 1, &caller) != 0 ||
        sepol_context_to_sid(target, strlen(target) + 1, &object) != 0 ||
        sepol_string_to_security_class(class_name, &class_id) != 0 ||
        sepol_string_to_av_perm(class_id, permission, &requested) != 0 ||
        class_id == 0 || requested == 0 ||
        sepol_compute_av(caller, object, class_id, requested, &decision) != 0) {
        return -1;
    }
    return (decision.allowed & requested) == requested;
}

static int check(const char *source, const char *target, const char *class_name,
                 const char *permission, int expected) {
    int decision = decide(source, target, class_name, permission);
    printf("%s %s %s %s: %s\n", source, target, class_name, permission,
           decision < 0 ? "invalid" : (decision ? "allowed" : "denied"));
    return decision == expected;
}

static int load_policy(const char *path) {
    FILE *file = fopen(path, "rb");
    if (!file) return -1;
    if (fseek(file, 0, SEEK_END) != 0) { fclose(file); return -1; }
    long size = ftell(file);
    if (size <= 0 || size > 16 * 1024 * 1024 || fseek(file, 0, SEEK_SET) != 0) {
        fclose(file);
        return -1;
    }
    void *image = malloc((size_t)size);
    int result = -1;
    if (image && fread(image, 1, (size_t)size, file) == (size_t)size) {
        result = sepol_load_policy(image, (size_t)size);
    }
    free(image);
    fclose(file);
    return result;
}

static ssize_t read_exact(int fd, void *buffer, size_t size) {
    size_t offset = 0;
    while (offset < size) {
        ssize_t count = read(fd, (char *)buffer + offset, size - offset);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) return count < 0 || offset != 0 ? -1 : 0;
        offset += (size_t)count;
    }
    return (ssize_t)offset;
}

static size_t vector_response(char *tokens[], unsigned char response[25]) {
    char *end;
    unsigned long class_id = strtoul(tokens[3], &end, 10);
    if (*end || class_id == 0 || class_id > UINT16_MAX) return 1;
    unsigned long requested = strtoul(tokens[4], &end, 16);
    if (*end || requested > UINT32_MAX) return 1;
    sepol_security_id_t caller, object;
    struct sepol_av_decision decision = {0};
    if (sepol_context_to_sid(tokens[1], strlen(tokens[1]) + 1, &caller) != 0 ||
        sepol_context_to_sid(tokens[2], strlen(tokens[2]) + 1, &object) != 0 ||
        sepol_compute_av(caller, object, (sepol_security_class_t)class_id,
                         (sepol_access_vector_t)requested, &decision) != 0) return 1;
    uint32_t fields[] = {
        decision.allowed, decision.decided, decision.auditallow,
        decision.auditdeny, decision.seqno, 0, // SELinux enforcing, no permissive-domain flag.
    };
    fprintf(stderr, "policy av: %s %s %lu requested=%lx allowed=%x\n",
            tokens[1], tokens[2], class_id, requested, decision.allowed);
    response[0] = 3;
    for (size_t i = 0; i < sizeof(fields) / sizeof(fields[0]); ++i) {
        for (size_t j = 0; j < 4; ++j) {
            response[1 + 4 * i + j] = (unsigned char)(fields[i] >> (8 * j));
        }
    }
    return 25;
}

static int write_exact(int fd, const unsigned char *data, size_t size) {
    size_t offset = 0;
    while (offset < size) {
        ssize_t count = write(fd, data + offset, size - offset);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) return -1;
        offset += (size_t)count;
    }
    return 0;
}

static int serve(int fd) {
    // Only the compositor's private socketpair is passed to this process.
    // A length prefix keeps malformed requests from growing without bound.
    for (;;) {
        unsigned char length[2];
        ssize_t status = read_exact(fd, length, sizeof(length));
        if (status == 0) return 0;
        if (status < 0) return 9;
        size_t size = (size_t)length[0] | (size_t)length[1] << 8;
        char request[1024];
        if (size == 0 || size >= sizeof(request) ||
            read_exact(fd, request, size) != (ssize_t)size) return 9;
        request[size] = '\0';
        unsigned char response[25] = {2}; // Invalid policy request.
        size_t reply_size = 1;
        if (memchr(request, '\0', size) == NULL) {
            char *tokens[5] = {0};
            char *cursor = request;
            size_t count = 0;
            while (cursor && count < 5) {
                tokens[count++] = cursor;
                cursor = strchr(cursor, ' ');
                if (cursor) *cursor++ = '\0';
                if (!tokens[count - 1][0]) break;
            }
            if (!cursor && count == 5 && strcmp(tokens[0], "av") == 0) {
                reply_size = vector_response(tokens, response);
            } else if (!cursor && count == 4) {
                int outcome = decide(tokens[0], tokens[1], tokens[2], tokens[3]);
                if (outcome >= 0) response[0] = (unsigned char)outcome;
            }
        }
        if (write_exact(fd, response, reply_size) != 0) return 10;
    }
}

int main(int argc, char **argv) {
    if (argc != 3 && argc != 4) return 1;
    if (load_policy(argv[1]) != 0) return 1;
    if (argc == 4) {
        char *end = NULL;
        long fd = strtol(argv[3], &end, 10);
        if (strcmp(argv[2], "--socket") != 0 || *end != '\0' || fd < 3 || fd > INT_MAX) return 1;
        return serve((int)fd);
    }
    const char *activity = argv[2];
    if (!check("u:r:shell:s0", activity, "service_manager", "find", 1)) return 2;
    if (!check("u:r:shell:s0", activity, "service_manager", "add", 0)) return 3;
    if (!check("u:r:system_server:s0", activity, "service_manager", "add", 1)) return 4;
    if (!check("u:r:shell:s0", "u:r:system_server:s0", "binder", "call", 1)) return 5;
    if (!check("u:r:aether_unprovisioned:s0", activity, "service_manager", "find", -1)) return 6;
    if (!check("u:r:servicemanager:s0", "u:r:servicemanager:s0",
               "binder", "set_context_mgr", 1)) return 7;
    if (!check("u:r:shell:s0", "u:r:shell:s0", "binder", "set_context_mgr", 0)) return 8;
    return 0;
}
