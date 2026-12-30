// Shared by the free toy and the sphere that the terrier carries.
float yarnBand(float3 v) {
    return dot(normalize(float3(.7,.78,-.32)), v);
}

float3 yarnColor(float3 n, float3 v, float aa) {
    float band = yarnBand(v);
    float t = dot(normalize(float3(.74,-.55,.39)), v);
    float under = sin(31.*t+2.*v.z);
    float over = sin(34.*band-1.6*v.x);
    float blend = saturate(.5 - (abs(band)-.375) / max(.008,aa));
    float strand = lerp(under,over,blend);
    float3 dyed = lerp(float3(.74,.15,.31),float3(1.,.49,.45),
                       saturate(.5 + .26 * strand + .16 * blend));
    float key = dot(n,normalize(float3(-.53,.83,.56)));
    float light = smoothstep(-.61,.96,key);
    float rim = pow(saturate(1.-n.z),3.);
    return saturate(dyed*(.55+.55*light)+.12*rim);
}

float3 yarnLocal(float3 n, float4 spin) {
    float3 t = 2. * cross(-spin.xyz, n);
    return n + spin.w * t + cross(-spin.xyz, t);
}
