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

// Coordinates on a patch attached to the head. A shallow curve toward
// the viewer keeps the eye rounded at three quarters and narrow in profile.
float2 tangentPatch(float2 v, float3 axis, float3 up) {
    float3 normal = normalize(axis + float3(0,0,.34 * smoothstep(.06,.53,axis.z)));
    float3 east = normalize(cross(up,normal));
    float3 north = cross(normal,east);
    return float2(cross2(v,north.xy),cross2(east.xy,v)) / max(.04,normal.z);
}

float3 westieEye(float3 fur, float2 g, float opening, int mode, float aa, float pupil, float3 iris, float3 ink) {
    const float3 white = float3(1,1,1);
    if (mode != 0 || opening < .19) {
        float y = g.y * (mode == 1 ? 1.0 : -1.0);
        float d = abs(y - .28 + .54 * g.x * g.x) - .16;
        return lerp(fur, ink, cover(max(d, abs(g.x) - .89), aa));
    }
    g.y /= lerp(.22, 1., opening);
    float r = length(g * float2(.99, 1.02 + .12 * g.x * g.x));
    float rim = smoothstep(.15, -.73, g.y) * smoothstep(1., .85, r);
    float3 eye = lerp(ink, iris, .98 * rim);
    float3 glass = float3(.074,.059,.078) + float3(.135,.121,.16) * smoothstep(.02, .87, g.y);
    eye = lerp(eye, glass, cover(length(g - float2(.0,.105)) - pupil, aa));
    float gleam = cover(length(g - float2(-.27,.34)) - max(.245,.51 * aa), aa);
    float spark = cover(length(g - float2(.34,-.31)) - .103, aa);
    eye = lerp(eye, white, max(gleam, .95 * spark));
    float rimShadow = smoothstep(1.43, .83, length(g + float2(0,.10)));
    fur = lerp(fur, float3(.48,.36,.31), .29 * rimShadow);
    return lerp(fur, eye, cover(r - 1., aa));
}

float3 westieSmile(float3 fur, float2 j, float k, float tongue, float aa) {
    float x = abs(j.x);
    float top = -.038 - .105 * sin(min(x * 5.6, 3.14)) + .147 * smoothstep(.48,.78,x);
    float lip = max(abs(j.y - top) - .048 * (1. - smoothstep(.46,.71,x)), x - .71);
    float seam = max(abs(j.x) - .04, abs(j.y - .118) - .165);
    float3 inside = float3(.145, .083, .11);
    float d = min(lip,seam);
    if (k > .04) {
        // The dark corners lift up around the cheeks as the jaw opens.
        float bottom = -.55 * k + .58 * k * pow(saturate(x / .47), 2.3);
        d = min(d, max(x - .48, max(j.y - top, bottom - j.y)));
    }
    float glow = smoothstep(-.16, -.57, j.y) * smoothstep(.42,.20,x);
    float3 col = lerp(fur, lerp(inside, float3(.61,.18,.24),glow), cover(d, aa));
    if (tongue > .05) {
        float2 g = j + float2(-.042 * tongue, .47 * tongue);
        float tip = length(float2(g.x, min(g.y,0.) / max(tongue,.2))) - .293 * smoothstep(.02,.48,tongue);
        float base = .215 * tongue + .092 * pow(saturate(abs(g.x)/.325), 2.);
        col = lerp(col, inside, cover(max(tip - .054, j.y + base - .075), aa));
        float3 pink = lerp(float3(1.,.615,.64), float3(.93,.254,.35), smoothstep(-.21,.27,g.y));
        pink = lerp(pink,float3(.73,.14,.22),.69 * furArc(g, float2(-.045,.30), float2(.02,-.096),.065,.028,aa));
        pink = lerp(pink,float3(1.,.87,.84),.60 * furArc(g, float2(-.224,-.06), float2(-.098,-.21),-.14,.027,aa));
        col = lerp(col, pink, cover(max(tip, j.y + base + .025), aa));
    }
    return col;
}

