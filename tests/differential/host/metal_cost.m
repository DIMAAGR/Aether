// AET-221: what each step of opening the Metal core costs, in time and in
// memory, one step at a time in a new process. Opens no window.
// usage: metal_cost compose.metal STEPS, one letter per step (see main).
//
// Every line has the change that the step made. `foot` is what macOS charges
// to the process. `gfx` is the part of it that belongs to graphics and has no
// address in the process. It is already inside `foot`, never added to it.
#import <Foundation/Foundation.h>
#import <IOSurface/IOSurface.h>
#import <Metal/Metal.h>
#include <mach/mach.h>

enum { FRAMES = 3, RECORDS = 256 };
static int W = 1080, H = 2400; // or SIZE=600x1334
struct record { float box[4], from[4], inside[4], color[4], opaque, pad[3]; };
struct cost { int64_t foot, gfx, gfx_free, resident, virtual, metal; };
static id<MTLDevice> d;
static double now(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6; }
static struct cost cost(void) {
    task_vm_info_data_t v = {0};
    mach_msg_type_number_t n = TASK_VM_INFO_COUNT;
    if (task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&v, &n)) exit(1);
    return (struct cost){v.phys_footprint, v.ledger_tag_graphics_footprint, v.ledger_tag_graphics_nofootprint,
        v.resident_size, v.virtual_size, d ? (int64_t)d.currentAllocatedSize : 0};
}
static id surface(int w, int h, int fill) {
    IOSurfaceRef s = IOSurfaceCreate((__bridge CFDictionaryRef)@{(id)kIOSurfaceWidth: @(w), (id)kIOSurfaceHeight: @(h),
        (id)kIOSurfaceBytesPerElement: @4, (id)kIOSurfaceBytesPerRow: @((w * 4 + 63) & ~63), (id)kIOSurfacePixelFormat: @((int)'BGRA')});
    if (fill) {
        IOSurfaceLock(s, 0, NULL);
        memset(IOSurfaceGetBaseAddress(s), fill, IOSurfaceGetAllocSize(s));
        IOSurfaceUnlock(s, 0, NULL);
    }
    return CFBridgingRelease(s);
}
static id<MTLTexture> import(id s, MTLTextureUsage usage) {
    IOSurfaceRef r = (__bridge IOSurfaceRef)s;
    MTLTextureDescriptor *t = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
        width:IOSurfaceGetWidth(r) height:IOSurfaceGetHeight(r) mipmapped:NO];
    t.usage = usage, t.storageMode = MTLStorageModeShared;
    return [d newTextureWithDescriptor:t iosurface:r plane:0];
}

// What one app has of its own. Device, library and pipelines serve them all.
static struct app {
    id<MTL4CommandQueue> q;
    id<MTL4CommandAllocator> al[FRAMES];
    id<MTL4CommandBuffer> cb[FRAMES];
    id<MTL4ArgumentTable> at[FRAMES];
    id<MTLBuffer> records[FRAMES];
    id<MTLResidencySet> set;
    id<MTLSharedEvent> done;
    id sources[2], targets[2];
    id<MTLTexture> source[2], target[2];
    uint64_t frame;
} apps[8];
static int app, last_app;
#define q apps[app].q
#define al apps[app].al
#define cb apps[app].cb
#define at apps[app].at
#define records apps[app].records
#define set apps[app].set
#define done apps[app].done
#define sources apps[app].sources
#define targets apps[app].targets
#define source apps[app].source
#define target apps[app].target
#define frame apps[app].frame

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    if (getenv("SIZE") && sscanf(getenv("SIZE"), "%dx%d", &W, &H) != 2) return 2;
    static id<MTLCommandQueue> cq;
    static id<MTLLibrary> library;
    static id<MTLRenderPipelineState> pipe[2];
    static id<MTL4RenderCommandEncoder> unused;
    static id<MTLComputePipelineState> kernel;
    (void)unused;
    NSError *e = nil;
    const double began = now();
    struct cost before = cost(), first = before;
    printf("%-26s %8s | %8s %8s %8s %8s %9s %8s\n", "step", "ms", "foot", "gfx", "gfx_free", "resident", "virtual", "metal");
