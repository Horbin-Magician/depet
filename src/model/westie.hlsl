// The white coat makes the surface at each overlap visible. Find the front
// of the tapered volume, not just the closest point on its projected axis.
// For the spheres along the axis, height^2 = h + 2*b*t - c*t*t.
// Maximize z0 + dz*t + height, then clamp to the two end caps.
float4 coatSurface(Prim q, float2 p) {
    float3 axis = q.b.xyz - q.a.xyz;
    float2 v = p - q.a.xy;
    float dr = q.b.w - q.a.w;
    float h = q.a.w * q.a.w - dot(v, v);
    float b = dot(v, axis.xy) + q.a.w * dr;
    float c = dot(axis.xy, axis.xy) - dr * dr;
    float w = c + axis.z * axis.z;
    float t = (dr > 0 || (dr == 0 && axis.z > 0)) ? 1.0 : 0.0;
    if (w > 1e-4 && (c > 0 || dr * axis.z < 0)) {
        float root = axis.z * sqrt(max(0., (b * b + c * h) / w));
        // Rationalized form avoids cancellation on nearly end-on bones.
        if (b * root < 0)
            t = saturate((b * b - axis.z * axis.z * h) / (w * (b - root)));
        else if (c > 0.)
            t = saturate((b + root) / c);
    }
    float4 center = lerp(q.a, q.b, t);
    float2 off = p - center.xy;
    float z = sqrt(max(0., center.w * center.w - dot(off, off)));
    return float4(float3(off, z) / center.w, center.z + z);
}

// A short quadratic stroke tapering into the coat at both ends.
float furArc(float2 p, float2 a, float2 b, float bend, float width, float aa) {
    float2 dir = b - a;
    float t = saturate(dot(p - a, dir) / max(.0001,dot(dir,dir)));
    float arch = 4. * t * (1. - t);
    float2 d = p - a - dir * t - float2(-dir.y, dir.x) * (bend * arch);
    return cover(length(d) - width * arch, aa) * saturate(arch * 4.);
}

float3 westieEye(float3 fur, float2 g, float opening, int mode, float aa, float pupil, float3 amber, float3 ink) {
    if (mode != 0 || opening < .19) {
        float y = g.y * (mode == 1 ? 1.0 : -1.0);
        float d = abs(y - .31 + .56 * g.x * g.x) - .16;
        return lerp(fur, ink, cover(max(d, abs(g.x) - .83), aa));
    }
    g.y /= lerp(.22, 1., opening);
    float r = length(g);
    float3 iris = lerp(float3(.69, .405, .11), amber, smoothstep(.65, -.6, g.y));
    float3 glass = ink + float3(.08, .07, .078) * smoothstep(.03, .73, g.y);
    float3 eye = lerp(ink, iris, cover(r - .966, aa));
    eye = lerp(eye, glass, cover(length(g - float2(0, .025)) - pupil, aa));
    float glint = cover(length(g - float2(-.24, .36)) - .215, aa);
    eye = lerp(eye, ((float3)(1)), glint);
    return lerp(fur, eye, cover(r - 1., aa));
}

float3 westieSmile(float3 fur, float2 j, float k, float aa) {
    float x = abs(j.x);
    float lip = j.y + .042 + .167 * sin(min(x * 5.03, 3.14));
    float d = max(abs(lip) - .058 * (1. - smoothstep(.34, .59, x)), x - .59);
    float3 inside = float3(.17, .10, .11);
    if (k > .03) {
        float jaw = length(float2(j.x, (j.y + .18 * k) / k)) - .39;
        d = min(d, max(lip, jaw));
    }
    float3 face = lerp(fur, inside, cover(d, aa));
    if (k > .03) {
        float2 g = float2(j.x, j.y / k + .50);
        float tongue = length(float2(g.x, .88 * g.y)) - .282;
        face = lerp(face, inside, cover(max(lip, tongue - .059), aa));
        float3 blush = lerp(float3(1., .61, .62), float3(.92, .31, .39), smoothstep(-.21, .31, g.y));
        blush *= 1. - .20 * cover(max(abs(g.x - .096 * g.y) - .02, -.01 - g.y), aa);
        face = lerp(face, blush, cover(max(lip + .08, tongue), aa));
    }
    return face;
}

