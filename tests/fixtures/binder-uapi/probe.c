#include <errno.h>
#include <fcntl.h>
#include <linux/android/binder.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <uchar.h>
#include <sys/eventfd.h>
#include <sys/epoll.h>
#include <sys/timerfd.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/system_properties.h>
#include <unistd.h>

#ifdef AETHER_SURFACE_PROBE
#include <poll.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <time.h>
#endif
static int check_open(void) {
    int fd = open("/dev/binder", O_RDWR | O_CLOEXEC);
    if (fd < 0) { perror("binder open"); return -1; }

    struct binder_version version = {0};
    int fd_flags = fcntl(fd, F_GETFD);
    int status_flags = fcntl(fd, F_GETFL);
    if (fd_flags != FD_CLOEXEC || status_flags < 0 || (status_flags & O_ACCMODE) != O_RDWR ||
        ioctl(fd, BINDER_VERSION, &version) != 0 ||
        version.protocol_version != BINDER_CURRENT_PROTOCOL_VERSION) {
        close(fd);
        return -1;
    }
    return fd;
}

static int check_looper(int fd) {
    if (ioctl(fd, BINDER_WRITE_READ, (void *)0) != -1 || errno != EFAULT) return 8;

    const unsigned int enter_and_fail[] = {BC_ENTER_LOOPER, BC_ACQUIRE_RESULT, 0};
    struct binder_write_read bwr = {
        .write_size = sizeof(enter_and_fail),
        .write_buffer = (binder_uintptr_t)enter_and_fail,
        .read_consumed = 16,
    };
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != -1 || errno != EINVAL ||
        bwr.write_consumed != sizeof(unsigned int) || bwr.read_consumed != 0) return 9;

    const unsigned int enter_and_exit[] = {BC_ENTER_LOOPER, BC_EXIT_LOOPER};
    bwr.write_buffer = (binder_uintptr_t)enter_and_exit;
    bwr.write_size = sizeof(enter_and_exit);
    // The earlier command is already consumed. Only EXIT should remain.
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != 0 ||
        bwr.write_consumed != sizeof(enter_and_exit)) return 10;

    bwr.write_buffer = 0;
    bwr.write_size = sizeof(unsigned int);
    bwr.write_consumed = 0;
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != -1 || errno != EFAULT ||
        bwr.write_consumed != 0) return 11;
    if (ioctl(fd, BINDER_THREAD_EXIT, 0) != 0) return 12;
    return 0;
}

static int check_mapping(int fd) {
    const size_t size = 1024 * 1024 - 2 * (size_t)sysconf(_SC_PAGESIZE);
    const int flags = MAP_PRIVATE | MAP_NORESERVE;
    if (mmap(NULL, size, PROT_READ | PROT_WRITE, flags, fd, 0) != MAP_FAILED ||
        errno != EPERM) return 13;
    void *area = mmap(NULL, size, PROT_READ, flags, fd, 0);
    if (area == MAP_FAILED) return 14;
    if (mprotect(area, size, PROT_READ | PROT_WRITE) != -1 || errno != EACCES) return 15;
    if (mmap(NULL, size, PROT_READ, flags, fd, 0) != MAP_FAILED || errno != EBUSY) return 16;
    if (munmap(area, size) != 0) return 17;
    if (mmap(NULL, size, PROT_READ, flags, fd, 0) != MAP_FAILED || errno != EBUSY) return 18;
    return 0;
}

static int check_context(const char *expected) {
    int fd = check_open();
    if (fd < 0) return 20;
    if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, (void *)0) != -1 || errno != EINVAL) return 21;
    struct flat_binder_object object = {.flags = FLAT_BINDER_FLAG_TXN_SECURITY_CTX};
    int result = ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &object);
    if (strcmp(expected, "hold") == 0) {
        if (result != 0 || getuid() != 1000) return 28;
        puts("binder-uapi: context=held");
        fflush(stdout);
        char command;
        if (read(STDIN_FILENO, &command, 1) != 1 || close(fd) != 0) return 29;
        puts("binder-uapi: context=released");
        return 0;
    }
    if (strcmp(expected, "allow") == 0) {
        if (result != 0 || getuid() != 1000) return 22;
        int other = check_open();
        if (other < 0) return 23;
        if (ioctl(other, BINDER_SET_CONTEXT_MGR_EXT, &object) != -1 || errno != EBUSY) return 24;
        if (close(fd) != 0 || ioctl(other, BINDER_SET_CONTEXT_MGR_EXT, &object) != 0 ||
            close(other) != 0) return 25;
    } else {
        int expected_errno = strcmp(expected, "deny") == 0 ? EACCES :
                             strcmp(expected, "busy") == 0 ? EBUSY : EIO;
        if (result != -1 || errno != expected_errno || close(fd) != 0) return 26;
    }
    printf("binder-uapi: context=%s\n", expected);
    return 0;
}

static int check_events(void) {
    _Static_assert(sizeof(struct epoll_event) == 16, "ARM64 epoll_event ABI");
    int counter = eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK);
    int queue = epoll_create1(EPOLL_CLOEXEC);
    if (counter < 0 || queue < 0) return 30;
    struct epoll_event input = {.events = EPOLLIN, .data.u64 = UINT64_C(0xfeed0123456789ab)};
    struct epoll_event output = {0};
    if (epoll_ctl(queue, EPOLL_CTL_ADD, counter, &input) != 0 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 31;
    uint64_t value = 4;
    if (write(counter, &value, sizeof(value)) != sizeof(value) ||
        write(counter, &value, sizeof(value)) != sizeof(value)) return 32;
    for (int i = 0; i < 2; ++i) {
        if (epoll_wait(queue, &output, 1, 1000) != 1 ||
            output.events != EPOLLIN || output.data.u64 != input.data.u64) return 33;
    }
    if (read(counter, &value, sizeof(value)) != sizeof(value) || value != 8 ||
        read(counter, &value, sizeof(value)) != -1 || errno != EAGAIN ||
        epoll_wait(queue, &output, 1, 0) != 0) return 34;
    value = 1;
    if (write(counter, &value, sizeof(value)) != sizeof(value) || close(counter) != 0 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 35;
    int timer = timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK | TFD_CLOEXEC);
    if (timer < 0 || epoll_ctl(queue, EPOLL_CTL_ADD, timer, &input) != 0 ||
        read(timer, &value, sizeof(value)) != -1 || errno != EAGAIN) return 36;
    struct itimerspec spec = {.it_value.tv_nsec = 20000000};
    if (timerfd_settime(timer, 0, &spec, NULL) != 0 ||
        epoll_wait(queue, &output, 1, 1000) != 1 || output.events != EPOLLIN ||
        read(timer, &value, sizeof(value)) != sizeof(value) || value != 1 ||
        epoll_wait(queue, &output, 1, 0) != 0) return 37;
    if (close(timer) != 0 || close(queue) != 0) return 38;
    puts("binder-uapi: eventfd=counter epoll=level-and-close timerfd=one-expiration");
    return 0;
}

static int binder_write(int fd, uint32_t command, const void *payload, size_t len) {
    unsigned char packet[sizeof(command) + sizeof(struct binder_transaction_data)];
    memcpy(packet, &command, sizeof(command));
    memcpy(packet + sizeof(command), payload, len);
    struct binder_write_read bwr = {
        .write_size = sizeof(command) + len,
        .write_buffer = (binder_uintptr_t)packet,
    };
    if (ioctl(fd, BINDER_WRITE_READ, &bwr) != 0 || bwr.write_consumed != bwr.write_size) return -1;
    return 0;
}

