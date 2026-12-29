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
    if (p.layer==0) return float4(250./255.,250./255.,247./255.,1.);
    float3 n=normalize(p.normal);
    float key=dot(n,normalize(float3(-0.53,0.83,0.56)));
    float light=smoothstep(-0.61,0.96,key);
    float rim=pow(saturate(1.-n.z),3.);
    float3 color=yarn(normalize(p.local))*(0.55+0.55*light)+0.12*rim;
    return float4(saturate(color),1.);
}