#define KB(x) ((double)(x) / 1024)
    for (const char *step = argv[2]; *step; ++step) @autoreleasepool {
        const char *name = "?";
        double start = now();
        switch (*step) {
        case 'd': name = "device", d = MTLCreateSystemDefaultDevice(); break;
        case 'q': name = "queue (Metal 4)", q = [d newMTL4CommandQueue]; break;
        case 'Q': name = "another queue (Metal 4)", q = [d newMTL4CommandQueue]; if (set) [q addResidencySet:set]; break;
        case 'c': name = "queue (classic)", cq = [d newCommandQueue]; break;
        case 'a': name = "3 command allocators"; for (int i = 0; i < FRAMES; ++i) al[i] = [d newCommandAllocator]; break;
        case 'b': name = "3 command buffers"; for (int i = 0; i < FRAMES; ++i) cb[i] = [d newCommandBuffer]; break;
        case 'g': {
            name = "3 argument tables";
            MTL4ArgumentTableDescriptor *t = [MTL4ArgumentTableDescriptor new];
            t.maxBufferBindCount = t.maxTextureBindCount = 1;
            for (int i = 0; i < FRAMES; ++i) at[i] = [d newArgumentTableWithDescriptor:t error:&e];
            break;
        }
        case 'r':
            name = "3 record buffers";
            for (int i = 0; i < FRAMES; ++i)
                records[i] = [d newBufferWithLength:RECORDS * sizeof(struct record) options:MTLResourceStorageModeShared | MTLResourceCPUCacheModeWriteCombined];
            break;
        case 'R':
            name = "residency set";
            set = [d newResidencySetWithDescriptor:[MTLResidencySetDescriptor new] error:&e];
            for (int i = 0; i < FRAMES; ++i) [set addAllocation:records[i]];
            [set commit], [q addResidencySet:set];
            break;
        case 'e': name = "shared event", done = [d newSharedEvent]; break;
        case 'l':
            name = "library from text";
            library = [d newLibraryWithSource:[NSString stringWithContentsOfFile:@(argv[1]) encoding:NSUTF8StringEncoding error:&e] options:nil error:&e];
            break;
        case 'f': case 'p': {
            name = *step == 'f' ? "pipeline for colours" : "pipeline for pictures";
            MTLRenderPipelineDescriptor *p = [MTLRenderPipelineDescriptor new];
            p.vertexFunction = [library newFunctionWithName:@"corner"];
            p.fragmentFunction = [library newFunctionWithName:*step == 'f' ? @"fill" : @"paint"];
            MTLRenderPipelineColorAttachmentDescriptor *c = p.colorAttachments[0];
            c.pixelFormat = MTLPixelFormatBGRA8Unorm, c.blendingEnabled = YES;
            c.sourceRGBBlendFactor = c.sourceAlphaBlendFactor = MTLBlendFactorOne;
            c.destinationRGBBlendFactor = c.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
            pipe[*step == 'p'] = [d newRenderPipelineStateWithDescriptor:p error:&e];
            break;
        }
        case 's': name = "2 pictures of apps"; for (int i = 0; i < 2; ++i) sources[i] = surface(W, H, 0x40 + i); break;
        case 'S': name = "import the pictures"; for (int i = 0; i < 2; ++i) source[i] = import(sources[i], MTLTextureUsageShaderRead); break;
        case 't': name = "2 canvases"; for (int i = 0; i < 2; ++i) targets[i] = surface(W, H, 0); break;
        case 'T': name = "import the canvases"; for (int i = 0; i < 2; ++i) target[i] = import(targets[i], MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead | (kernel ? MTLTextureUsageShaderWrite : 0)); break;
        case 'D': case 'E': case 'O': {
            // E encodes and never sends. O sends a frame with no draw.
            name = *step == 'D' ? "frame" : *step == 'E' ? "encode only" : "empty frame";
            int i = frame % FRAMES;
            [al[i] reset], [cb[i] beginCommandBufferWithAllocator:al[i]];
            if (*step != 'O') {
                MTL4RenderPassDescriptor *pass = [MTL4RenderPassDescriptor new];
                pass.colorAttachments[0].texture = target[frame % 2];
                pass.colorAttachments[0].loadAction = MTLLoadActionClear, pass.colorAttachments[0].storeAction = MTLStoreActionStore;
                id<MTL4RenderCommandEncoder> en = [cb[i] renderCommandEncoderWithDescriptor:pass];
                [en setRenderPipelineState:pipe[1]], [en setArgumentTable:at[i] atStages:MTLRenderStageVertex | MTLRenderStageFragment];
                for (int k = 0; k < 2; ++k) {
                    ((struct record *)records[i].contents)[k] = (struct record){{0, 0, 1, 1}, {0, 0, 1, 1}, {0, 0, 1, 1}, {.5, .5, .5, .5}, 0, {0}};
                    [at[i] setAddress:records[i].gpuAddress + k * sizeof(struct record) atIndex:0], [at[i] setTexture:source[k].gpuResourceID atIndex:0];
                    [en drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4];
                }
                [en endEncoding];
            }
            [cb[i] endCommandBuffer];
            if (*step == 'E') break;
            [q commit:&cb[i] count:1], [q signalEvent:done value:++frame];
            if (![done waitUntilSignaledValue:frame timeoutMS:5000]) { puts("the GPU did not end"); return 1; }
            break;
        }
        case 'C': {
            name = "frame (classic)";
            id<MTLCommandBuffer> b = [cq commandBuffer];
            MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor new];
            pass.colorAttachments[0].texture = target[frame % 2];
            pass.colorAttachments[0].loadAction = MTLLoadActionClear, pass.colorAttachments[0].storeAction = MTLStoreActionStore;
            id<MTLRenderCommandEncoder> en = [b renderCommandEncoderWithDescriptor:pass];
            [en setRenderPipelineState:pipe[1]];
            for (int k = 0; k < 2; ++k) {
                struct record r = {{0, 0, 1, 1}, {0, 0, 1, 1}, {0, 0, 1, 1}, {.5, .5, .5, .5}, 0, {0}};
                [en setVertexBytes:&r length:sizeof(r) atIndex:0], [en setFragmentBytes:&r length:sizeof(r) atIndex:0];
                [en setFragmentTexture:source[k] atIndex:0];
                [en drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4];
            }
            [en endEncoding], [b commit], [b waitUntilCompleted];
            ++frame;
            break;
        }
        case 'k': {
            name = "pipeline for compute";
            id<MTLLibrary> l = [d newLibraryWithSource:@"#include <metal_stdlib>\nusing namespace metal;\n"
                "kernel void mix2(uint2 at [[thread_position_in_grid]], texture2d<float> a [[texture(0)]], texture2d<float> b [[texture(1)]],"
                "texture2d<float, access::write> to [[texture(2)]]) { float4 x = a.read(at) * .5, y = b.read(at) * .5; to.write(y + x * (1 - y.a), at); }"
                options:nil error:&e];
            kernel = [d newComputePipelineStateWithFunction:[l newFunctionWithName:@"mix2"] error:&e];
            break;
        }
        case 'K': {
            name = "compute (classic)";
            id<MTLCommandBuffer> b = [cq commandBuffer];
            id<MTLComputeCommandEncoder> en = [b computeCommandEncoder];
            [en setComputePipelineState:kernel];
            [en setTexture:source[0] atIndex:0], [en setTexture:source[1] atIndex:1], [en setTexture:target[frame % 2] atIndex:2];
            [en dispatchThreads:MTLSizeMake(W, H, 1) threadsPerThreadgroup:MTLSizeMake(32, 8, 1)];
            [en endEncoding], [b commit], [b waitUntilCompleted];
            ++frame;
            break;
        }
        case 'B': {
            name = "blit (classic)";
            id<MTLCommandBuffer> b = [cq commandBuffer];
            id<MTLBlitCommandEncoder> en = [b blitCommandEncoder];
            [en copyFromTexture:source[0] toTexture:target[frame % 2]];
            [en endEncoding], [b commit], [b waitUntilCompleted];
            ++frame;
            break;
        }
        case 'n': if (last_app == 7) return 2; app = ++last_app; continue; // one more app
        case 'N': app = (app + 1) % (last_app + 1); continue;             // the next one draws
        case 'w': usleep(16000); continue;
        case 'z': name = "2 s of rest"; usleep(2000000); start = now(); break;
        // Letting go, in any order.
        case '1': name = "- allocators, buffers"; for (int i = 0; i < FRAMES; ++i) al[i] = nil, cb[i] = nil; break;
        case '2': name = "- tables, records"; for (int i = 0; i < FRAMES; ++i) at[i] = nil, records[i] = nil; if (set) [q removeResidencySet:set]; set = nil; break;
        case '3': name = "- pipelines, library"; pipe[0] = pipe[1] = nil; library = nil; break;
        case '4': name = "- canvases"; for (int i = 0; i < 2; ++i) target[i] = nil, targets[i] = nil; break;
        case '5': name = "- pictures"; for (int i = 0; i < 2; ++i) source[i] = nil, sources[i] = nil; break;
        case '6': name = "- queue, event"; q = nil, cq = nil, done = nil; break;
        case '7': name = "- device"; d = nil; break;
        default: return 2;
        }
        double took = now() - start;
        if (e) { puts(e.localizedDescription.UTF8String); return 1; }
        struct cost c = cost();
        printf("%-26s %8.2f | %8.0f %8.0f %8.0f %8.0f %9.0f %8.0f\n", name, took, KB(c.foot - before.foot), KB(c.gfx - before.gfx),
            KB(c.gfx_free - before.gfx_free), KB(c.resident - before.resident), KB(c.virtual - before.virtual), KB(c.metal - before.metal));
        before = c;
    }
    struct cost c = cost();
    printf("%-26s %8.2f | %8.0f %8.0f %8.0f %8.0f %9.0f %8.0f\n", "all", now() - began, KB(c.foot - first.foot), KB(c.gfx - first.gfx),
        KB(c.gfx_free - first.gfx_free), KB(c.resident - first.resident), KB(c.virtual - first.virtual), KB(c.metal - first.metal));
    if (getenv("HOLD")) { printf("pid %d\n", getpid()), fflush(stdout); pause(); }
    return 0;
}