static int binder_read(int fd, uint32_t expected, struct binder_transaction_data *transaction) {
    unsigned char packet[256];
    for (unsigned int attempt = 0; attempt < 64; ++attempt) {
        struct binder_write_read bwr = {.read_size = sizeof(packet), .read_buffer = (binder_uintptr_t)packet};
        if (ioctl(fd, BINDER_WRITE_READ, &bwr) != 0) return -1;
        size_t offset = 0;
        while (offset + sizeof(uint32_t) <= bwr.read_consumed) {
            uint32_t code;
            memcpy(&code, packet + offset, sizeof(code));
            offset += sizeof(code);
            if (code == BR_NOOP || (code == BR_TRANSACTION_COMPLETE && code != expected)) continue;
            if (code == BR_INCREFS || code == BR_ACQUIRE || code == BR_RELEASE || code == BR_DECREFS) {
                struct binder_ptr_cookie node;
                if (offset + sizeof(node) > bwr.read_consumed) return -1;
                memcpy(&node, packet + offset, sizeof(node));
                offset += sizeof(node);
                if (code == BR_INCREFS || code == BR_ACQUIRE) {
                    uint32_t ack = code == BR_INCREFS ? BC_INCREFS_DONE : BC_ACQUIRE_DONE;
                    if (binder_write(fd, ack, &node, sizeof(node)) != 0) return -1;
                }
                continue;
            }
            if (code != expected) return -1;
            if (code == BR_DEAD_REPLY || code == BR_TRANSACTION_COMPLETE) return 0;
            if (offset + sizeof(*transaction) > bwr.read_consumed) return -1;
            memcpy(transaction, packet + offset, sizeof(*transaction));
            return 0;
        }
    }
    return -1;
}

static int read_int_and_free(int fd, const struct binder_transaction_data *data,
                             const void *arena, size_t size, uint32_t *value) {
    uintptr_t start = (uintptr_t)arena;
    uintptr_t location = data->data.ptr.buffer;
    if (data->data_size != sizeof(*value) || data->offsets_size != 0 ||
        location < start || location - start > size - sizeof(*value)) return -1;
    memcpy(value, (const void *)location, sizeof(*value));
    return binder_write(fd, BC_FREE_BUFFER, &data->data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int parcel_fixture(int server, uint32_t value, int expect_death) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 40;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 41;
    if (server) {
        struct flat_binder_object node = {
            .binder = (binder_uintptr_t)&fd, .cookie = (binder_uintptr_t)&arena,
        };
        if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &node) != 0) return 42;
        puts("binder-uapi: parcel server ready");
        fflush(stdout);
        for (unsigned int i = 0; i < 2; ++i) {
            struct binder_transaction_data incoming = {0};
            uint32_t input;
            if (binder_read(fd, BR_TRANSACTION, &incoming) != 0 ||
                incoming.target.ptr != node.binder || incoming.cookie != node.cookie ||
                incoming.code != 1 || incoming.sender_euid != 2000 || incoming.sender_pid <= 0 ||
                read_int_and_free(fd, &incoming, arena, size, &input) != 0) return 43;
            printf("binder-uapi: transaction pid=%d uid=%u value=%u\n",
                   incoming.sender_pid, incoming.sender_euid, input);
            if (expect_death) {
                fflush(stdout);
                char command;
                return read(STDIN_FILENO, &command, 1) == 1 && close(fd) == 0 ? 0 : 47;
            }
            uint32_t answer = input * 2;
            struct binder_transaction_data reply = {.data_size = sizeof(answer), .data.ptr.buffer = (binder_uintptr_t)&answer};
            if (binder_write(fd, BC_REPLY, &reply, sizeof(reply)) != 0) return 44;
        }
    } else {
        struct binder_transaction_data request = {
            .target.handle = 0, .code = 1, .data_size = sizeof(value), .data.ptr.buffer = (binder_uintptr_t)&value,
        };
        struct binder_transaction_data reply = {0};
        uint32_t answer;
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0) return 45;
        if (expect_death) {
            puts("binder-uapi: parcel submitted");
            fflush(stdout);
            if (binder_read(fd, BR_DEAD_REPLY, &reply) != 0) return 48;
            puts("binder-uapi: parcel dead reply");
        } else {
            if (binder_read(fd, BR_REPLY, &reply) != 0 ||
                read_int_and_free(fd, &reply, arena, size, &answer) != 0 || answer != value * 2) return 45;
            printf("binder-uapi: parcel reply=%u\n", answer);
        }
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 46 : 0;
}

static int oneway_fixture(int server) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 75;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 76;
    if (server) {
        struct flat_binder_object node = {
            .binder = (binder_uintptr_t)&fd, .cookie = (binder_uintptr_t)&arena,
        };
        if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &node) != 0) return 77;
        puts("binder-uapi: oneway receiver ready");
        fflush(stdout);
        char gate;
        if (read(STDIN_FILENO, &gate, 1) != 1) return 78;
        for (uint32_t index = 1; index <= 2; ++index) {
            struct binder_transaction_data transaction;
            uint32_t value;
            if (binder_read(fd, BR_TRANSACTION, &transaction) != 0 ||
                transaction.target.ptr != node.binder || transaction.cookie != node.cookie ||
                transaction.code != index || transaction.flags != TF_ONE_WAY ||
                transaction.sender_pid != 0 || transaction.sender_euid != 2000 ||
                read_int_and_free(fd, &transaction, arena, size, &value) != 0 || value != index * 3)
                return 79;
        }
        puts("binder-uapi: oneway order=1,2 pid=0 uid=2000");
    } else {
        for (uint32_t index = 1; index <= 2; ++index) {
            uint32_t value = index * 3;
            struct binder_transaction_data request = {
                .code = index, .flags = TF_ONE_WAY, .data_size = sizeof(value),
                .data.ptr.buffer = (binder_uintptr_t)&value,
            };
            if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
                binder_read(fd, BR_TRANSACTION_COMPLETE, NULL) != 0) return 80;
        }
        puts("binder-uapi: oneway both submissions acknowledged");
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 81 : 0;
}

static int manager_ping(void) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 49;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 50;
    struct binder_transaction_data request = {.target.handle = 0, .code = 0x5f504e47};
    struct binder_transaction_data response = {0};
    if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
        binder_read(fd, BR_REPLY, &response) != 0 || response.data_size != 0 ||
        response.offsets_size != 0 || (response.flags & TF_STATUS_CODE) != 0) return 51;
    if (binder_write(fd, BC_FREE_BUFFER, &response.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0 ||
        munmap(arena, size) != 0 || close(fd) != 0) return 52;
    puts("binder-uapi: original manager ping=ok");
    return 0;
}

// Both requests are pending on the same open file before either thread reads.
struct concurrent_ping {
    pthread_barrier_t submitted;
    int fd;
    uintptr_t base;
    size_t size;
};

