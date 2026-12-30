// Both instances use the same unit sphere. Draw the outline behind the ball.
cbuffer Scene : register(b0) {
    float4 spin;
};

struct Pixel {
    float4 clip : SV_Position;
    float3 normal : TEXCOORD0;
    float3 local : TEXCOORD1;
    nointerpolation uint layer : TEXCOORD2;
};

Pixel projection(float3 local : POSITION, uint layer : SV_InstanceID) {
    Pixel p;
    float3 t = 2. * cross(spin.xyz, local);
    p.normal = local + spin.w * t + cross(spin.xyz, t);
    p.local = local;
    p.layer = layer;
    float radius = layer == 0 ? 87. : 82.;
    float z = layer == 0 ? 0.99 : 0.48 - p.normal.z * 82. / 420.;
    p.clip = float4(p.normal.xy * radius / 90., z, 1.);
    return p;
}

#include "yarn.hlsl"

float4 shade(Pixel p) : SV_Target {
    if (p.layer==0) return float4(250./255.,250./255.,247./255.,1.);
    float3 n=normalize(p.normal);
    float3 v=normalize(p.local);
    return float4(yarnColor(n,v,fwidth(yarnBand(v))),1.);
}
