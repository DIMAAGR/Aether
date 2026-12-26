// AET-221: the scenes of the Zephyr core's own bench, in Metal written by hand
// (the floor) and in OpenGL ES over ANGLE (what the app path uses today).
//   layers_bench metal <compose.metal> <frames> <picture>
//   layers_bench private ...    the same, textures only the GPU can reach
//   layers_bench angle <gles_angle directory> <frames> <picture>
#import <Metal/Metal.h>
#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

enum { W = 1080, H = 2400, WARM = 30, MOST = 64 };
#define CHECK(x) do { if (!(x)) { fprintf(stderr, "failed: %s, line %d\n", #x, __LINE__); exit(1); } } while (0)
struct rect { float x, y, w, h, alpha; int picture; }; // picture 0 page, 1 shade, 2 tile
static double now(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e3; }
static int order(const void *a, const void *b) { double x = *(double *)a, y = *(double *)b; return (x > y) - (x < y); }
static void report(const char *who, const char *scene, double *cpu, double *all, int n) {
    qsort(cpu, n, sizeof *cpu, order), qsort(all, n, sizeof *all, order);
    printf("{\"who\":\"%s\",\"scene\":\"%s\",\"n\":%d,\"cpu_p50\":%.1f,\"cpu_p95\":%.1f,\"all_p50\":%.1f,\"all_p95\":%.1f}\n",
        who, scene, n, cpu[n / 2], cpu[n * 95 / 100], all[n / 2], all[n * 95 / 100]);
}
static int scene(int which, struct rect *out) {
    if (which == 0) {
        out[0] = (struct rect){0, 0, W, H, 1, 0};
        out[1] = (struct rect){0, 0, W, H, 1, 1};
        out[2] = (struct rect){0, 2300, W, 100, 0.5f, 2};
        return 3;
    }
    for (int i = 0; i < 64; ++i) out[i] = (struct rect){i % 8 * 90, i / 8 * 260, 400, 500, 0.5f, 2};
    return 64;
}
static const char *const names[] = {"app", "layers64"};
static const int sides[3][2] = {{W, H}, {W, H}, {512, 512}};
static unsigned char *texels(int picture) {
    int w = sides[picture][0], h = sides[picture][1];
    unsigned char *p = malloc(w * h * 4);
    for (int y = 0; y < h; ++y) for (int x = 0; x < w; ++x) {
        unsigned char *t = p + (y * w + x) * 4;
        int a = picture == 1 ? (y < 1200 ? 0 : 128) : 255;
        t[0] = (x & 127) * a / 255, t[1] = (y & 127) * a / 255, t[2] = 64 * a / 255, t[3] = a;
    }
    return p;
}
static void dump(const char *path, int which, const void *pixels) {
    char name[1024];
    snprintf(name, sizeof name, "%s.%s", path, names[which]);
    FILE *f = fopen(name, "wb");
    CHECK(f && fwrite(pixels, 4, W * H, f) == W * H && !fclose(f));
}