// Keep the bridge, smile and both whisker pads in the local snout frame.
// The arc of the lips turns around the side of the muzzle in profile.
float3 muzzleCoat(float3 col, float2 v, float fw, float3 F, float3 L, float3 U0, float3 shadeC, float3 lineColor, float mouth, float tongue) {
    float side = L.z;
    float3 facing = normalize(F + .72 * side * L);
    float2 anchor = F.xy * (.965 - .22 * side * side) + .26 * side * L.xy;
    float2 j = tangentPatch(v - anchor, facing, U0);
    float2 cheek = float2(abs(j.x), j.y);
    float padD = length((cheek - float2(.44,-.02)) * float2(.9,1.)) - .62;
    float beard = smoothstep(.33, -.12, padD) * smoothstep(-.44, .014, padD);
    float low = smoothstep(.40,-.50,j.y);
    col = lerp(col, shadeC, .49 * beard * low);
    col = lerp(col, ((float3)(1)), .77 * smoothstep(.025,-.31,padD));
    float whisker = furArc(cheek,float2(.46,.43),float2(1.08,-.29),.216,.038,fw);
    float lower = furArc(cheek,float2(.89,-.36),float2(.59,-.65),.11,.022,fw);
    float bridge = furArc(j,float2(-.42,.61),float2(.31,.62),.135,.032,fw);
    col = lerp(col, lineColor, .44 * max(max(whisker,lower),bridge) * smoothstep(.08,.68,F.z));
    j.x += .10 * L.y * smoothstep(-.2,-.61,j.y);
    return westieSmile(col, j, mouth, tongue, fw);
}

float3 noseLeather(float2 v, float3 L, float3 U0, float3 ink, float aa) {
    float2 p = float2(dot(v,L.xy),dot(v,U0.xy));
    float3 nose = lerp(ink * .50, float3(.32,.29,.34), smoothstep(-.35,3.95,v.y));
    float2 pit = float2(abs(p.x),p.y);
    float nostril = furArc(pit,float2(3.7,-.28),float2(1.7,-1.94),-.22,.66,aa);
    nose = lerp(nose, float3(.025,.02,.04),.92 * nostril);
    float2 gleam = v - float2(-1.38,1.68);
    float highlight = cover(length(float2(.44 * gleam.x, gleam.y - .14 * gleam.x)) - .68, aa);
    float glint = cover(length(v - float2(1.21,1.83)) - .37, aa);
    return lerp(nose, ((float3)(1)), .94 * max(highlight,.83 * glint));
}

// Four toe pads and a scalloped central pad. The supplied hit is on the
// tapered capsule, so the markings also wrap around the ends of the toes.
float3 pawPads(float3 fur, float2 p, float aa) {
    float2 g = float2(abs(p.x),p.y);
    float toe = min(length((g - float2(1.63,4.54)) * float2(1.,.79)) - 1.23,
                    length((g - float2(4.03,2.50)) * float2(1.,.79)) - 1.10);
    float pad = smin(length((g - float2(1.54,-2.68)) * float2(1.,1.08)) - 2.09,
                     length(g + float2(0.,1.09)) - 2.11, 1.52);
    float d = min(toe,pad);
    float3 leather = lerp(float3(.25,.182,.224),float3(.43,.318,.34),smoothstep(-.1,-1.6,d));
    return lerp(fur, leather, cover(d,aa));
}