// The bridge and whisker pads rotate with the snout. Work in units of
// its radius so the highlights and shadows flow into the adjacent locks.
float3 muzzleCoat(float3 col, float2 v, float fw, float3 F, float3 L, float3 U0, float3 shadeC, float3 lineColor) {
    float2 pad = v - .48 * F.xy;
    float side = dot(pad,L.xy) < 0. ? -1. : 1.;
    float2 lateral = side * L.xy;
    float2 a = .64 * F.xy + .53 * lateral + .425 * U0.xy;
    float2 b = .33 * F.xy + 1.17 * lateral - .43 * U0.xy;
    float cheek = furArc(v, a, b, .218 * side, .042, fw);
    float2 crest = .72 * F.xy + .692 * U0.xy;
    float bridge = furArc(v, crest - .3 * L.xy, crest + .3 * L.xy, .132, .034, fw);
    float2 pads = pad + .06 * U0.xy;
    float tuft = min(length(pads - .52 * L.xy), length(pads + .52 * L.xy)) - .68;
    float jowl = smin(tuft, length(pad + .12 * U0.xy) - .78, .42);
    float forward = smoothstep(.05, .54, F.z);
    float under = smoothstep(.28,-.64,pad.y - .35 * pad.x);
    float shade = smoothstep(.21, -.015, jowl) * smoothstep(-.29, .00, jowl);
    col = lerp(col, shadeC, .37 * under * shade * forward);
    col = lerp(col, ((float3)(1)), .83 * smoothstep(.00,-.48,jowl) * forward);
    col = lerp(col, lineColor, .53 * max(bridge,cheek) * smoothstep(.38,.75,F.z));
    return col;
}

