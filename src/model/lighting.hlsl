// Indexed 3D props only. The pet is drawn exclusively by cat.hlsl.
cbuffer Scene : register(b0) {
    float4 placement;
};

struct Vertex {
    float4 position : POSITION;
    float4 normal : NORMAL;
    float4 local : TEXCOORD0;
};
struct Pixel {
    float4 clip : SV_Position;
    float3 position : TEXCOORD0;
    float3 normal : TEXCOORD1;
    float3 local : TEXCOORD2;
    nointerpolation uint surface : TEXCOORD3;
};

Pixel projection(Vertex v, uint layer: SV_InstanceID) {
    Pixel p;
    p.position = v.position.xyz;
    p.normal = v.normal.xyz;
    p.local = v.local.xyz;
    p.surface = layer == 0 ? 0 : (uint)v.position.w;
    float2 xy = p.position.xy * placement.z + placement.xy;
    float z = 0.48 - p.position.z / 420.0;
    if (layer == 0) {
        xy += placement.w * p.normal.xy;
        z = 0.99;
    }
    p.clip = float4(xy / 90., z, 1.);
    return p;
}

float fillDistance(float d) {
    return saturate(0.5-d/max(0.008,fwidth(d)));
}

float3 yarn(float3 u) {
    // Interleaved bands follow the surface as the ball tumbles.
    float3 a=normalize(float3(0.7,0.78,-0.32));
    float3 b=normalize(float3(0.74,-0.55,0.39));
    float band=dot(a,u);
    float t=dot(b,u);
    float under=sin(31.*t+2.*u.z);
    float over=sin(34.*band-1.6*u.x);
    float mix=fillDistance(abs(band)-0.375);
    float thread=lerp(under,over,mix);
    return lerp(float3(0.74,0.15,0.31),float3(1.,0.49,0.45),
                saturate(0.5+0.26*thread+0.16*mix));
}

float4 shade(Pixel p) : SV_Target {
    if (p.surface==0) return float4(250./255.,250./255.,247./255.,1.);
    float3 n=normalize(p.normal);
    float key=dot(n,normalize(float3(-0.53,0.83,0.56)));
    float light=smoothstep(-0.61,0.96,key);
    float rim=pow(saturate(1.-n.z),3.);
    float3 color=float3(0.36,0.39,0.63)*(.76+.4*light);
    if(p.surface==1) color=yarn(normalize(p.local))*(0.55+0.55*light)+0.12*rim;
    if(p.surface==2) color=float3(0.98,0.287,0.427)*(.69+.43*light)+0.21*rim;
    return float4(saturate(color),1.);
}