static int concurrent_request(struct concurrent_ping *probe, int descriptor) {
    struct binder_transaction_data tx = {.code = descriptor ? 0x5f4e5446u : 0x5f504e47u};
    int sent = binder_write(probe->fd, BC_TRANSACTION, &tx, sizeof(tx));
    pthread_barrier_wait(&probe->submitted);
    if (sent != 0 || binder_read(probe->fd, BR_REPLY, &tx) != 0) return 1;
    static const char16_t name[] = u"android.os.IServiceManager";
    if (tx.offsets_size != 0 || (tx.flags & TF_STATUS_CODE) != 0 ||
        tx.data.ptr.buffer < probe->base || tx.data_size > probe->size ||
        tx.data.ptr.buffer - probe->base > probe->size - tx.data_size) return 2;
    if (descriptor) {
        uint32_t length;
        if (tx.data_size < sizeof(length) + sizeof(name)) return 3;
        const unsigned char *data = (const void *)tx.data.ptr.buffer;
        memcpy(&length, data, sizeof(length));
        if (length != sizeof(name)/sizeof(*name)-1 || memcmp(data + 4, name, sizeof(name)) != 0) return 4;
    } else if (tx.data_size != 0) return 5;
    return binder_write(probe->fd, BC_FREE_BUFFER, &tx.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0;
}

static void *descriptor_thread(void *arg) {
    return (void *)(intptr_t)concurrent_request(arg, 1);
}

static int manager_threads(void) {
    struct concurrent_ping probe = {.fd = check_open(), .size = 2 * (size_t)sysconf(_SC_PAGESIZE)};
    if (probe.fd < 0 || pthread_barrier_init(&probe.submitted, NULL, 2) != 0) return 128;
    void *arena = mmap(NULL, probe.size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, probe.fd, 0);
    if (arena == MAP_FAILED) return 129;
    probe.base = (uintptr_t)arena;
    pthread_t other;
    if (pthread_create(&other, NULL, descriptor_thread, &probe) != 0) return 130;
    int status = concurrent_request(&probe, 0);
    void *child;
    if (pthread_join(other, &child) != 0 || child != NULL || status != 0) return 131;
    if (pthread_barrier_destroy(&probe.submitted) != 0 || munmap(arena, probe.size) != 0 ||
        close(probe.fd) != 0) return 132;
    puts("binder-uapi: concurrent calls received their own ping and interface replies");
    return 0;
}

static int readiness_fixture(void) {
    const char *name = "servicemanager.ready";
    const prop_info *property = __system_property_find(name);
    char value[PROP_VALUE_MAX];
    if (!property || __system_property_get(name, value) != 5 || strcmp(value, "false") != 0 ||
        __system_property_set(name, "true") == 0) return 117;
    uint32_t serial = __system_property_serial(property);
    puts("binder-uapi: readiness initial=false unauthorized write rejected");
    fflush(stdout);
    const struct timespec timeout = {.tv_sec = 10};
    uint32_t changed;
    if (!__system_property_wait(property, serial, &changed, &timeout) || changed == serial ||
        __system_property_get(name, value) != 4 || strcmp(value, "true") != 0 || manager_ping() != 0)
        return 118;
    puts("binder-uapi: readiness published=true and manager answered");
    fflush(stdout);
#if defined(AETHER_VISUAL_READER)
    // A graphical session can deliberately retain its window for 300s.
    // The supervisor still bounds startup, close and child exit separately.
    const struct timespec revocation_timeout = {.tv_sec = 420};
#elif defined(AETHER_PACKAGE_BOOT_READER)
    // The upstream Installer waits ten seconds per connection attempt. Keep
    // the same revocation and serial assertions across a longer observed boot.
    const struct timespec revocation_timeout = {.tv_sec = 120};
#else
#define revocation_timeout timeout
#endif
    if (!__system_property_wait(property, changed, &serial, &revocation_timeout) || serial == changed ||
        __system_property_get(name, value) != 5 || strcmp(value, "false") != 0)
        return 119;
    puts("binder-uapi: readiness withdrawn=false");
    return 0;
}

static size_t encode_utf16(unsigned char *parcel, const char *name) {
    uint32_t length = (uint32_t)strlen(name);
    memcpy(parcel, &length, sizeof(length));
    for (uint32_t i = 0; i < length; ++i) {
        parcel[4 + 2 * i] = (unsigned char)name[i];
    }
    return (4 + 2 * ((size_t)length + 1) + 3) & ~(size_t)3;
}

static int lookup_service(int fd, uintptr_t arena, size_t arena_size, const char *name, int found,
                          uint32_t *handle) {
    unsigned char request_data[160] = {0};
    const uint32_t header[] = {0x80000000, UINT32_MAX, 0x53595354}; // Parcel kernel header.
    memcpy(request_data, header, sizeof(header));
    size_t length = sizeof(header);
    length += encode_utf16(request_data + length, "android.os.IServiceManager");
    length += encode_utf16(request_data + length, name);
    struct binder_transaction_data request = {
        .target.handle = 0, .code = 2, .flags = TF_ACCEPT_FDS,
        .data_size = length, .data.ptr.buffer = (binder_uintptr_t)request_data,
    };
    struct binder_transaction_data reply = {0};
    if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
        binder_read(fd, BR_REPLY, &reply) != 0 || (reply.flags & TF_STATUS_CODE) != 0) return -1;
    uintptr_t pointer = reply.data.ptr.buffer;
    if (pointer < arena || reply.data_size > arena_size || pointer - arena > arena_size - reply.data_size ||
        reply.data_size < sizeof(uint32_t) + sizeof(struct flat_binder_object)) return -1;
    uint32_t status;
    memcpy(&status, (const void *)pointer, sizeof(status));
    if (status != 0) return -1;
    struct flat_binder_object object;
    memcpy(&object, (const void *)(pointer + sizeof(status)), sizeof(object));
    if (found) {
        uintptr_t offset_ptr = reply.data.ptr.offsets;
        if (object.hdr.type != BINDER_TYPE_HANDLE || reply.offsets_size != sizeof(binder_size_t) ||
            offset_ptr < arena || offset_ptr - arena > arena_size - sizeof(binder_size_t)) return -1;
        binder_size_t offset;
        memcpy(&offset, (const void *)offset_ptr, sizeof(offset));
        if (offset != sizeof(status)) return -1;
        *handle = object.handle;
        if (binder_write(fd, BC_ACQUIRE, handle, sizeof(*handle)) != 0) return -1;
    } else if (object.hdr.type != BINDER_TYPE_BINDER || object.binder != 0 || object.cookie != 0) {
        return -1;
    }
    return binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int manager_lookup(void) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 53;
    void *area = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (area == MAP_FAILED) return 54;
    uint32_t handle = UINT32_MAX;
    if (lookup_service(fd, (uintptr_t)area, size, "aether.fixture.nonexistent", 0, &handle) != 0) return 55;
    if (lookup_service(fd, (uintptr_t)area, size, "manager", 1, &handle) != 0) return 56;
    struct binder_transaction_data ping = {.target.handle = handle, .code = 0x5f504e47};
    struct binder_transaction_data reply = {0};
    if (binder_write(fd, BC_TRANSACTION, &ping, sizeof(ping)) != 0 || binder_read(fd, BR_REPLY, &reply) != 0 ||
        (reply.flags & TF_STATUS_CODE) != 0 || reply.data_size != 0 ||
        binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0) return 57;
    if (binder_write(fd, BC_RELEASE, &handle, sizeof(handle)) != 0) return 59;
    if (munmap(area, size) != 0 || close(fd) != 0) return 58;
    puts("binder-uapi: checkService absent=null manager=handle ping=ok");
    return 0;
}

static int read_object(int fd, const struct binder_transaction_data *message,
                       const void *arena, size_t size, struct flat_binder_object *object) {
    uintptr_t start = (uintptr_t)arena, pointer = message->data.ptr.buffer;
    uintptr_t offsets = message->data.ptr.offsets;
    if (message->data_size != sizeof(*object) || message->offsets_size != sizeof(binder_size_t) ||
        pointer < start || pointer - start > size - sizeof(*object) ||
        offsets < start || offsets - start > size - sizeof(binder_size_t)) return -1;
    binder_size_t offset;
    memcpy(&offset, (const void *)offsets, sizeof(offset));
    if (offset != 0) return -1;
    memcpy(object, (const void *)pointer, sizeof(*object));
    if (object->hdr.type != BINDER_TYPE_HANDLE || object->handle == 0 ||
        binder_write(fd, BC_ACQUIRE, &object->handle, sizeof(object->handle)) != 0) return -1;
    return 0;
}

