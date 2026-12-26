#include <metal_stdlib>
using namespace metal;

// One rectangle of a frame, as `Record` in mod.rs writes it.
struct Record {
    float4 box;     // left, top, width and height, from 0 to 1 on the target
    float4 from;    // the same on the texture, height below zero if it is flipped
    float4 inside;  // the texels it may read: left, top, right, bottom
    float4 color;   // premultiplied; for a texture, all four are its alpha
    float opaque;   // 1 if the alpha of the texture has no meaning
};

struct Corner {
    float4 position [[position]];
    float2 at;
};

vertex Corner corner(uint i [[vertex_id]], constant Record &r [[buffer(0)]]) {
    float2 c = float2(i & 1, i >> 1);
    float2 p = r.box.xy + c * r.box.zw;
    return {float4(p.x * 2 - 1, 1 - p.y * 2, 0, 1), r.from.xy + c * r.from.zw};
}

fragment float4 fill(constant Record &r [[buffer(0)]]) { return r.color; }

// The texture is bound to the draw. Read from the record instead, it doubles
// the time of the GPU (AET-221).
fragment float4 paint(Corner in [[stage_in]], constant Record &r [[buffer(0)]], texture2d<float> picture [[texture(0)]]) {
    constexpr sampler smooth(filter::linear, address::clamp_to_edge);
    float4 texel = picture.sample(smooth, clamp(in.at, r.inside.xy, r.inside.zw));
    return float4(texel.rgb, max(texel.a, r.opaque)) * r.color;
}