float4 westie(float2 at) {
    float aa = 1.05 / u.view.x;
    float2 p = float2(at.x, u.view.y - at.y) / u.view.x;
    float D = 1e3, S = 1e3, contact = 1e3, best = -1e4, nearest = 1e3;
    float headD = 1e3, headZ = -1e4, earD = 1e3, noseD = 1e3;
    float curls = 0., fringe = 0.;
    float4 snout = float4(0,0,0,0);
    float4 toy = float4(0,0,0,0), spin = float4(0,0,0,1);
    float legD = 1e3, legZ = -1e4, limb = 1e3;
    float tailD = 1e3, tailZ = -1e4, tailBlend = 0.;
    float3 normal = float3(0,0,1), blendN = normal;
    int win = 0, rimPart = 0;
    [loop] for (int i = 0; i < int(u.view.z); ++i) {
        Prim q = pr[i];
        int id = int(q.info.x);
        if (id == 15) {
            toy = q.a;
            spin = float4(q.info.yzw,q.up.w);
            continue;
        }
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
        // Short strokes run from the jacket into the side furnishings.
        // Project the full lock even where its root blends into the ribs.
        if (id < 2 && q.info.w != 0. && q.info.z > .05 && d < 6.) {
            float2 root = q.a.xy + q.up.xy * (id == 0 ? 4.3 : 1.);
            float2 tip = q.b.xy + q.up.xy * 1.7;
            float bend = q.info.w * (id == 0 ? .16 : -.18);
            float mark = furArc(p,lerp(root,tip,.18),lerp(root,tip,.81),bend,.54,aa);
            if (q.info.y > .66)
                mark = max(mark,furArc(p,root + q.up.xy * 2.,lerp(root,tip,.49) + 3.2 * q.up.xy,bend,.45,aa));
            fringe = max(fringe, mark * smoothstep(.05,.64,q.info.z));
        }
        // Lay one tapered line into the underside of each lock. Use the
        // projected root and tip so the accent follows it around the head.
        if ((id == 2 || id == 14) && q.info.w != 0. && d < 1.) {
            float side = q.info.w;
            float2 outward = side * u.headL.xy;
            float2 up = u.headU.xy;
            float2 root = lerp(q.a.xy,q.b.xy,.43);
            float2 tip = q.b.xy + q.b.w * (.70 * outward - .68 * up);
            if (id == 2) root += (1.7 - .063 * dot(q.b.xyz - u.headC.xyz, u.headU.xyz)) * up;
            else {
                root = lerp(root,tip,.22);
                root += 1.9 * outward;
            }
            float amount = id == 2 ? .53 : .44;
            float bend = id == 2 ? .14 : .12;
            float visibility = smoothstep(-.06,.52, u.headF.z * .84 + side * u.headL.z * .65);
            curls = max(curls, visibility * furArc(p, root, tip, side * bend, amount, aa));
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
        if (id == 7) contact = min(contact, ground + 13. * smoothstep(6.,21.,q.info.w));
    }

    // Blend the entire curved tail into the rump once, so the joints
    // do not leave visible ridges along its silhouette.
    D = smin(D, tailD, tailBlend);
    float border = u.p1.y;
    float shadow = u.p3.x * (.80 * smoothstep(9., -12., S) + .88 * smoothstep(8., -5., contact));
    float glow = .13 * smoothstep(border + 3.8, border, D);
    float4 bg = float4(0,0,0,max(shadow, glow));
    float4 edge = lerp(bg, float4(1,1,1,1), cover(D - border, aa));
    if (toy.w > 0.) {
        float2 xy = p - toy.xy;
        float radius = length(xy);
        float z = sqrt(max(0.,toy.w * toy.w - dot(xy,xy)));
        if (radius < toy.w + aa && toy.z + z > best) {
            float core = toy.w * (82. / 87.);
            float3 n = normalize(float3(xy,sqrt(max(0.,core * core - dot(xy,xy)))));
            float3 yarn = yarnColor(n,yarnLocal(n,spin),aa/core);
            float3 color = lerp(float3(.98,.98,.97),yarn,cover(radius-core,aa));
            return lerp(edge,float4(color,1),cover(radius-toy.w,aa));
        }
    }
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
    float diffuse = .57 * smoothstep(.27, -.69, lux) + .19 * edgeLight;
    float3 col = lerp(u.fur.rgb, shadeC, diffuse);
    col = lerp(col, ((float3)(1)), smoothstep(.22, .96, lux));
    if (part == 8) {
        float2 axis = w.b.xy - w.a.xy;
        float height = saturate(dot(p - w.a.xy, axis) / max(.001, dot(axis,axis)));
        // At a steep pitch one ear points toward the camera. Recover its
        // length along the cone in 3D, so the folded tip remains visible.
        float3 dir = w.b.xyz - w.a.xyz;
        float dr = w.a.w - w.b.w;
        float along = (dot(float3(p,best) - w.a.xyz,dir) - dr*w.a.w) / max(.01,dot(dir,dir)-dr*dr);
        float shortEar = smoothstep(15.,6.,length(axis));
        height = lerp(height,saturate(along),shortEar);
        float across = cross2(axis, p - w.a.xy) / max(.001,length(axis)) * w.info.w;
        float3 ear = lerp(u.inner.rgb, float3(1.,.838,.766), smoothstep(.39,1.,height));
        ear = lerp(ear, float3(.95,.62,.59), .55 * smoothstep(0.,4.,across));
        float inset = -smin(-earD - 2.12, headD - .60, 2.45);
        // Keep the base in the same light as the head. The fold on the
        // rear of the ear is visible even when its pink lining turns away.
        float fold = smoothstep(.67, -.19, F.z) * smoothstep(.24, .77, height);
        col = lerp(u.fur.rgb, col, smoothstep(.06,.57,height));
        col = lerp(col, shadeC, .43 * fold * smoothstep(-1., -4.1, earD));
        float visible = smoothstep(-.04,.55,F.z + .48 * w.info.w * L.z) * smoothstep(.25,.50,height);
        float tuft = furArc(float2(across, height * 19.),float2(-3.75,6.4),float2(.83,11.5),-.115,1.28,aa);
        col = lerp(col, ear, cover(inset, aa) * visible * (1. - tuft));
        float2 back = float2(across,height * 19.);
        float foldLine = furArc(back,float2(3.8,5.6),float2(.59,17.9),-.076,.68,aa);
        foldLine = max(foldLine,furArc(back,float2(-3.9,7.2),float2(.59,17.9),.066,.55,aa));
        float rim = smoothstep(.35,-2.,headD);
        col = lerp(col, shadeC, rim * (.19 + .12*shortEar) * smoothstep(.10,.7,height));
        col = lerp(col, u.lineC.rgb, .49 * foldLine * max(rim,1. - visible));
    } else if (!face) {
        if (part == 9) {
            float2 axis = w.b.xy - w.a.xy;
            float len = max(.001, length(axis));
            float t = saturate(dot(p - w.a.xy, axis) / (len * len));
            float across = cross2(axis, p - w.a.xy) / (len * lerp(w.a.w, w.b.w, t));
            float tailShade = smoothstep(-.35,1.,-across) * smoothstep(.05,.64,lerp(w.info.y,w.info.z,t));
            float seam = smoothstep(-2.7,.5,tailD) * smoothstep(2.,-4.,D);
            col = lerp(u.fur.rgb, shadeC, .58 * tailShade + .38 * seam);
            col = lerp(col,u.lineC.rgb,.31 * seam * cover(-tailD - 1.2,aa));
        } else {
            float cast = smoothstep(0., 4.5, tailZ-best) * smoothstep(4.8, -.3, tailD);
            col = lerp(col, u.lineC.rgb, .30 * cast * interior);
            if (part < 2) {
                float ventral = smoothstep(.18,-.8,dot(N,w.up.xyz));
                col = lerp(col,shadeC,.22 * ventral);
                col = lerp(col,u.lineC.rgb,.38 * fringe);
            }
        }
        // The near legs cast a soft shadow on the far pair.
        if (part >= 3 && part <= 7) {
            float farLeg = smoothstep(9.,-6.,best - (w.up.z * 8.));
            col = lerp(col,shadeC,.17 * farLeg);
        }
        // Short, tapered toe marks follow the local paw, including when lifted.
        if (part == 7) {
            float3 front = normalize(w.b.xyz - w.a.xyz);
            float3 side = cross(w.up.xyz, front);
            float2 toe = float2(abs(dot(normal,side)), dot(normal,w.up.xyz));
            float crease = furArc(toe, float2(.29,.10), float2(.34,-.76), -.095, .077, aa/w.b.w);
            col = lerp(col, u.lineC.rgb, .80 * crease * smoothstep(.03,.42,dot(normal,front)));
            if (w.up.z < .03 && dot(normal,w.up.xyz) < -.28) {
                float3 relative = float3(p,best) - .5 * (w.a.xyz + w.b.xyz);
                float2 pad = float2(dot(relative,side),dot(relative,front));
                col = pawPads(col, pad, aa);
            }
        }
        float leg = smoothstep(-.6,4., legZ - best);
        col = lerp(col, u.lineC.rgb, interior * leg * (.31 * smoothstep(4.,-.7,legD) + .33 * cover(legD-.58,aa)));
        float overlap = smoothstep(-4., 6., headZ - best) * smoothstep(-.07, -1.2, D);
        col = lerp(col, u.lineC.rgb, .34 * overlap * smoothstep(6., .1, headD));
        col = lerp(col, u.lineC.rgb, .69 * overlap * cover(headD - .72, aa));
    }
    if (face) {
        // Treat the ruff as one mass of fur, retaining a little of the
        // individual lock normals and a cool bounce under the chin.
        float falloff = dot(local, float2(.47,-.85));
        float edgeShade = smoothstep(-6.6, -.3, headD);
        float ruff = .39 * edgeShade * smoothstep(-.31, .74, falloff);
        float3 ivory = lerp(u.fur.rgb, ((float3)(1)), smoothstep(.54,-.65,falloff));
        col = lerp(ivory, shadeC, ruff + .17 * smoothstep(.10,1.,falloff));
        col = lerp(col, shadeC, .15 * smoothstep(.0,-.67,lux) * edgeShade);
        float pixel = aa / u.headC.w;
        float2 uv = float2(dot(hv,L), dot(hv,U0));
        float lock = furArc(uv, float2(-.18,.88), float2(-.07,.54), -.19, .022, pixel);
        lock = max(lock, furArc(uv, float2(-.07,.54), float2(.24,.83), .103, .019, pixel));
        lock = max(lock, furArc(uv, float2(.16,.66), float2(.35,.73), .085, .016, pixel));
        float fur = lock * smoothstep(.18,.72,F.z) * smoothstep(.24,.5,dot(hv,F));
        col = lerp(col, u.lineC.rgb, max(.50 * fur,.44 * curls));
        // The crown and ruff continue down the back of the skull.
        float away = smoothstep(.22,-.54,dot(hv,F));
        if (away > .01) {
            float2 back = float2(abs(uv.x), uv.y);
            float cowlick = furArc(back,float2(.36,.23),float2(.06,-.16),.15,.021,pixel);
            cowlick = max(cowlick,furArc(back,float2(.45,.08),float2(.29,-.28),.12,.019,pixel));
            float crest = furArc(uv,float2(-.29,.73),float2(.045,.32),-.14,.024,pixel);
            crest = max(crest,furArc(uv,float2(.045,.32),float2(.053,.61),.13,.02,pixel));
            crest = max(crest,furArc(uv,float2(.12,.35),float2(.32,.50),.16,.016,pixel));
            float nape = furArc(back,float2(.71,.10),float2(.79,-.41),.16,.026,pixel);
            nape = max(nape,furArc(back,float2(.63,-.23),float2(.57,-.63),.19,.02,pixel));
            float mask = smoothstep(1.01,.85,length(local)) * away;
            col = lerp(col,u.lineC.rgb,mask * (.38 * cowlick + .47 * nape + .36 * crest));
        }
        if (F.z > -.31) {
            [loop] for (int k = -1; k <= 1; k+=2) {
                float side = float(k);
                float3 axis = .85 * F + .504 * side * L + .151 * U0;
                if (axis.z > .025 && part != 13) {
                    float visible = smoothstep(.025,.07,axis.z) * smoothstep(-.31,-.22,F.z);
                    float2 g = tangentPatch(local - axis.xy * .96, axis, U0);
                    float2 cheek = float2(g.x * side, g.y);
                    float blush = smoothstep(.29,.02,length((cheek - float2(.22,-.248)) * float2(.88,1.5)));
                    col = lerp(col, float3(1.,.709,.659), .38 * blush * visible);
                    float brow = furArc(cheek, float2(-.21,.284), float2(.29,.244), .13,.021,pixel);
                    float arch = furArc(cheek, float2(.057,.401), float2(.295,.260), .105,.014,pixel);
                    col = lerp(col, u.lineC.rgb, max(.51 * brow,.35 * arch) * smoothstep(.1,.62,axis.z));
                    if (dot(g,g) < .16) {
                        float size = u.p2.w * .235;
                        float3 eye = westieEye(col, g / size, u.p1.w, int(u.p1.z), pixel / size, u.p3.y, u.eye.rgb, u.pupil.rgb);
                        col = lerp(col, eye, visible);
                    }
                }
            }
        }
        if (F.z > -.18 && snout.w > 0. && part != 13) {
            float2 v = (p - snout.xy) / snout.w;
            if (dot(v,v) < 3.4) {
                float3 smile = muzzleCoat(col,v,aa / snout.w,F,L,U0,shadeC,u.lineC.rgb,saturate(u.p2.x),saturate(u.p2.y));
                col = lerp(col,smile,smoothstep(-.18,.05,F.z) * smoothstep(-.12,.12,.95 - abs(U0.z)));
            }
        }
    }
    if (part == 13 || (face && best < u.acc.z + 1. && noseD < aa)) {
        float3 nose = noseLeather(p - u.acc.xy,L,U0,u.pupil.rgb,aa);
        col = lerp(col, nose, cover(noseD, aa) * smoothstep(-.53,-.23,F.z));
    }
    // Keep the ink legible on a pale desktop at the two smallest zooms.
    float strokeWidth = clamp(.96 / u.view.x, .96, 1.85);
    float4 stroke = lerp(edge, float4(u.outline.rgb,1), cover(D - strokeWidth, aa));
    return lerp(stroke, float4(saturate(col),1), cover(D, aa));
}