static int read_object_and_free(int fd, const struct binder_transaction_data *message,
                                const void *arena, size_t size, struct flat_binder_object *object) {
    if (read_object(fd, message, arena, size, object) != 0) return -1;
    return binder_write(fd, BC_FREE_BUFFER, &message->data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int send_object(int fd, uint32_t command, uint32_t code, struct flat_binder_object *object) {
    binder_size_t offset = 0;
    struct binder_transaction_data message = {
        .code = code, .data_size = sizeof(*object), .offsets_size = sizeof(offset),
        .data.ptr.buffer = (binder_uintptr_t)object, .data.ptr.offsets = (binder_uintptr_t)&offset,
    };
    return binder_write(fd, command, &message, sizeof(message));
}

static int send_int(int fd, uint32_t command, uint32_t handle, uint32_t code, uint32_t value) {
    struct binder_transaction_data message = {
        .target.handle = handle, .code = code, .data_size = sizeof(value),
        .data.ptr.buffer = (binder_uintptr_t)&value,
    };
    return binder_write(fd, command, &message, sizeof(message));
}

static int wide_parcel(int server) {
    enum { BYTES = 6332, OFFSETS = 21 };
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 120;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 121;
    struct flat_binder_object first = {.hdr.type = BINDER_TYPE_BINDER, .binder = 1, .cookie = 2};
    struct flat_binder_object second = {.hdr.type = BINDER_TYPE_BINDER, .binder = 3, .cookie = 4};
    struct binder_transaction_data message;
    uint32_t value = 0;
    if (server) {
        struct flat_binder_object root = {0};
        if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &root) != 0) return 122;
        puts("binder-uapi: wide receiver ready");
        fflush(stdout);
        if (binder_read(fd, BR_TRANSACTION, &message) != 0 || message.code != 93 ||
            message.data_size != BYTES || message.offsets_size != OFFSETS * sizeof(binder_size_t))
            return 123;
        uintptr_t base = (uintptr_t)arena;
        uintptr_t parcel = message.data.ptr.buffer, table = message.data.ptr.offsets;
        if (parcel < base || parcel - base > size - BYTES ||
            table < base || table - base > size - message.offsets_size) return 124;
        uint32_t handles[2] = {0};
        for (unsigned index = 0; index < OFFSETS; ++index) {
            binder_size_t offset;
            struct flat_binder_object object;
            memcpy(&offset, (const void *)(table + index * sizeof(offset)), sizeof(offset));
            if (offset != index * 32 + 4) return 125;
            memcpy(&object, (const void *)(parcel + offset), sizeof(object));
            if (object.hdr.type != BINDER_TYPE_HANDLE || object.handle == 0 ||
                (index >= 2 && handles[index % 2] != object.handle)) return 126;
            handles[index % 2] = object.handle;
        }
        memcpy(&value, (const void *)(parcel + BYTES - sizeof(value)), sizeof(value));
        if (handles[0] == handles[1] || value != 37 ||
            binder_write(fd, BC_FREE_BUFFER, &message.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0 ||
            send_int(fd, BC_REPLY, 0, 0, value * 2) != 0) return 127;
        puts("binder-uapi: 6332 bytes and 21 offsets preserved, two object identities translated");
    } else {
        uint8_t bytes[BYTES] = {0};
        binder_size_t offsets[OFFSETS];
        for (unsigned index = 0; index < OFFSETS; ++index) {
            offsets[index] = index * 32 + 4;
            memcpy(bytes + offsets[index], index % 2 ? &second : &first, sizeof(first));
        }
        value = 37;
        memcpy(bytes + BYTES - sizeof(value), &value, sizeof(value));
        struct binder_transaction_data request = {
            .code = 93, .data_size = sizeof(bytes), .offsets_size = sizeof(offsets),
            .data.ptr.buffer = (binder_uintptr_t)bytes, .data.ptr.offsets = (binder_uintptr_t)offsets,
        };
        offsets[1] = offsets[0] + 4;
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) == 0 || errno != EINVAL) return 128;
        offsets[1] = 36;
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
            binder_read(fd, BR_REPLY, &message) != 0 ||
            read_int_and_free(fd, &message, arena, size, &value) != 0 || value != 74) return 129;
        puts("binder-uapi: overlapping offsets rejected and subsequent wide transaction passed");
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 130 : 0;
}

static int send_file(int fd, uint32_t command, int source) {
    struct binder_fd_object object = {.hdr.type = BINDER_TYPE_FD, .fd = (uint32_t)source};
    binder_size_t offset = 0;
    struct binder_transaction_data message = {
        .data_size = sizeof(object), .offsets_size = sizeof(offset),
        .data.ptr.buffer = (binder_uintptr_t)&object, .data.ptr.offsets = (binder_uintptr_t)&offset,
    };
    return binder_write(fd, command, &message, sizeof(message));
}

static int binder_file_fixture(const char *mode, int granted) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 104;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 105;
    struct binder_transaction_data message;
    if (strcmp(mode, "file-server") == 0) {
        struct flat_binder_object root = {.flags = FLAT_BINDER_FLAG_ACCEPTS_FDS};
        if (granted < 0 || ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &root) != 0) return 106;
        puts("binder-uapi: file server ready");
        fflush(stdout);
        if (binder_read(fd, BR_TRANSACTION, &message) != 0 ||
            binder_write(fd, BC_FREE_BUFFER, &message.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0)
            return 107;
        if (send_file(fd, BC_REPLY, STDIN_FILENO) == 0 || errno != EACCES) return 108;
        if (message.flags & TF_ACCEPT_FDS) {
            if (send_file(fd, BC_REPLY, granted) != 0) return 109;
        } else {
            if (send_file(fd, BC_REPLY, granted) == 0 || errno != EACCES ||
                send_int(fd, BC_REPLY, 0, 0, 42) != 0) return 110;
            puts("binder-uapi: reply FD rejected without opt-in");
        }
    } else {
        int receive = strcmp(mode, "file-client") == 0;
        if (granted >= 0 && (send_file(fd, BC_TRANSACTION, granted) == 0 || errno != EACCES)) return 111;
        if (granted >= 0) puts("binder-uapi: Android fd use denied");
        struct binder_transaction_data request = {.flags = receive ? TF_ACCEPT_FDS : 0};
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
            binder_read(fd, BR_REPLY, &message) != 0) return 112;
        if (receive) {
            uintptr_t start = (uintptr_t)arena;
            if (message.data_size != sizeof(struct binder_fd_object) || message.offsets_size != sizeof(binder_size_t) ||
                message.data.ptr.buffer < start || message.data.ptr.buffer - start > size - sizeof(struct binder_fd_object) ||
                message.data.ptr.offsets < start || message.data.ptr.offsets - start > size - sizeof(binder_size_t))
                return 113;
            struct binder_fd_object object;
            binder_size_t offset;
            memcpy(&object, (const void *)message.data.ptr.buffer, sizeof(object));
            memcpy(&offset, (const void *)message.data.ptr.offsets, sizeof(offset));
            int received = (int)object.fd;
            char bytes[13];
            if (object.hdr.type != BINDER_TYPE_FD || offset != 0 ||
                fcntl(received, F_GETFD) != FD_CLOEXEC || (fcntl(received, F_GETFL) & O_ACCMODE) != O_RDONLY ||
                read(received, bytes, sizeof(bytes)) != sizeof(bytes) ||
                memcmp(bytes, "binder-grant\n", sizeof(bytes)) != 0 ||
                write(received, bytes, sizeof(bytes)) >= 0 || close(received) != 0 ||
                binder_write(fd, BC_FREE_BUFFER, &message.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0) return 114;
            puts("binder-uapi: granted read-only FD received with CLOEXEC");
        } else {
            uint32_t value;
            if (read_int_and_free(fd, &message, arena, size, &value) != 0 || value != 42) return 115;
        }
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 116 : 0;
}

