// Native capability experiment only. No global surface, window or presentation.
#import <Foundation/Foundation.h>
#import <IOSurface/IOSurface.h>
#import <Metal/Metal.h>
#import <mach/mach.h>
#import <sys/mman.h>
#import <fcntl.h>
#import <unistd.h>
#import <spawn.h>
#import <sys/wait.h>
#import <sys/stat.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr, "line %d: %s\n", __LINE__, #expr); return 1; } } while (0)

static int verify(id<MTLDevice> device, id<MTLTexture> texture) {
    const NSUInteger width = texture.width, height = texture.height;
    // Explicit GPU readback for this test alone. No copy in the producer.
    const NSUInteger pitch = (width * 4 + 255) & ~(NSUInteger)255;
    id<MTLBuffer> output = [device newBufferWithLength:pitch * height options:MTLResourceStorageModeShared];
    CHECK(output);
    id<MTLCommandQueue> queue = [device newCommandQueue];
    id<MTLCommandBuffer> command = [queue commandBuffer];
    id<MTLBlitCommandEncoder> blit = [command blitCommandEncoder];
    CHECK(blit);
    [blit copyFromTexture:texture sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0,0,0)
               sourceSize:MTLSizeMake(width,height,1) toBuffer:output destinationOffset:0
         destinationBytesPerRow:pitch destinationBytesPerImage:pitch * height];
    [blit endEncoding];
    [command commit];
    [command waitUntilCompleted];
    CHECK(command.status == MTLCommandBufferStatusCompleted);
    const uint32_t *readback = output.contents;
    CHECK(readback[0] == 0x12345678 && readback[(height - 1) * pitch / 4 + width - 1] == 0x90abcdef);
    puts("metal=shared texture readback=ok");
    return 0;
}

static int sharedMemory(id<MTLDevice> device, size_t width, size_t height, char *program) {
    const MTLPixelFormat format = MTLPixelFormatRGBA8Unorm;
    const size_t alignment = [device minimumLinearTextureAlignmentForPixelFormat:format];
    CHECK(alignment);
    const size_t row = ((width * 4 + alignment - 1) / alignment) * alignment;
    const size_t page = getpagesize();
    const size_t length = ((row * height + page - 1) / page) * page;
    if (program) {
        char name[32];
        snprintf(name, sizeof(name), "/aether.%08x%08x", arc4random(), arc4random());
        int fd = shm_open(name, O_RDWR | O_CREAT | O_EXCL, 0600);
        CHECK(fd >= 0);
        int reader = shm_open(name, O_RDONLY, 0);
        CHECK(!shm_unlink(name));
        CHECK(reader >= 0 && !ftruncate(fd, length));
        uint32_t *producer = mmap(NULL, length, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        CHECK(producer != MAP_FAILED);
        close(fd);
        producer[0] = 0x12345678;
        producer[(height - 1) * row / 4 + width - 1] = 0x90abcdef;
        CHECK(!munmap(producer, length));
        posix_spawn_file_actions_t actions;
        posix_spawnattr_t attr;
        CHECK(!posix_spawn_file_actions_init(&actions));
        CHECK(!posix_spawn_file_actions_adddup2(&actions, reader, 3));
        CHECK(!posix_spawn_file_actions_addinherit_np(&actions, STDOUT_FILENO));
        CHECK(!posix_spawn_file_actions_addinherit_np(&actions, STDERR_FILENO));
        CHECK(!posix_spawnattr_init(&attr));
        CHECK(!posix_spawnattr_setflags(&attr, POSIX_SPAWN_CLOEXEC_DEFAULT));
        char *args[] = {program, "consume", NULL};
        char *env[] = {NULL};
        pid_t pid;
        fflush(stdout);
        CHECK(!posix_spawn(&pid, program, &actions, &attr, args, env));
        close(reader);
        posix_spawn_file_actions_destroy(&actions);
        posix_spawnattr_destroy(&attr);
        int status;
        CHECK(waitpid(pid, &status, 0) == pid);
        CHECK(WIFEXITED(status) && WEXITSTATUS(status) == 0);
        return 0;
    }
    int reader = 3;
    struct stat st;
    CHECK(!fstat(reader, &st) && st.st_size == (off_t)length);
    CHECK((fcntl(reader, F_GETFL) & O_ACCMODE) == O_RDONLY);
    CHECK(mmap(NULL, length, PROT_READ | PROT_WRITE, MAP_SHARED, reader, 0) == MAP_FAILED);
    void *view = mmap(NULL, length, PROT_READ, MAP_SHARED, reader, 0);
    CHECK(view != MAP_FAILED);
    close(reader);
    id<MTLBuffer> memory = [device newBufferWithBytesNoCopy:view length:length
        options:MTLResourceStorageModeShared deallocator:^(void *p, NSUInteger n) { munmap(p, n); }];
    CHECK(memory && memory.contents == view);
    MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:format
        width:width height:height mipmapped:NO];
    desc.storageMode = MTLStorageModeShared;
    desc.usage = MTLTextureUsageShaderRead;
    id<MTLTexture> texture = [memory newTextureWithDescriptor:desc offset:0 bytesPerRow:row];
    CHECK(texture && texture.buffer == memory);
    printf("shm stride=%zu alignment=%zu allocation=%zu reader=readonly\n", row / 4, alignment, length);
    return verify(device, texture);
}