static void copy(id<MTLCommandQueue> q, id<MTLTexture> from, id<MTLTexture> to) {
    id<MTLCommandBuffer> c = [q commandBuffer];
    id<MTLBlitCommandEncoder> e = [c blitCommandEncoder];
    [e copyFromTexture:from toTexture:to], [e endEncoding], [c commit], [c waitUntilCompleted];
}
struct record { float box[4], from[4], inside[4], color[4], opaque, end[3]; };
static void metal(int private, const char *source, int frames, const char *path) {
    id<MTLDevice> d = MTLCreateSystemDefaultDevice();
    NSError *e = nil;
    id<MTLLibrary> l = [d newLibraryWithSource:[NSString stringWithContentsOfFile:@(source) encoding:NSUTF8StringEncoding error:nil] options:nil error:&e];
    CHECK(l);
    MTLRenderPipelineDescriptor *pd = [MTLRenderPipelineDescriptor new];
    pd.vertexFunction = [l newFunctionWithName:@"corner"], pd.fragmentFunction = [l newFunctionWithName:@"paint"];
    MTLRenderPipelineColorAttachmentDescriptor *c = pd.colorAttachments[0];
    c.pixelFormat = MTLPixelFormatBGRA8Unorm, c.blendingEnabled = YES;
    c.sourceRGBBlendFactor = c.sourceAlphaBlendFactor = MTLBlendFactorOne;
    c.destinationRGBBlendFactor = c.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
    id<MTLRenderPipelineState> p = [d newRenderPipelineStateWithDescriptor:pd error:&e];
    CHECK(p);
    id<MTLResidencySet> rs = [d newResidencySetWithDescriptor:[MTLResidencySetDescriptor new] error:&e];
    id<MTLTexture> t[4];
    for (int i = 0; i < 4; ++i) {
        int w = i == 3 ? W : sides[i][0], h = i == 3 ? H : sides[i][1];
        MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:w height:h mipmapped:NO];
        td.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead, td.storageMode = MTLStorageModeShared;
        t[i] = [d newTextureWithDescriptor:td];
        if (i < 3) {
            unsigned char *px = texels(i);
            [t[i] replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:px bytesPerRow:w * 4];
            free(px);
        }
    }
    id<MTLCommandQueue> copies = [d newCommandQueue];
    id<MTLTexture> seen = t[3];
    for (int i = 0; private && i < 4; ++i) {
        MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:t[i].width height:t[i].height mipmapped:NO];
        td.usage = t[i].usage, td.storageMode = MTLStorageModePrivate;
        id<MTLTexture> to = [d newTextureWithDescriptor:td];
        copy(copies, t[i], to), t[i] = to;
    }
    for (int i = 0; i < 4; ++i) [rs addAllocation:t[i]];
    id<MTLBuffer> b = [d newBufferWithLength:MOST * sizeof(struct record) options:MTLResourceStorageModeShared | MTLResourceCPUCacheModeWriteCombined];
    [rs addAllocation:b], [rs commit];
    id<MTL4CommandQueue> q = [d newMTL4CommandQueue];
    [q addResidencySet:rs];
    id<MTL4CommandAllocator> al = [d newCommandAllocator];
    id<MTL4CommandBuffer> cb = [d newCommandBuffer];
    MTL4ArgumentTableDescriptor *ad = [MTL4ArgumentTableDescriptor new];
    ad.maxBufferBindCount = 1, ad.maxTextureBindCount = 1;
    id<MTL4ArgumentTable> at = [d newArgumentTableWithDescriptor:ad error:&e];
    MTL4RenderPassDescriptor *r = [MTL4RenderPassDescriptor new];
    r.colorAttachments[0].texture = t[3], r.colorAttachments[0].loadAction = MTLLoadActionClear, r.colorAttachments[0].storeAction = MTLStoreActionStore;
    r.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0); // opaque by default in Metal 4
    id<MTLSharedEvent> ev = [d newSharedEvent];
    uint64_t tick = 0;
    double *cpu = malloc(frames * 8), *all = malloc(frames * 8);
    for (int s = 0; s < 2; ++s) {
        struct rect rects[MOST];
        for (int f = -WARM; f < frames; ++f) @autoreleasepool {
            double start = now();
            int n = scene(s, rects);
            struct record *out = b.contents;
            for (int i = 0; i < n; ++i) {
                struct rect k = rects[i];
                float w = sides[k.picture][0], h = sides[k.picture][1], a = k.alpha;
                out[i] = (struct record){{k.x / W, k.y / H, k.w / W, k.h / H}, {0, 0, 1, 1},
                    {.5f / w, .5f / h, 1 - .5f / w, 1 - .5f / h}, {a, a, a, a}, 0, {0}};
            }
            [al reset], [cb beginCommandBufferWithAllocator:al];
            id<MTL4RenderCommandEncoder> en = [cb renderCommandEncoderWithDescriptor:r];
            [en barrierAfterQueueStages:MTLStageFragment beforeStages:MTLStageVertex | MTLStageFragment visibilityOptions:MTL4VisibilityOptionDevice];
            [en setRenderPipelineState:p], [en setArgumentTable:at atStages:MTLRenderStageVertex | MTLRenderStageFragment];
            for (int i = 0; i < n; ++i) {
                [at setAddress:b.gpuAddress + i * sizeof(struct record) atIndex:0];
                [at setTexture:t[rects[i].picture].gpuResourceID atIndex:0];
                [en drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4];
            }
            [en endEncoding], [cb endCommandBuffer];
            id<MTL4CommandBuffer> one[1] = {cb};
            [q commit:one count:1], [q signalEvent:ev value:++tick];
            double sent = now();
            CHECK([ev waitUntilSignaledValue:tick timeoutMS:5000]);
            if (f >= 0) cpu[f] = sent - start, all[f] = now() - start;
        }
        report(private ? "private" : "metal", names[s], cpu, all, frames);
        unsigned char *px = malloc(W * H * 4);
        if (private) copy(copies, t[3], seen);
        [seen getBytes:px bytesPerRow:W * 4 fromRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0];
        dump(path, s, px), free(px);
    }
}