static int add_service(int fd, const void *arena, size_t size, struct flat_binder_object object, int deny) {
    unsigned char request[160] = {0};
    const uint32_t header[] = {0x80000000, UINT32_MAX, 0x53595354};
    memcpy(request, header, sizeof(header));
    size_t length = sizeof(header);
    length += encode_utf16(request + length, "android.os.IServiceManager");
    length += encode_utf16(request + length, "activity");
    binder_size_t offset = length;
    memcpy(request + length, &object, sizeof(object));
    length += sizeof(object);
    const uint32_t fields[] = {12, 0, 8}; // SYSTEM stability, allowIsolated=false, priority default.
    memcpy(request + length, fields, sizeof(fields));
    length += sizeof(fields);
    struct binder_transaction_data transaction = {
        .code = 3, .flags = TF_ACCEPT_FDS, .data_size = length, .offsets_size = sizeof(offset),
        .data.ptr.buffer = (binder_uintptr_t)request, .data.ptr.offsets = (binder_uintptr_t)&offset,
    };
    struct binder_transaction_data reply;
    uintptr_t start = (uintptr_t)arena;
    int32_t status;
    if (binder_write(fd, BC_TRANSACTION, &transaction, sizeof(transaction)) != 0 ||
        binder_read(fd, BR_REPLY, &reply) != 0 || reply.data_size < sizeof(status) ||
        reply.data_size > size || reply.data.ptr.buffer < start ||
        reply.data.ptr.buffer - start > size - reply.data_size) return -1;
    memcpy(&status, (const void *)reply.data.ptr.buffer, sizeof(status));
    if (status != (deny ? -1 : 0)) {
        fprintf(stderr, "addService status=%d\n", status);
        return -1;
    }
    return binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int registered_service(const char *mode) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 91;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 92;
    struct binder_transaction_data incoming;
    uint32_t value;
    char gate;
    if (strcmp(mode, "service-client") == 0) {
        uint32_t handle;
        if (lookup_service(fd, (uintptr_t)arena, size, "activity", 1, &handle) != 0) return 93;
        struct binder_handle_cookie watch = {.handle = handle, .cookie = 0xabc01234};
        if (binder_write(fd, BC_REQUEST_DEATH_NOTIFICATION, &watch, sizeof(watch)) != 0 ||
            send_int(fd, BC_TRANSACTION, handle, 93, 21) != 0 ||
            binder_read(fd, BR_REPLY, &incoming) != 0 ||
            read_int_and_free(fd, &incoming, arena, size, &value) != 0 || value != 42) return 94;
        puts("binder-uapi: registered service reply=42");
        fflush(stdout);
        for (unsigned int attempt = 0; attempt < 2; ++attempt) {
            uint8_t packet[256];
            struct binder_write_read bwr = {.read_size = sizeof(packet), .read_buffer = (binder_uintptr_t)packet};
            if (ioctl(fd, BINDER_WRITE_READ, &bwr) != 0 || bwr.read_consumed != 16) return 95;
            uint32_t command;
            binder_uintptr_t cookie;
            memcpy(&command, packet + 4, sizeof(command));
            memcpy(&cookie, packet + 8, sizeof(cookie));
            if (cookie != watch.cookie) return 96;
            if (attempt == 0) {
                if (command != BR_DEAD_BINDER ||
                    binder_write(fd, BC_CLEAR_DEATH_NOTIFICATION, &watch, sizeof(watch)) != 0 ||
                    binder_write(fd, BC_DEAD_BINDER_DONE, &cookie, sizeof(cookie)) != 0) return 97;
            } else if (command != BR_CLEAR_DEATH_NOTIFICATION_DONE) return 98;
        }
        if (binder_write(fd, BC_RELEASE, &handle, sizeof(handle)) != 0) return 99;
        puts("binder-uapi: death cookie and clear acknowledgement verified");
    } else if (strcmp(mode, "service-absent") == 0) {
        uint32_t ignored;
        if (lookup_service(fd, (uintptr_t)arena, size, "activity", 0, &ignored) != 0) return 100;
        puts("binder-uapi: manager removed the dead service");
    } else {
        struct flat_binder_object object = {
            .hdr.type = BINDER_TYPE_BINDER, .binder = (binder_uintptr_t)&fd,
            .cookie = (binder_uintptr_t)&arena,
        };
        int deny = strcmp(mode, "service-denied") == 0;
        if (add_service(fd, arena, size, object, deny) != 0) return 101;
        puts(deny ? "binder-uapi: manager rejected addService" : "binder-uapi: manager registered independent service");
        fflush(stdout);
        if (!deny && (binder_read(fd, BR_TRANSACTION, &incoming) != 0 || incoming.code != 93 ||
            incoming.target.ptr != object.binder || incoming.cookie != object.cookie ||
            incoming.sender_euid != 2000 || incoming.sender_pid <= 0 ||
            read_int_and_free(fd, &incoming, arena, size, &value) != 0 ||
            send_int(fd, BC_REPLY, 0, 0, value * 2) != 0 ||
            read(STDIN_FILENO, &gate, 1) != 1)) return 102;
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 103 : 0;
}

static int callback_fixture(int server) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 82;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 83;
    struct flat_binder_object object = {
        .hdr.type = BINDER_TYPE_BINDER, .binder = (binder_uintptr_t)&fd,
        .cookie = (binder_uintptr_t)&arena,
    };
    struct binder_transaction_data incoming;
    uint32_t value;
    if (server) {
        if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &object) != 0) return 84;
        puts("binder-uapi: callback server ready");
        fflush(stdout);
        if (binder_read(fd, BR_TRANSACTION, &incoming) != 0 || incoming.code != 5 ||
            incoming.sender_euid != 2000 || incoming.sender_pid <= 0 ||
            read_object(fd, &incoming, arena, size, &object) != 0) return 85;
        binder_uintptr_t outer = incoming.data.ptr.buffer;
        binder_uintptr_t interior = outer + 4;
        if (binder_write(fd, BC_FREE_BUFFER, &interior, sizeof(interior)) == 0 || errno != EINVAL) return 117;
        if (send_int(fd, BC_TRANSACTION, object.handle, 6, 42) != 0 ||
            binder_read(fd, BR_REPLY, &incoming) != 0 ||
            incoming.data.ptr.buffer == outer ||
            read_int_and_free(fd, &incoming, arena, size, &value) != 0 || value != 43) return 86;
        if (memcmp((const void *)outer, &object, sizeof(object)) != 0 ||
            binder_write(fd, BC_FREE_BUFFER, &outer, sizeof(outer)) != 0 ||
            binder_write(fd, BC_RELEASE, &object.handle, sizeof(object.handle)) != 0 ||
            send_int(fd, BC_REPLY, 0, 0, value + 1) != 0) return 87;
        puts("binder-uapi: nested reply=43 while retaining outer parcel");
    } else {
        if (send_object(fd, BC_TRANSACTION, 5, &object) != 0 ||
            binder_read(fd, BR_TRANSACTION, &incoming) != 0 || incoming.code != 6 ||
            incoming.target.ptr != object.binder || incoming.cookie != object.cookie ||
            incoming.sender_euid != 1000 || incoming.sender_pid <= 0 ||
            read_int_and_free(fd, &incoming, arena, size, &value) != 0 || value != 42) return 88;
        if (send_int(fd, BC_REPLY, 0, 0, value + 1) != 0 ||
            binder_read(fd, BR_REPLY, &incoming) != 0 ||
            read_int_and_free(fd, &incoming, arena, size, &value) != 0 || value != 44) return 89;
        puts("binder-uapi: reentrant callback=42 outer reply=44");
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 90 : 0;
}

static int transfer_fixture(const char *mode) {
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 60;
    void *arena = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (arena == MAP_FAILED) return 61;
    struct binder_transaction_data message = {0};
    struct flat_binder_object object = {0};
    if (strcmp(mode, "transfer-owner") == 0) {
        object.hdr.type = BINDER_TYPE_BINDER;
        object.binder = (binder_uintptr_t)&fd;
        object.cookie = (binder_uintptr_t)&arena;
        if (send_object(fd, BC_TRANSACTION, 2, &object) != 0 ||
            binder_read(fd, BR_REPLY, &message) != 0 || message.data_size != 0 ||
            binder_write(fd, BC_FREE_BUFFER, &message.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0) return 62;
        puts("binder-uapi: owner object registered");
        fflush(stdout);
        if (binder_read(fd, BR_TRANSACTION, &message) != 0 ||
            message.target.ptr != object.binder || message.cookie != object.cookie || message.code != 1) return 63;
        uint32_t value;
        if (read_int_and_free(fd, &message, arena, size, &value) != 0) return 64;
        printf("binder-uapi: original object invoked pid=%d uid=%u value=%u\n",
               message.sender_pid, message.sender_euid, value);
        value *= 2;
        struct binder_transaction_data reply = {.data_size = sizeof(value), .data.ptr.buffer = (binder_uintptr_t)&value};
        if (binder_write(fd, BC_REPLY, &reply, sizeof(reply)) != 0) return 65;
    } else if (strcmp(mode, "transfer-context") == 0) {
        if (ioctl(fd, BINDER_SET_CONTEXT_MGR_EXT, &object) != 0) return 66;
        puts("binder-uapi: transfer context ready");
        fflush(stdout);
        if (binder_read(fd, BR_TRANSACTION, &message) != 0 || message.code != 2 ||
            read_object_and_free(fd, &message, arena, size, &object) != 0) return 67;
        struct binder_transaction_data reply = {0};
        if (binder_write(fd, BC_REPLY, &reply, sizeof(reply)) != 0) return 68;
        if (binder_read(fd, BR_TRANSACTION, &message) != 0 || message.code != 3 ||
            message.data_size != 0 ||
            binder_write(fd, BC_FREE_BUFFER, &message.data.ptr.buffer, sizeof(binder_uintptr_t)) != 0 ||
            send_object(fd, BC_REPLY, 0, &object) != 0) return 69;
        if (binder_write(fd, BC_RELEASE, &object.handle, sizeof(object.handle)) != 0) return 73;
        puts("binder-uapi: context forwarded imported handle");
    } else {
        struct binder_transaction_data request = {.code = 3};
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
            binder_read(fd, BR_REPLY, &message) != 0 ||
            read_object_and_free(fd, &message, arena, size, &object) != 0) return 70;
        uint32_t value = 39;
        request = (struct binder_transaction_data){
            .target.handle = object.handle, .code = 1, .data_size = sizeof(value),
            .data.ptr.buffer = (binder_uintptr_t)&value,
        };
        if (binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) != 0 ||
            binder_read(fd, BR_REPLY, &message) != 0 ||
            read_int_and_free(fd, &message, arena, size, &value) != 0 || value != 78) return 71;
        if (binder_write(fd, BC_RELEASE, &object.handle, sizeof(object.handle)) != 0) return 74;
        puts("binder-uapi: transferred object reply=78");
    }
    return munmap(arena, size) != 0 || close(fd) != 0 ? 72 : 0;
}