int main(int argc, char **argv) {
    @autoreleasepool {
        const size_t width = 67, height = 13;
        if (argc == 2 && strcmp(argv[1], "consume") == 0) {
            return sharedMemory(MTLCreateSystemDefaultDevice(), width, height, NULL);
        }
        CHECK(argc == 1);
        const size_t row = IOSurfaceAlignProperty(kIOSurfaceBytesPerRow, width * 4);
        NSDictionary *properties = @{
            (__bridge NSString *)kIOSurfaceWidth: @(width),
            (__bridge NSString *)kIOSurfaceHeight: @(height),
            (__bridge NSString *)kIOSurfaceBytesPerElement: @4,
            (__bridge NSString *)kIOSurfaceBytesPerRow: @(row),
            (__bridge NSString *)kIOSurfacePixelFormat: @((uint32_t)'RGBA')
        };
        IOSurfaceRef owner = IOSurfaceCreate((__bridge CFDictionaryRef)properties);
        CHECK(owner && row >= width * 4 && IOSurfaceGetBytesPerRow(owner) == row);
        IOSurfaceID identity = IOSurfaceGetID(owner);
        CHECK(IOSurfaceLock(owner, 0, NULL) == KERN_SUCCESS);
        uint32_t *pixels = IOSurfaceGetBaseAddress(owner);
        CHECK(pixels);
        const size_t last = (height - 1) * row / 4 + width - 1;
        pixels[0] = 0x12345678;
        pixels[last] = 0x90abcdef;
        CHECK(IOSurfaceUnlock(owner, 0, NULL) == KERN_SUCCESS);

        // Only the send right keeps the surface alive between these two steps.
        mach_port_t port = IOSurfaceCreateMachPort(owner);
        CHECK(MACH_PORT_VALID(port));
        CFRelease(owner);
        IOSurfaceRef reader = IOSurfaceLookupFromMachPort(port);
        CHECK(mach_port_deallocate(mach_task_self(), port) == KERN_SUCCESS);
        CHECK(reader && IOSurfaceGetID(reader) == identity);
        CHECK(IOSurfaceLock(reader, kIOSurfaceLockReadOnly, NULL) == KERN_SUCCESS);
        const uint32_t *view = IOSurfaceGetBaseAddress(reader);
        CHECK(view && view[0] == 0x12345678 && view[last] == 0x90abcdef);
        CHECK(IOSurfaceUnlock(reader, kIOSurfaceLockReadOnly, NULL) == KERN_SUCCESS);
        printf("RGBA %zux%zu stride=%zu allocation=%zu id=stable cpu=ok\n",
               width, height, row / 4, IOSurfaceGetAllocSize(reader));

        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        CHECK(device);
        MTLTextureDescriptor *desc = [MTLTextureDescriptor
            texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
            width:width height:height mipmapped:NO];
        desc.storageMode = MTLStorageModeShared;
        desc.usage = MTLTextureUsageShaderRead;
        id<MTLTexture> texture = [device newTextureWithDescriptor:desc iosurface:reader plane:0];
        CHECK(texture && IOSurfaceGetID(texture.iosurface) == identity);
        CFRelease(reader);
        CHECK(!verify(device, texture));
        CHECK(!sharedMemory(device, width, height, argv[0]));
    }
    return 0;
}