float4 westie(float2 at) {
    float aa = 1.05 / u.view.x;
    float2 p = float2(at.x, u.view.y - at.y) / u.view.x;
    float D = 1e3, S = 1e3, contact = 1e3, best = -1e4, nearest = 1e3;
    float headD = 1e3, headZ = -1e4, earD = 1e3, noseD = 1e3;
    float curls = 0.;
    float4 snout = float4(0,0,0,0);
    float legD = 1e3, legZ = -1e4, limb = 1e3;
    float tailD = 1e3, tailZ = -1e4, tailBlend = 0.;
    float3 normal = float3(0,0,1), blendN = normal;
    int win = 0, rimPart = 0;
    [loop] for (int i = 0; i < int(u.view.z); ++i) {
        Prim q = pr[i];
        int id = int(q.info.x);
        float d = cone(p, q.a.xy, q.b.xy, q.a.w, q.b.w);
        if (id != 9) D = smin(D, d, q.up.w);
        if (d < nearest) { nearest = d; rimPart = i; }
        if (id == 2 || id == 12 || id == 14) {
            headD = smin(headD, d, q.up.w);
            headZ = max(headZ, max(q.a.z, q.b.z) - 2. * max(d, 0.));
        }
        // The rig emits a thigh, shin and paw in sequence for each leg.
        if (id == 3 || id == 5) limb = d;
        if (id == 4 || id == 6 || id == 7) {
            limb = min(limb, d);
            if (id == 7 && limb >= 0. && limb < legD) {
                legD = limb;
                legZ = q.a.z;
            }
        }
        if (id == 9) {
            tailD = min(tailD, d);
            tailBlend = q.up.w;
            tailZ = max(tailZ, max(q.a.z,q.b.z) - 2. * max(d,0.));
        }
        // Curl a shadow from the underside of each swept cheek tuft.
        if ((id == 2 || id == 14) && q.info.w != 0. && d < 2.) {
            float2 outward = q.info.w * u.headL.xy;
            float2 up = u.headU.xy;
            if (id == 2) {
                float2 root = q.b.xy - 7.55 * outward + 2.45 * up;
                float2 tip = q.b.xy + .88 * outward - 1.0 * up;
                curls = max(curls, furArc(p, root, tip, q.info.w * .125, .61, aa));
            } else {
                float2 root = q.b.xy + q.b.w * (.84 * outward - .025 * up);
                float2 tip = q.b.xy + q.b.w * (.52 * outward - .86 * up);
                curls = max(curls, .83 * furArc(p, root, tip, q.info.w * .172, .62, aa));
            }
        }
        if (id == 8) earD = min(earD, d);
        if (id == 12) snout = q.a;
        if (id == 13) noseD = smin(noseD, d, .66);
        if (d < 0.) {
            float4 hit = coatSurface(q, p);
            float weight = smoothstep(-2.6, 2.6, hit.w - best);
            blendN = lerp(blendN, hit.xyz, weight);
            if (hit.w > best) {
                best = hit.w;
                win = i;
                normal = hit.xyz;
            }
        }
        float2 groundScale = float2(1., 2.1);
        float ground = cone(p * groundScale, q.sh.xy * groundScale, q.sh.zw * groundScale, .85*q.a.w, .85*q.b.w);
        S = smin(S, ground, 6.);
        if (id == 7) contact = min(contact, ground);
    }

    // Blend the entire curved tail into the rump once, so the joints
    // do not leave visible ridges along its silhouette.
    D = smin(D, tailD, tailBlend);
    float border = u.p1.y;
    float shadow = u.p3.x * (.80 * smoothstep(9., -12., S) + .88 * smoothstep(8., -5., contact));
    float glow = .13 * smoothstep(border + 3.8, border, D);
    float4 bg = float4(0,0,0,max(shadow, glow));
    float4 edge = lerp(bg, float4(1,1,1,1), cover(D - border, aa));
    if (D > 1.3 + aa) return edge;
    // For a smoothed join outside both capsules, take the depth of
    // the nearer rim so that it receives the same contact shadows.
    if (best < -9e3) {
        win = rimPart;
        best = max(pr[win].a.z, pr[win].b.z);
    }
    Prim w = pr[win];
    int part = int(w.info.x);
    float3 F = u.headF.xyz, L = u.headL.xyz, U0 = u.headU.xyz;
    float2 local = (p - u.headC.xy) / u.headC.w;
    float3 hv = float3(local, sqrt(max(0., 1. - dot(local, local))));
    float3 light = float3(-.42,.77,.48);
    bool face = part == 2 || part == 12 || part == 13 || part == 14;
    float3 N = normalize(blendN + float3(0,0,.001));
    if (part == 8) N = normal;
    float lux = dot(N, light);
    float3 shadeC = u.fur2.rgb;
    float edgeLight = smoothstep(-5.8, .5, D);
    float interior = smoothstep(-.3, -3., D);
    float diffuse = .71 * smoothstep(.04, -.67, lux) + .17 * edgeLight;
    float3 col = lerp(u.fur.rgb, shadeC, diffuse);
    col = lerp(col, ((float3)(1)), smoothstep(.22, .96, lux));
    if (part == 8) {
        float2 axis = w.b.xy - w.a.xy;
        float height = saturate(dot(p - w.a.xy, axis) / max(.001, dot(axis,axis)));
        float3 ear = lerp(u.inner.rgb, float3(1.,.875,.828), height);
        float inset = -smin(-earD - 2.52, headD - .95, 2.6);
        // Keep the base in the same light as the head. The fold on the
        // rear of the ear is visible even when its pink lining turns away.
        float fold = smoothstep(.56, -.18, F.z) * smoothstep(.32, .88, height);
        col = lerp(u.fur.rgb, col, smoothstep(.06,.57,height));
        col = lerp(col, shadeC, .34 * fold * smoothstep(-1.5, -5., earD));
        col = lerp(col, ear, cover(inset, aa) * smoothstep(.34,.74,F.z) * smoothstep(.28,.53,height));
    } else if (!face) {
        if (part == 9) {
            float2 axis = w.b.xy - w.a.xy;
            float len = max(.001, length(axis));
            float t = saturate(dot(p - w.a.xy, axis) / (len * len));
            float across = cross2(axis, p - w.a.xy) / (len * lerp(w.a.w, w.b.w, t));
            float tailShade = smoothstep(.05,1.,-across) * smoothstep(.1,.64,lerp(w.info.y,w.info.z,t));
            col = lerp(u.fur.rgb, shadeC, .62 * tailShade);
        } else {
            float cast = smoothstep(0., 4.5, tailZ-best) * smoothstep(4.8, -.3, tailD);
            col = lerp(col, u.lineC.rgb, .30 * cast * interior);
        }
        // Short, tapered toe marks follow the local paw, including when lifted.
        if (part == 7) {
            float3 front = normalize(w.b.xyz - w.a.xyz);
            float3 side = cross(w.up.xyz, front);
            float2 toe = float2(abs(dot(normal,side)), dot(normal,w.up.xyz));
            float crease = furArc(toe, float2(.27,-.05), float2(.33,-.76), -.095, .065, aa/w.b.w);
            col = lerp(col, u.lineC.rgb, .80 * crease * smoothstep(.03,.42,dot(normal,front)));
        }
        float leg = smoothstep(-.6,4., legZ - best);
        col = lerp(col, u.lineC.rgb, interior * leg * (.31 * smoothstep(4.,-.7,legD) + .33 * cover(legD-.58,aa)));
        float overlap = smoothstep(-4., 6., headZ - best) * smoothstep(-.07, -1.2, D);
        col = lerp(col, u.lineC.rgb, .34 * overlap * smoothstep(6., .1, headD));
        col = lerp(col, u.lineC.rgb, .69 * overlap * cover(headD - .72, aa));
    }
    if (face || (part != 8 && headZ > best && headD < aa)) {
        // Treat the ruff as a single surface. The lower edge receives a
        // narrow, soft shadow following the silhouette of the individual locks.
        float falloff = dot(local, float2(.5,-.85));
        float ruff = smoothstep(-5.5, -.48, headD) * smoothstep(.04, .96, falloff);
        float3 ivory = lerp(u.fur.rgb, ((float3)(1)), smoothstep(.4,-.65,falloff));
        float3 hair = lerp(ivory, shadeC, .54 * ruff + .14 * smoothstep(.15,1.,falloff));
        col = lerp(col, hair, face ? 1. : cover(headD, aa));
    }
    if (face) {
        float2 uv = float2(dot(hv,L), dot(hv,U0));
        float pixel = aa / u.headC.w;
        float lock = furArc(uv, float2(-.065,.865), float2(.01,.46), -.24, .022, pixel);
        lock = max(lock, furArc(uv, float2(.01,.46), float2(.28,.73), .115, .02, pixel));
        float fur = lock * smoothstep(.42,.79,F.z) * smoothstep(.23,.52,dot(hv,F));
        col = lerp(col, u.lineC.rgb, max(.46 * fur,.47 * curls * smoothstep(.5,.88,F.z)));
        if (F.z > .05 && snout.w > 0.) {
            float2 v = (p - snout.xy) / snout.w;
            col = muzzleCoat(col, v, aa / snout.w, F, L, U0, shadeC, u.lineC.rgb);
        }
        // Project onto the tangent frame at each eye. The head sphere
        // occludes the receding edge as the pet turns into profile.
        float eyeSide = uv.x < 0. ? -1. : 1.;
        float3 axis = F * .877 + L * (.468 * eyeSide) + U0 * .106;
        if (F.z > -.12 && axis.z > 0. && dot(hv,axis) > .91 && dot(local,local) < 1.) {
            float3 east = normalize(cross(U0,axis));
            float2 g = float2(dot(hv,east),dot(hv,cross(axis,east)));
            float radius = u.p2.w * .25;
            float3 eye = westieEye(col, g / radius, u.p1.w, int(u.p1.z), pixel / radius, u.p3.y, u.eye.rgb, u.pupil.rgb);
            col = lerp(col, eye, smoothstep(-.12, .06, F.z) * smoothstep(.02, .30, axis.z));
        }
        if (part == 12 && dot(normal,F) > .20) {
            float2 j = float2(dot(normal,L), dot(normal,U0));
            col = westieSmile(col, j, saturate(u.p2.x), aa / w.a.w);
        }
    }
    if (part == 13 || (face && best < u.acc.z + 1. && noseD < aa)) {
        float2 v = p - u.acc.xy;
        float3 nose = u.pupil.rgb + float3(.113,.107,.12) * smoothstep(-.3, 2.5, v.y);
        float2 gleam = v - float2(-.78, 1.16);
        nose = lerp(nose, ((float3)(1)), cover(length(gleam * float2(.54, 1.)) - .60, aa) * .92);
        col = lerp(col, nose, cover(noseD, aa) * smoothstep(-.42,-.12,F.z));
    }
    float4 stroke = lerp(edge, float4(u.outline.rgb,1), cover(D - .92, aa));
    return lerp(stroke, float4(saturate(col),1), cover(D, aa));
}