#ifdef AETHER_SURFACE_PROBE
static int surface_call(int fd, uint32_t service, uint32_t code, const char *interface,
                        const int64_t *ack, int listener, struct binder_transaction_data *reply) {
    unsigned char data[160] = {0};
    const uint32_t header[] = {0x80000000, UINT32_MAX, 0x53595354};
    size_t length = 0;
    if (interface) {
        memcpy(data, header, sizeof(header));
        length = sizeof(header) + encode_utf16(data + sizeof(header), interface);
    }
    binder_size_t offset = length;
    if (listener) {
        struct flat_binder_object object = {
            .hdr.type = BINDER_TYPE_BINDER, .binder = 0x70, .cookie = 0x71,
        };
        memcpy(data + length, &object, sizeof(object));
        length += sizeof(object) + sizeof(uint32_t);
        const uint32_t system = 12;
        memcpy(data + length - sizeof(system), &system, sizeof(system));
    } else if (ack) {
        memcpy(data + length, ack, 2 * sizeof(*ack));
        length += 2 * sizeof(*ack);
    }
    struct binder_transaction_data request = {
        .target.handle = service, .code = code, .flags = ack ? TF_ONE_WAY : TF_ACCEPT_FDS,
        .data_size = length, .offsets_size = listener ? sizeof(offset) : 0,
        .data.ptr.buffer = (binder_uintptr_t)data,
        .data.ptr.offsets = listener ? (binder_uintptr_t)&offset : 0,
    };
    return binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) ||
           binder_read(fd, ack ? BR_TRANSACTION_COMPLETE : BR_REPLY, reply);
}

static int surface_node(int fd, struct binder_transaction_data *reply, size_t offset, uint32_t *handle) {
    struct flat_binder_object object;
    binder_size_t observed;
    if (reply->offsets_size != sizeof(observed) || reply->data_size < offset + sizeof(object)) return -1;
    memcpy(&observed, (const void *)(uintptr_t)reply->data.ptr.offsets, sizeof(observed));
    memcpy(&object, (const void *)(uintptr_t)(reply->data.ptr.buffer + offset), sizeof(object));
    if (offset != observed || object.hdr.type != BINDER_TYPE_HANDLE) return -1;
    *handle = object.handle;
    return binder_write(fd, BC_ACQUIRE, handle, sizeof(*handle));
}

// Android 15 r1 CreateSurfaceResult and legacy layer_state_t have the same
// wire layout in the reference and the private compositor.
struct layer_request {
    unsigned char bytes[2048];
    binder_size_t offsets[8];
    size_t size, count;
};

static void layer_raw(struct layer_request *r, const void *p, size_t n) {
    memcpy(r->bytes + r->size, p, n);
    r->size += n;
}

static void layer_word(struct layer_request *r, uint32_t word) {
    layer_raw(r, &word, sizeof(word));
}

static void layer_long(struct layer_request *r, uint64_t word) {
    layer_raw(r, &word, sizeof(word));
}

static void layer_interface(struct layer_request *r, const char *name) {
    const uint32_t header[] = {0x80000000, UINT32_MAX, 0x53595354};
    layer_raw(r, header, sizeof(header));
    r->size += encode_utf16(r->bytes + r->size, name);
}

static void layer_binder(struct layer_request *r, uint32_t handle) {
    struct flat_binder_object object = {.hdr.type = handle ? BINDER_TYPE_HANDLE : BINDER_TYPE_BINDER};
    if (handle) {
        r->offsets[r->count++] = r->size;
        object.handle = handle;
    }
    layer_raw(r, &object, sizeof(object));
    layer_word(r, handle ? 12 : 0);
}

static int layer_transact(int fd, uint32_t node, uint32_t code, struct layer_request *r,
                          struct binder_transaction_data *reply) {
    struct binder_transaction_data request = {
        .target.handle = node, .code = code, .flags = TF_ACCEPT_FDS,
        .data_size = r->size, .offsets_size = r->count * sizeof(r->offsets[0]),
        .data.ptr.buffer = (binder_uintptr_t)r->bytes,
        .data.ptr.offsets = (binder_uintptr_t)r->offsets,
    };
    return binder_write(fd, BC_TRANSACTION, &request, sizeof(request)) || binder_read(fd, BR_REPLY, reply);
}

