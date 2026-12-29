#import <Metal/Metal.h>

// One queue and two immutable pipelines, shared by all three surfaces.
@interface DePetRenderer : NSObject
@property id<MTLCommandQueue> queue;
@property id<MTLRenderPipelineState> kitten, ball;
@property id<MTLBuffer> bones;
@end
@implementation DePetRenderer
@end

static id<MTLRenderPipelineState> pipeline(id<MTLLibrary> lib, NSString *name) {
    MTLRenderPipelineDescriptor *desc = [MTLRenderPipelineDescriptor new];
    desc.vertexFunction = [lib newFunctionWithName:@"fullscreen"];
    desc.fragmentFunction = [lib newFunctionWithName:name];
    desc.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
    NSError *error = nil;
    id<MTLRenderPipelineState> state = [lib.device newRenderPipelineStateWithDescriptor:desc error:&error];
    if (!state) NSLog(@"DePet Metal: %@", error);
    return state;
}

void *depet_renderer(const char *source, size_t capacity) {
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        NSError *error = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:@(source) options:nil error:&error];
        if (!lib) {
            NSLog(@"DePet Metal: %@", error);
            return NULL;
        }
        DePetRenderer *renderer = [DePetRenderer new];
        renderer.queue = [device newCommandQueue];
        renderer.kitten = pipeline(lib, @"kitten");
        renderer.ball = pipeline(lib, @"ball");
        renderer.bones = [device newBufferWithLength:capacity options:MTLResourceStorageModeShared];
        if (!renderer.queue || !renderer.kitten || !renderer.ball || !renderer.bones) return NULL;
        return (__bridge_retained void *)renderer;
    }
}

void depet_release(void *owned) {
    if (owned) CFRelease(owned);
}

bool depet_draw(void *context, void **surface, uint32_t side, const size_t *bounds,
                const void *uniforms, size_t length, const void *bones, size_t bytes,
                const float *spin, uint8_t *bgra) {
    @autoreleasepool {
        DePetRenderer *renderer = (__bridge DePetRenderer *)context;
        id<MTLDevice> device = renderer.queue.device;
        id<MTLTexture> texture = (__bridge id<MTLTexture>)*surface;
        if (!texture || texture.width != side || texture.device != device) {
            MTLTextureDescriptor *desc = [MTLTextureDescriptor
                texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
                width:side height:side mipmapped:NO];
            desc.usage = MTLTextureUsageRenderTarget;
#if defined(__arm64__)
            desc.storageMode = MTLStorageModeShared;
#else
            desc.storageMode = MTLStorageModeManaged;
#endif
            texture = [device newTextureWithDescriptor:desc];
            if (!texture) return false;
            depet_release(*surface);
            *surface = (__bridge_retained void *)texture;
        }
        MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
        pass.colorAttachments[0].texture = texture;
        pass.colorAttachments[0].loadAction = MTLLoadActionClear;
        pass.colorAttachments[0].storeAction = MTLStoreActionStore;
        id<MTLCommandBuffer> cmd = [renderer.queue commandBuffer];
        id<MTLRenderCommandEncoder> enc = [cmd renderCommandEncoderWithDescriptor:pass];
        if (!enc) return false;
        size_t x = bounds[0], y = bounds[1], w = bounds[2]-x, h = bounds[3]-y;
        [enc setScissorRect:(MTLScissorRect){x,y,w,h}];
        if (bytes) {
            memcpy(renderer.bones.contents, bones, bytes);
            [enc setRenderPipelineState:renderer.kitten];
            [enc setFragmentBytes:uniforms length:length atIndex:0];
            [enc setFragmentBuffer:renderer.bones offset:0 atIndex:1];
        } else {
            float size = side;
            [enc setRenderPipelineState:renderer.ball];
            [enc setFragmentBytes:spin length:4*sizeof(float) atIndex:0];
            [enc setFragmentBytes:&size length:sizeof(size) atIndex:1];
        }
        [enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
        [enc endEncoding];
#if !defined(__arm64__)
        {
            id<MTLBlitCommandEncoder> blit = [cmd blitCommandEncoder];
            [blit synchronizeResource:texture];
            [blit endEncoding];
        }
#endif
        [cmd commit];
        [cmd waitUntilCompleted];
        if (cmd.status != MTLCommandBufferStatusCompleted) return false;
        [texture getBytes:bgra + 4*(y*side+x) bytesPerRow:4*side
               fromRegion:MTLRegionMake2D(x,y,w,h) mipmapLevel:0];
        return true;
    }
}