#define F(type, name) type name = (type)dlsym(gles, #name); CHECK(name)
static GLuint shader(void *gles, GLenum kind, const char *text) {
    F(PFNGLCREATESHADERPROC, glCreateShader); F(PFNGLSHADERSOURCEPROC, glShaderSource); F(PFNGLCOMPILESHADERPROC, glCompileShader);
    GLuint s = glCreateShader(kind);
    glShaderSource(s, 1, &text, NULL), glCompileShader(s);
    return s;
}
static void angle(const char *directory, int frames, const char *path) {
    char name[1024];
    snprintf(name, sizeof name, "%s/libGLESv2.dylib", directory);
    void *gles = dlopen(name, RTLD_NOW | RTLD_LOCAL);
    snprintf(name, sizeof name, "%s/libEGL.dylib", directory);
    void *egl = dlopen(name, RTLD_NOW | RTLD_LOCAL);
    CHECK(gles && egl);
#define E(type, name) type name = (type)dlsym(egl, #name); CHECK(name)
    E(PFNEGLGETPROCADDRESSPROC, eglGetProcAddress); E(PFNEGLINITIALIZEPROC, eglInitialize); E(PFNEGLCHOOSECONFIGPROC, eglChooseConfig);
    E(PFNEGLCREATECONTEXTPROC, eglCreateContext); E(PFNEGLMAKECURRENTPROC, eglMakeCurrent); E(PFNEGLCREATEPBUFFERSURFACEPROC, eglCreatePbufferSurface);
    EGLDisplay (*platform)(EGLenum, void *, const EGLint *) = (void *)eglGetProcAddress("eglGetPlatformDisplayEXT");
    EGLint metal_[] = {0x3203, 0x3489, EGL_NONE}, one, got;
    EGLDisplay d = platform(0x3202, NULL, metal_);
    CHECK(d && eglInitialize(d, &one, &got));
    EGLConfig config;
    EGLint want[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RED_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_NONE};
    CHECK(eglChooseConfig(d, want, &config, 1, &got) && got == 1);
    EGLContext context = eglCreateContext(d, config, NULL, (EGLint[]){EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE});
    EGLSurface small = eglCreatePbufferSurface(d, config, (EGLint[]){EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE});
    CHECK(eglMakeCurrent(d, small, small, context));
    F(PFNGLCREATEPROGRAMPROC, glCreateProgram); F(PFNGLATTACHSHADERPROC, glAttachShader); F(PFNGLLINKPROGRAMPROC, glLinkProgram);
    F(PFNGLGETPROGRAMIVPROC, glGetProgramiv); F(PFNGLUSEPROGRAMPROC, glUseProgram); F(PFNGLGETUNIFORMLOCATIONPROC, glGetUniformLocation);
    F(PFNGLUNIFORM4FPROC, glUniform4f); F(PFNGLUNIFORM1FPROC, glUniform1f); F(PFNGLGENTEXTURESPROC, glGenTextures);
    F(PFNGLBINDTEXTUREPROC, glBindTexture); F(PFNGLTEXIMAGE2DPROC, glTexImage2D); F(PFNGLTEXPARAMETERIPROC, glTexParameteri);
    F(PFNGLGENFRAMEBUFFERSPROC, glGenFramebuffers); F(PFNGLBINDFRAMEBUFFERPROC, glBindFramebuffer);
    F(PFNGLFRAMEBUFFERTEXTURE2DPROC, glFramebufferTexture2D); F(PFNGLVIEWPORTPROC, glViewport); F(PFNGLENABLEPROC, glEnable);
    F(PFNGLBLENDFUNCPROC, glBlendFunc); F(PFNGLCLEARPROC, glClear); F(PFNGLDRAWARRAYSPROC, glDrawArrays); F(PFNGLFLUSHPROC, glFlush);
    F(PFNGLFENCESYNCPROC, glFenceSync); F(PFNGLCLIENTWAITSYNCPROC, glClientWaitSync); F(PFNGLDELETESYNCPROC, glDeleteSync); F(PFNGLREADPIXELSPROC, glReadPixels); F(PFNGLGETERRORPROC, glGetError);
    GLuint program = glCreateProgram();
    glAttachShader(program, shader(gles, GL_VERTEX_SHADER,
        "#version 300 es\nuniform vec4 box; out vec2 at; void main() { at = vec2(gl_VertexID & 1, gl_VertexID >> 1);"
        "vec2 p = box.xy + at * box.zw; gl_Position = vec4(p * 2. - 1., 0, 1); }"));
    glAttachShader(program, shader(gles, GL_FRAGMENT_SHADER,
        "#version 300 es\nprecision highp float; uniform sampler2D picture; uniform float alpha; in vec2 at; out vec4 color;"
        "void main() { color = texture(picture, at) * alpha; }"));
    glLinkProgram(program);
    GLint linked = 0;
    glGetProgramiv(program, GL_LINK_STATUS, &linked);
    CHECK(linked);
    GLint box = glGetUniformLocation(program, "box"), alpha = glGetUniformLocation(program, "alpha");
    GLuint t[4], frame;
    glGenTextures(4, t);
    for (int i = 0; i < 4; ++i) {
        unsigned char *px = i < 3 ? texels(i) : NULL;
        glBindTexture(GL_TEXTURE_2D, t[i]);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, i == 3 ? W : sides[i][0], i == 3 ? H : sides[i][1], 0, GL_RGBA, GL_UNSIGNED_BYTE, px);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR), glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE), glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        free(px);
    }
    glGenFramebuffers(1, &frame), glBindFramebuffer(GL_FRAMEBUFFER, frame);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t[3], 0);
    glViewport(0, 0, W, H), glEnable(GL_BLEND), glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA), glUseProgram(program);
    double *cpu = malloc(frames * 8), *all = malloc(frames * 8);
    for (int s = 0; s < 2; ++s) {
        struct rect rects[MOST];
        for (int f = -WARM; f < frames; ++f) @autoreleasepool {
            double start = now();
            int n = scene(s, rects);
            glClear(GL_COLOR_BUFFER_BIT);
            for (int i = 0; i < n; ++i) {
                struct rect k = rects[i];
                glBindTexture(GL_TEXTURE_2D, t[k.picture]);
                glUniform4f(box, k.x / W, k.y / H, k.w / W, k.h / H), glUniform1f(alpha, k.alpha);
                glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
            }
            // glFinish returns at once after a flush: only a fence tells the end.
            GLsync done = glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
            glFlush();
            double sent = now();
            GLenum got = glClientWaitSync(done, 0, 5000000000);
            CHECK(got == GL_CONDITION_SATISFIED || got == GL_ALREADY_SIGNALED);
            glDeleteSync(done);
            if (f >= 0) cpu[f] = sent - start, all[f] = now() - start;
        }
        CHECK(!glGetError());
        report("angle", names[s], cpu, all, frames);
        // Row 0 is the first in memory for both, so the pictures match as they are.
        unsigned char *px = malloc(W * H * 4);
        glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, px);
        dump(path, s, px), free(px);
    }
}

int main(int argc, char **argv) {
    CHECK(argc == 5);
    @autoreleasepool {
        if (!strcmp(argv[1], "angle")) angle(argv[2], atoi(argv[3]), argv[4]);
        else metal(!strcmp(argv[1], "private"), argv[2], atoi(argv[3]), argv[4]);
    }
    return 0;
}