// Use the live primary display in each domain. Do not assume the AVD
// assigns the same physical ID as the private headless compositor.
static int probe_display_token(int fd, uint32_t service, const char *composer) {
    struct binder_transaction_data reply = {0};
    if (surface_call(fd, service, 64, composer, NULL, 0, &reply) ||
        reply.data_size != 8 || reply.offsets_size) return 135;
    int32_t limit[2];
    memcpy(limit, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(limit));
    if (limit[0] || limit[1] < 1 ||
        binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 136;
    printf("surface-probe: max acquired buffers %d\n", limit[1]);
    if (surface_call(fd, service, 6, composer, NULL, 0, &reply) ||
        reply.data_size < 16 || reply.offsets_size) return 130;
    const void *body = (const void *)(uintptr_t)reply.data.ptr.buffer;
    int32_t fields[2];
    uint64_t primary;
    memcpy(fields, body, sizeof(fields));
    memcpy(&primary, (const unsigned char *)body + 8, sizeof(primary));
    if (fields[0] || fields[1] < 1 || reply.data_size != 8 + 8ULL * fields[1] ||
        binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 131;
    uint32_t token = 0;
    for (int attempt = 0; attempt < 3; ++attempt) {
        struct layer_request r = {0};
        layer_interface(&r, composer);
        // Port and model all ones, with the physical (non-virtual) type bit clear.
        layer_long(&r, attempt == 2 ? UINT64_C(0x00ffffffffffffff) : primary);
        if (layer_transact(fd, service, 7, &r, &reply) || reply.data_size < 28) return 132;
        int32_t status;
        memcpy(&status, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(status));
        if (status) return 133;
        if (attempt == 2) {
            struct flat_binder_object object;
            memcpy(&object, (const void *)(uintptr_t)(reply.data.ptr.buffer + 4), sizeof(object));
            if (reply.offsets_size || object.hdr.type != BINDER_TYPE_BINDER ||
                object.binder || object.cookie) return 134;
        } else {
            uint32_t handle;
            if (surface_node(fd, &reply, 4, &handle) || !handle ||
                (attempt && handle != token)) return 135;
            token = handle;
        }
        if (binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 136;
    }
    for (int i = 0; i < 2; ++i)
        if (binder_write(fd, BC_RELEASE, &token, sizeof(token))) return 137;
    puts("surface-probe: stable primary token and absent unknown display");
    return 0;
}

static int layer_create(int fd, uint32_t connection, const char *name, uint32_t parent,
                        uint32_t *handle, int32_t *id) {
    struct layer_request r = {0};
    layer_interface(&r, "android.gui.ISurfaceComposerClient");
    r.size += encode_utf16(r.bytes + r.size, name);
    layer_word(&r, 0x80004);
    layer_binder(&r, parent);
    layer_word(&r, 1); // non-null metadata
    layer_word(&r, 0);
    struct binder_transaction_data reply = {0};
    if (layer_transact(fd, connection, 1, &r, &reply) || reply.data_size < 48) return -1;
    const unsigned char *bytes = (const void *)(uintptr_t)reply.data.ptr.buffer;
    uint32_t status;
    memcpy(&status, bytes, 4);
    if (status || surface_node(fd, &reply, 12, handle)) return -1;
    memcpy(id, bytes + 40, 4);
    return *id <= 0 || binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int layer_update(int fd, uint32_t root, uint32_t child, int32_t id) {
    struct layer_request r = {0};
    layer_interface(&r, "android.ui.ISurfaceComposer");
    layer_word(&r, 44); // FrameTimelineInfo size including its header
    layer_long(&r, UINT64_MAX);
    layer_word(&r, 0);
    layer_long(&r, 0);
    layer_word(&r, 0);
    layer_long(&r, UINT64_MAX);
    layer_long(&r, 0);
    layer_word(&r, 1);
    layer_binder(&r, child);
    layer_word(&r, id);
    layer_long(&r, 0x0010005b); // position, z, alpha, matrix, flags, crop
    layer_word(&r, 0x41400000); // 12.0
    layer_word(&r, 0x41a80000); // 21.0
    layer_word(&r, 7);
    layer_word(&r, UINT32_MAX);
    layer_word(&r, 0); // visible
    layer_word(&r, 1); // visibility mask
    const uint32_t matrix[4] = {0x3f800000, 0, 0, 0x3f800000};
    layer_raw(&r, matrix, sizeof(matrix));
    const uint32_t crop[4] = {0, 0, 100, 90};
    layer_raw(&r, crop, sizeof(crop));
    r.size += 20; // nullable relative/parent, RGB
    layer_word(&r, 0x3f000000); // alpha 0.5
    layer_word(&r, 0); // absent WindowInfo
    layer_word(&r, 20); // Region with its empty bounding rectangle
    layer_word(&r, 1);
    r.size += 16 + 12;
    layer_word(&r, 4); // HDR metadata
    layer_word(&r, 0);
    layer_word(&r, 20); // damage Region
    layer_word(&r, 1);
    r.size += 16 + 8 + 72; // API, sideband, transform, corner and blur
    layer_word(&r, 1); // metadata presence
    r.size += 4 + 24 + 4 + 48 + 4 + 80 + 4;
    layer_word(&r, 1);
    layer_word(&r, 16); // trusted thresholds size
    r.size += 12;
    layer_word(&r, 1);
    layer_binder(&r, 0);
    r.size += 16; // callback id, HDR ratios, caching
    r.size += 8; // displays and flags
    layer_binder(&r, root); // apply token
    r.size += 16; // focus, reporting, desired time
    layer_word(&r, 1); // auto timestamp
    r.size += 12; // uncache, listener presence and callbacks
    layer_long(&r, 1);
    r.size += 4; // merged IDs
    struct binder_transaction_data reply = {0};
    if (layer_transact(fd, root, 8, &r, &reply)) return -1;
    int32_t status = 0;
    if (reply.flags & TF_STATUS_CODE) {
        if (reply.data_size != sizeof(status)) return -1;
        memcpy(&status, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(status));
    }
    return status || binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t));
}

static int probe_layers(int fd, uintptr_t base, size_t arena, uint32_t connection) {
    uint32_t root = 0, parent = 0, child = 0;
    int32_t parent_id, child_id;
    if (lookup_service(fd, base, arena, "SurfaceFlinger", 1, &root) || !root) return 121;
    if (layer_create(fd, connection, "AetherSceneProbeParent", 0, &parent, &parent_id)) return 122;
    if (layer_create(fd, connection, "AetherSceneProbeChild", parent, &child, &child_id)) return 123;
    if (child == parent || child_id == parent_id) return 124;
    struct binder_transaction_data descriptor = {0};
    unsigned char expected[64] = {0};
    const size_t size = encode_utf16(expected, "android.Layer.LayerHandle");
    if (surface_call(fd, child, 0x5f4e5446, NULL, NULL, 0, &descriptor) ||
        descriptor.data_size != size ||
        memcmp((const void *)(uintptr_t)descriptor.data.ptr.buffer, expected, size) ||
        binder_write(fd, BC_FREE_BUFFER, &descriptor.data.ptr.buffer, sizeof(binder_uintptr_t))) return 129;
    if (layer_update(fd, root, child, child_id)) return 124;
    puts("surface-layers: created parent and child; geometry transaction accepted");
    fflush(stdout);
    int control = getchar();
    if (control == EOF) return 125;
    if (control == 'r') {
        struct binder_transaction_data reply = {0};
        int32_t status;
        if (surface_call(fd, connection, 0x5f504e47, NULL, NULL, 0, &reply) ||
            reply.data_size < sizeof(status)) return 127;
        memcpy(&status, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(status));
        if (status != -1 || binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer,
                                        sizeof(binder_uintptr_t))) return 128;
        puts("surface-layers: revoked connection denied");
    }
    if (binder_write(fd, BC_RELEASE, &child, sizeof(child)) ||
        binder_write(fd, BC_RELEASE, &parent, sizeof(parent))) return 126;
    puts("surface-layers: references released");
    return 0;
}

static int64_t clock_ns(clockid_t clock) {
    struct timespec ts;
    if (clock_gettime(clock, &ts)) return -1;
    return INT64_C(1000000000) * ts.tv_sec + ts.tv_nsec;
}

static int request_vsync(int fd) {
    unsigned char request = 1;
    struct iovec vector = {&request, sizeof(request)};
    struct msghdr message = {.msg_iov = &vector, .msg_iovlen = 1};
    return sendmsg(fd, &message, MSG_DONTWAIT | MSG_NOSIGNAL) == 1 ? 0 : -1;
}

static int receive_vsync(int fd, uint64_t pulse[3]) {
    size_t read = 0;
    while (read < 24) {
        struct pollfd entry = {fd, POLLIN, 0};
        if (poll(&entry, 1, 1000) != 1) return -1;
        ssize_t count = recv(fd, (char *)pulse + read, 24 - read, MSG_DONTWAIT);
        if (count <= 0) return -1;
        read += (size_t)count;
    }
    return 0;
}

static int probe_vsync(int fd[2]) {
    const int hz = prctl(0x41454452, 0UL, 0UL, 0UL, 0UL);
    if (hz != 60) return 109;
    for (int i = 0; i < 2; ++i) {
        fd[i] = prctl(0x41454456, 0UL, 0UL, 0UL, 0UL);
        if (fd[i] < 0) return 110;
    }
    struct pollfd idle[] = {{fd[0], POLLIN, 0}, {fd[1], POLLIN, 0}};
    const int64_t cpu = clock_ns(CLOCK_THREAD_CPUTIME_ID);
    if (poll(idle, 2, 200) != 0) return 111;
    printf("surface-vsync: idle quiet thread_cpu_ns=%lld\n",
        (long long)(clock_ns(CLOCK_THREAD_CPUTIME_ID) - cpu));
    uint64_t previous[2] = {0};
    for (int i = 0; i < 5; ++i) {
        const int64_t requested = clock_ns(CLOCK_MONOTONIC);
        if (request_vsync(fd[0]) || request_vsync(fd[1])) return 112;
        uint64_t pulse[2][3];
        for (int peer = 0; peer < 2; ++peer) {
            if (receive_vsync(fd[peer], pulse[peer])) return 113;
            const uint64_t *p = pulse[peer];
            const uint64_t interval = p[2] - p[0];
            if (p[0] < (uint64_t)requested || p[0] > (uint64_t)clock_ns(CLOCK_MONOTONIC) ||
                p[1] <= previous[peer] || (interval != 16666666 && interval != 16666667) ||
                p[0] != (p[1] * UINT64_C(1000000000) + 59) / 60) return 114;
            previous[peer] = p[1];
        }
        printf("surface-vsync: interval=%llu request_latency_ns=%lld app_vs_compositor_ns=%lld\n",
            (unsigned long long)(pulse[0][2] - pulse[0][0]),
            (long long)(clock_ns(CLOCK_MONOTONIC) - requested),
            (long long)pulse[0][0] - (long long)pulse[1][0]);
    }
    int canceled = prctl(0x41454456, 0UL, 0UL, 0UL, 0UL);
    if (canceled < 0 || request_vsync(canceled) || close(canceled)) return 115;
    if (poll(idle, 2, 100) != 0) return 116;
    puts("surface-vsync: one-shot ordering concurrency cancel idle ok");
    return 0;
}

static int surface_probe(const char *mode) {
    static const char composer[] = "android.gui.ISurfaceComposer";
    static const char connection_name[] = "android.gui.ISurfaceComposerClient";
    static const char publisher_name[] = "android.gui.IWindowInfosPublisher";
    static const char listener_name[] = "android.gui.IWindowInfosListener";
    int fd = check_open();
    size_t size = 2 * (size_t)sysconf(_SC_PAGESIZE);
    if (fd < 0) return 91;
    void *area = mmap(NULL, size, PROT_READ, MAP_PRIVATE | MAP_NORESERVE, fd, 0);
    if (area == MAP_FAILED) return 92;
    uint32_t service = 0;
    for (int attempt = 0; attempt < 100 && service == 0; ++attempt) {
        if (lookup_service(fd, (uintptr_t)area, size, "SurfaceFlingerAIDL", 1, &service) != 0) usleep(10000);
    }
    struct binder_transaction_data reply = {0};
    uint32_t connection = 0;
    if (service == 0) return 93;
    if (surface_call(fd, service, 3, composer, NULL, 0, &reply)) return 94;
    int32_t status;
    if (reply.data_size < sizeof(status)) return 95;
    memcpy(&status, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(status));
    if (strcmp(mode, "surface-denied") == 0) {
        if (status != -1) return 96;
        if (prctl(0x41454456, 0UL, 0UL, 0UL, 0UL) != -1 || errno != EACCES) return 117;
        puts("surface-probe: shell connection denied");
        return 0;
    }
    if (status != 0 || surface_node(fd, &reply, 4, &connection) ||
        binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 95;
    if (surface_call(fd, connection, 0x5f4e5446, NULL, NULL, 0, &reply)) return 97;
    unsigned char expected[128] = {0};
    size_t bytes = encode_utf16(expected, connection_name);
    if (reply.data_size != bytes || memcmp((const void *)(uintptr_t)reply.data.ptr.buffer, expected, bytes) ||
        binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 98;
    puts("surface-probe: connection is android.gui.ISurfaceComposerClient");
    if (strcmp(mode, "surface-connection") == 0) return 0;
    if (strcmp(mode, "surface-layers") == 0) {
        int result = probe_display_token(fd, service, composer);
        return result ? result : probe_layers(fd, (uintptr_t)area, size, connection);
    }
    int vsync[2];
    const int timing = probe_vsync(vsync);
    if (timing) return timing;

    if (surface_call(fd, service, 65, composer, NULL, 1, &reply)) return 99;
    uint32_t publisher = 0;
    int64_t listener_id;
    if (surface_node(fd, &reply, 20, &publisher)) return 100;
    memcpy(&listener_id, (const void *)(uintptr_t)(reply.data.ptr.buffer + 12), sizeof(listener_id));
    if (listener_id < 0 || binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t)) ||
        binder_write(fd, BC_ENTER_LOOPER, NULL, 0)) return 101;
    for (int display = 1; display >= 0; --display) {
        struct binder_transaction_data update = {0};
        if (binder_read(fd, BR_TRANSACTION, &update) || update.code != 1 || update.target.ptr != 0x70) return 102;
        unsigned char prefix[160] = {0};
        const uint32_t header[3] = {0x80000000, UINT32_MAX, 0x53595354};
        memcpy(prefix, header, sizeof(header));
        // Strict mode can vary in the sender. WorkSource, header and descriptor must agree.
        size_t offset = sizeof(header) + encode_utf16(prefix + sizeof(header), listener_name);
        const unsigned char *body = (const void *)(uintptr_t)update.data.ptr.buffer;
        if (update.data_size < offset + 28 || memcmp(body + 4, prefix + 4, offset - 4)) return 103;
        int32_t fields[6];
        memcpy(fields, body + offset, sizeof(fields));
        if (fields[0] != 1 || fields[1] != 0 || fields[2] != display) return 104;
        if (display && (fields[3] != 0 || fields[4] != 1080 || fields[5] != 2400)) return 105;
        int64_t ack[] = {0, listener_id};
        memcpy(&ack[0], body + offset + 12 + 36 * display, sizeof(ack[0]));
        if (binder_write(fd, BC_FREE_BUFFER, &update.data.ptr.buffer, sizeof(binder_uintptr_t)) ||
            surface_call(fd, publisher, 1, publisher_name, ack, 0, NULL)) return 106;
        puts(display ? "surface-probe: actual display 0 at 1080x2400; no windows"
                     : "surface-probe: revoked display removed");
        fflush(stdout);
    }
    if (surface_call(fd, service, 66, composer, NULL, 1, &reply) || reply.data_size != 4) return 107;
    memcpy(&status, (const void *)(uintptr_t)reply.data.ptr.buffer, sizeof(status));
    if (status != 0 || binder_write(fd, BC_FREE_BUFFER, &reply.data.ptr.buffer, sizeof(binder_uintptr_t))) return 108;
    puts("surface-probe: listener removed");
    for (int i = 0; i < 2; ++i) {
        struct pollfd entry = {vsync[i], POLLIN, 0};
        char byte;
        if (poll(&entry, 1, 1000) != 1 || recv(vsync[i], &byte, 1, MSG_DONTWAIT) != 0 ||
            close(vsync[i])) return 118;
    }
    puts("surface-vsync: both subscriptions revoked");
    return 0;
}
#endif

int main(int argc, char **argv) {
#ifdef AETHER_SURFACE_PROBE
    if (argc == 2 && strncmp(argv[1], "surface-", 8) == 0) return surface_probe(argv[1]);
#endif
    if (argc == 2 && strcmp(argv[1], "wide-server") == 0) return wide_parcel(1);
    if (argc == 2 && strcmp(argv[1], "wide-client") == 0) return wide_parcel(0);
    if (argc == 2 && strcmp(argv[1], "readiness") == 0) return readiness_fixture();
    if ((argc == 2 || argc == 3) && strncmp(argv[1], "file-", 5) == 0)
        return binder_file_fixture(argv[1], argc == 3 ? atoi(argv[2]) : -1);
    if (argc == 2 && strncmp(argv[1], "service-", 8) == 0) return registered_service(argv[1]);
    if (argc == 2 && strcmp(argv[1], "callback-server") == 0) return callback_fixture(1);
    if (argc == 2 && strcmp(argv[1], "callback-client") == 0) return callback_fixture(0);
    if (argc == 2 && strcmp(argv[1], "oneway-server") == 0) return oneway_fixture(1);
    if (argc == 2 && strcmp(argv[1], "oneway-client") == 0) return oneway_fixture(0);
    if (argc == 2 && strncmp(argv[1], "transfer-", 9) == 0) return transfer_fixture(argv[1]);
    if (argc == 2 && strcmp(argv[1], "manager-threads") == 0) return manager_threads();
    if (argc == 2 && strcmp(argv[1], "manager-lookup") == 0) return manager_lookup();
    if (argc == 2 && strcmp(argv[1], "manager-ping") == 0) return manager_ping();
    if (argc == 2 && strcmp(argv[1], "parcel-hold") == 0) return parcel_fixture(1, 0, 1);
    if (argc == 2 && strcmp(argv[1], "parcel-death-a") == 0) return parcel_fixture(0, 21, 1);
    if (argc == 2 && strcmp(argv[1], "parcel-death-b") == 0) return parcel_fixture(0, 32, 1);
    if (argc == 2 && strcmp(argv[1], "parcel-server") == 0) return parcel_fixture(1, 0, 0);
    if (argc == 2 && strcmp(argv[1], "parcel-client-a") == 0) return parcel_fixture(0, 21, 0);
    if (argc == 2 && strcmp(argv[1], "parcel-client-b") == 0) return parcel_fixture(0, 32, 0);
    if (argc == 2 && strcmp(argv[1], "events") == 0) return check_events();
    if (argc == 2 && strcmp(argv[1], "armed") == 0) {
        puts("binder-uapi: context=waiting");
        fflush(stdout);
        char command;
        if (read(STDIN_FILENO, &command, 1) != 1) return 39;
        return check_context("allow");
    }
    if (argc == 2) return check_context(argv[1]);
    if (argc != 1) return 27;
    int fd = check_open();
    if (fd < 0) return 1;
    if (ioctl(fd, BINDER_VERSION, (void *)0) != -1 || errno != EINVAL) return 2;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, (void *)0) != -1 || errno != EINVAL) return 3;
    unsigned int max_threads = 3;
    if (ioctl(fd, BINDER_SET_MAX_THREADS, &max_threads) != 0) return 4;
    int looper = check_looper(fd);
    if (looper != 0) return looper;
    int mapping = check_mapping(fd);
    if (mapping != 0) return mapping;
    if (close(fd) != 0) return 5;
    struct binder_version version = {0};
    if (ioctl(fd, BINDER_VERSION, &version) != -1 || errno != EBADF) return 6;
    fd = check_open();
    if (fd < 0 || close(fd) != 0) return 7;
    printf("binder-uapi: protocol=%d flags=ok pointers=EINVAL closed=EBADF reopen=ok looper=ok partial=4 stream-fault=EFAULT receiver=protected duplicate=EBUSY\n",
           BINDER_CURRENT_PROTOCOL_VERSION);
    return 0;
}
