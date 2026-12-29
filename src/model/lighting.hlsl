// Camera-space orthographic projection. The first instance makes a cream
// silhouette behind all surfaces. The second uses the true per-vertex depth.
cbuffer Scene : register(b0) {
    float4 placement;
    float4 eyes;
    float4 head;
    float4 body;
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

float3 iris(float3 u,float3 n) {
    float2 q = u.xy - float2(0.19,0.155)*eyes.xy;
    float3 top = lerp(float3(0.1,0.57,0.52),float3(0.92,0.49,0.065),eyes.z);
    float3 bottom = lerp(float3(0.51,0.99,0.84),float3(1.,0.845,0.34),eyes.z);
    float3 gold = lerp(bottom,top,saturate(0.55+q.y*0.82));
    gold *= 1.-0.27*smoothstep(0.78,1.,length(u.xy));
    float d=length(q*float2(1.08,1.))-0.71;
    float3 color=lerp(gold,float3(0.027,0.019,0.043)+0.053*saturate(2.*u.y),fillDistance(d));
    float lit=fillDistance(length(q-float2(-0.25,0.32))-0.147);
    lit+=fillDistance(length(q-float2(0.32,-0.29))-0.061);
    return lerp(color,float3(1.,1.,0.98),saturate(lit))+0.024*pow(saturate(n.y),3.);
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

float4 shade(Pixel p): SV_Target {
    uint id=p.surface;
    if (id==0) return float4(1.,0.985,0.943,1.);
    float3 n=normalize(p.normal);
    float3 u=p.local;
    if(id==5) return float4(iris(u,n),1.);
    if(id==4) {
        float3 delta=p.position-head.xyz;
        n=normalize(lerp(normalize(delta),n,smoothstep(33.,41.,length(delta))));
    }
    float key=dot(n,normalize(float3(-0.53,0.83,0.56)));
    float light=smoothstep(-0.61,0.96,key);
    float rim=pow(saturate(1.-n.z),3.);
    float bounce=saturate(dot(n,normalize(float3(0.86,0.52,-0.3))));
    float3 coat=lerp(float3(0.030,0.029,0.054),float3(0.148,0.146,0.204),light);
    // A broad fabric highlight and a narrow cool edge keep the black coat
    // legible on both bright and dark desktops.
    coat+=float3(0.038,0.038,0.053)*pow(saturate(key),6.);
    coat+=float3(0.066,0.067,0.11)*rim+float3(0.052,0.048,0.081)*pow(bounce,6.);
    float3 color=coat;
    if (id==4) {
        float width=(0.82-0.48*u.y)*smoothstep(0.,0.155,0.865-u.y);
        float inside=fillDistance(max(abs(u.x)-width,u.y-0.865));
        inside*=smoothstep(0.35,0.56,u.y)*smoothstep(0.05,0.5,u.z);
        color=lerp(coat,lerp(float3(0.20,0.11,0.20),float3(0.64,0.33,0.43),u.y)*(.65+.48*light),inside);
    }
    if(id==2 && u.z>0.) {
        float blush=saturate(1.-length((float2(abs(u.x),u.y)-float2(0.71,-0.28))*float2(7.,14.)));
        color+=float3(0.16,0.055,0.073)*blush;
    }
    if(id==1 || id==3 || id==10) {
        float ah=smoothstep(head.w-4.,head.w+13.,distance(p.position,head.xyz));
        color*=0.53+0.47*ah;
        if(id!=3) color*=0.67+0.33*smoothstep(body.w-4.,body.w+8.,distance(p.position,body.xyz));
    }
    if(id==3 && u.z>0.) {
        float2 uv=(u.xy-float2(0.,0.01))*float2(0.84,1.);
        float moon=max(length(uv)-0.178,0.152-length(uv-float2(0.064,0.074)));
        color=lerp(color,float3(0.732,0.699,0.86)*(0.61+0.5*light),fillDistance(moon));
    }
    if(id==6) color=float3(0.986,0.58,0.61)*(.64+.51*light);
    if(id==7) color=float3(0.024,0.013,0.032)+.24*rim;
    if(id==8 || id==11) color=float3(0.94,0.415,0.54)*(.6+.55*light);
    if(id==9) color=float3(1.,0.775,0.365)*(.77+.28*light);
    if(id==10 && u.z>0.65) {
        float toes=fillDistance(abs(abs(u.x)-0.27)-0.049)*smoothstep(0.,0.21,u.y+0.35)
            *(1.-smoothstep(-0.07,0.23,u.y));
        color+=float3(0.13,0.13,0.16)*toes;
    }
    if(id==12) color=yarn(normalize(u))*(0.55+0.55*light)+0.12*rim;
    if(id==13) color=float3(0.98,0.287,0.427)*(.69+.43*light)+0.21*rim;
    if(id==14) color=float3(0.36,0.39,0.63)*(.76+.4*light);
    if(id==15) color=float3(0.42,0.37,0.47)*(.8+.3*light);
    return float4(saturate(color),1.);
}
