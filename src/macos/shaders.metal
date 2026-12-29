#include <metal_stdlib>
using namespace metal;

vertex float4 fullscreen(uint id [[vertex_id]]) {
    return float4(float2(id & 2, (id << 1) & 2) * 2 - 1, 0, 1);
}

// CAT_MATH

#define shade(at) shade(at, u, pr)
fragment float4 kitten(float4 pos [[position]], constant U& u [[buffer(0)]],
                       constant Prim* pr [[buffer(1)]]) {
    // CAT_FRAGMENT
#undef shade

// YARN_MATH

// Recover the visible hemisphere analytically. Rotate its normal back into
// model space before evaluating the yarn pattern, keeping the light fixed.
fragment float4 ball(float4 pos [[position]], constant float4& spin [[buffer(0)]],
                     constant float& side [[buffer(1)]]) {
    float2 xy = (pos.xy / side - .5) * float2(180, -180);
    float d = length(xy);
    float3 n = normalize(float3(xy, sqrt(max(0., 82.*82. - dot(xy, xy)))));
    float3 t = 2. * cross(-spin.xyz, n);
    float3 local = n + spin.w * t + cross(-spin.xyz, t);
    float key = dot(n, normalize(float3(-.53, .83, .56)));
    float light = smoothstep(-.61, .96, key);
    float rim = pow(saturate(1. - n.z), 3.);
    float3 color = yarn(local) * (.55 + .55 * light) + .12 * rim;
    float3 edge = float3(250., 250., 247.) / 255.;
    float aa = 180. / side;
    return float4(mix(edge, saturate(color), cover(d - 82., aa)), 1.) * cover(d - 87., aa);
}
