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

// EarSpace in westie.rs supplies the principal stretch, the depth
// shear, and the signed depth scale of the flattened ear.
float2 earPlane(float2 v, Prim q) {
    return v + q.up.xy * (q.info.y * dot(v, q.up.xy));
}

// A quadratic stroke, tapered at both ends. The softer versions include
// the occlusion shadow that each lock casts on the undercoat.
float hairStroke(float2 p, float2 a, float2 b, float bend, float width, float aa, float softness) {
    float2 dir = b - a;
    float t = saturate(dot(p-a,dir) / max(.0001,dot(dir,dir)));
    float arch = 4. * t * (1.-t);
    float2 d = p - a - dir * t - float2(-dir.y,dir.x) * (bend * arch);
    float fine = cover(length(d) - width * arch, aa);
    float broad = cover(length(d + float2(0,width * arch)) - 3.45 * width * arch, aa + width * 1.8);
    return lerp(fine,broad,softness) * saturate(arch * 4.);
}
float furArc(float2 p, float2 a, float2 b, float bend, float width, float aa) {
    return hairStroke(p,a,b,bend,width,aa,0.);
}
float feather(float2 p, float2 a, float2 b, float bend, float width, float aa) {
    return hairStroke(p,a,b,bend,width,aa,.4);
}

// Coordinates on a patch attached to the head. A shallow curve toward
// the viewer keeps the eye rounded at three quarters and narrow in profile.
float2 tangentPatch(float2 v, float3 axis, float3 up) {
    float3 normal = normalize(axis + float3(0,0,.34 * smoothstep(.06,.53,axis.z)));
    float3 east = normalize(cross(up,normal));
    float3 north = cross(normal,east);
    return float2(cross2(v,north.xy),cross2(east.xy,v)) / max(.04,normal.z);
}

float3 westieEye(float3 fur, float2 g, float2 focus, float opening, int mode, float aa, float pupil, float3 iris, float3 ink) {
    const float3 white = float3(1,1,1);
    if (mode != 0 || opening < .19) {
        float y = g.y * (mode == 1 ? 1.0 : -1.0);
        float d = abs(y - .28 + .54 * g.x * g.x) - .16;
        return lerp(fur, ink, cover(max(d, abs(g.x) - .89), aa));
    }
    g.y /= lerp(.22, 1., opening);
    float r = length(g * float2(.97, 1.068 + .18 * g.x * g.x));
    float rim = smoothstep(.15, -.73, g.y) * smoothstep(1., .85, r);
    float3 eye = lerp(ink, iris, .986 * rim);
    float amber = furArc(g,float2(-.64,-.462),float2(.18,-.826),-.15,.071,aa);
    eye = lerp(eye,float3(.828,.567,.318),.58 * amber);
    float3 glass = float3(.079,.055,.068) + float3(.138,.125,.157) * smoothstep(.02, .87, g.y);
    // Keep the dark limbal ring planted in its socket. The corneal
    // reflections drift much less than the pupil as the dog looks around.
    float2 offset = focus * float2(.182,.124);
    eye = lerp(eye, glass, cover(length(g - float2(.0,.09) - offset) - pupil, aa));
    float2 sheen = g - .51 * offset;
    float gleam = cover(length(sheen - float2(-.27,.34)) - max(.245,.51 * aa), aa);
    float spark = cover(length(sheen - float2(.34,-.31)) - .103, aa);
    eye = lerp(eye, white, max(gleam, .95 * spark));
    float rimShadow = smoothstep(1.43, .83, length(g + float2(0,.10)));
    fur = lerp(fur, float3(.48,.36,.31), .334 * rimShadow);
    return lerp(fur, eye, cover(r - 1., aa));
}

float lipCurve(float x) {
    return -.038 - .105 * sin(min(x * 5.6, 3.14)) + .147 * smoothstep(.48,.78,x);
}

float3 westieSmile(float3 fur, float2 j, float2 nose, float side, float k, float tongue, float aa) {
    float x = abs(j.x);
    float top = lipCurve(x);
    // The far corner of the mouth turns behind the muzzle. Slide its
    // junction with the nose to the visible edge of the upper lip.
    float wrap = smoothstep(.409,.829,abs(side));
    float s = -sign(side);
    float join = .419 * wrap;
    float end = lerp(.71,.422,smoothstep(.315,.749,abs(side)));
    float lip = max(abs(j.y - top) - .048 * (1. - smoothstep(.46,.71,x)), x - .71);
    lip = max(lip,s * j.x - end);
    float2 base = float2(s * join,lipCurve(join));
    float seam = cone(j,base,nose,.043,.052);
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
float3 muzzleCoat(float3 col, float2 v, float2 nose, float fw, float3 F, float3 L, float3 U0, float3 shadeC, float3 lineColor, float mouth, float tongue) {
    float side = L.z;
    float3 facing = normalize(F + .72 * side * L);
    float2 anchor = F.xy * (.967 - .478 * side * side) + .26 * side * L.xy;
    float2 j = tangentPatch(v - anchor, facing, U0);
    float2 cheek = float2(abs(j.x), j.y);
    float padD = length((cheek - float2(.44,-.066)) * float2(.93,1.)) - .65;
    float beard = smoothstep(.33, -.12, padD) * smoothstep(-.44, .014, padD);
    float low = smoothstep(.40,-.50,j.y);
    float shown = smoothstep(.04,.68,F.z);
    col = lerp(col, shadeC, .59 * beard * low);
    col = lerp(col, ((float3)(1)), .78 * smoothstep(.021,-.27,padD));
    // The two whisker pads sweep out from underneath the nose. Keep
    // the smile and a soft lower lip visible between them in profile.
    float whisker = feather(cheek,float2(.435,.374),float2(1.139,-.263),.202,.035,fw);
    float barb = furArc(cheek,float2(1.139,-.263),float2(.996,-.162),-.074,.019,fw);
    float lower = feather(cheek,float2(.98,-.284),float2(.65,-.689),.128,.03,fw);
    float whisk = max(max(whisker,barb),lower);
    whisk = max(whisk,furArc(cheek,float2(.712,-.522),float2(.427,-.71),.097,.021,fw));
    float bridge = furArc(j,float2(-.398,.63),float2(.26,.632),.085,.028,fw);
    col = lerp(col, lineColor, .449 * max(whisk,bridge) * shown);
    float strand = furArc(cheek,float2(.655,.358),float2(1.061,.006),.17,.021,fw);
    strand = max(strand,furArc(cheek,float2(.77,-.564),float2(.553,-.806),.183,.018,fw));
    col = lerp(col,lineColor,.265 * strand * shown * smoothstep(.106,.043,fw));
    float chin = feather(cheek,float2(.06,-.935),float2(.527,-.757),-.126,.025,fw);
    col = lerp(col,lineColor,.31 * chin * shown);
    j.x += .10 * L.y * smoothstep(-.2,-.61,j.y);
    float2 bridgeTop = tangentPatch(nose - anchor, facing, U0);
    float3 lips = westieSmile(col, j, bridgeTop, side, mouth, tongue, fw);
    // As the snout turns away, the cheek passes in front of the smile
    // from below, instead of making the whole mouth translucent.
    float turn = smoothstep(.058,-.184,F.z);
    float edge = lerp(-1.38,.84,turn) + .46 * j.x * side - .38 * j.x * j.x;
    float visible = smoothstep(edge - fw,edge + .061 + fw,j.y);
    return lerp(col,lips,visible * smoothstep(1.23,1.04,length(v)));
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

// Work in the real ear plane. The pinna is an open, warm shell on
// the front and a pale, folded ridge on the back, including in profile.
float3 earCoat(float3 fur, Prim w, float3 hit, float3 N, float3 inner, float3 shadeC, float3 lineC, float aa) {
    float3 axis = w.b.xyz - w.a.xyz;
    float len = length(axis);
    axis /= len;
    float3 facing = w.up.xyz;
    float3 across = sign(w.info.w) * cross(axis, facing);
    float3 v = hit - w.a.xyz;
    float h = dot(v,axis) / len;
    float x = dot(v,across);
    float2 g = float2(x, h * 18.);
    float front = smoothstep(-.11,.38,facing.z) * smoothstep(-.21,.24,dot(facing,N));
    float root = smoothstep(.47, .06, h);
    float edge = smoothstep(-1.8,-.25,abs(x) - (8.55 - 6.76 * h));

    float3 wool = lerp(fur, shadeC, root * .22 + .23 * edge);
    float shade = smoothstep(-2.7,2.5,x) * smoothstep(.85,.28,h);
    wool = lerp(wool, shadeC, .218 * shade);
    float heel = feather(g,float2(5.36,5.86),float2(.39,17.1),-.041,.72,aa);
    float rib = furArc(g,float2(-4.64,6.34),float2(-.42,17.8),.082,.57,aa);
    wool = lerp(wool,lineC,max(.47 * heel,.36 * rib) * (1. - .6 * front));
    float rim = smoothstep(-.38,.72,abs(x) - (8.44 - 6.84*h));
    wool = lerp(wool,lineC,.46 * rim * smoothstep(.15,.55,h));

    // The outer rim folds over the cup. Leave a little white hair at
    // its base, graduating from muted rose to light peach at the tip.
    float width = 7.14 - 6.89 * h;
    float dx = x + .48 * (1. - h);
    float opening = max(abs(dx) - width, g.y - 17.71);
    float rootLine = 6.14 - .14 * dx + .071 * dx * dx;
    opening = -smin(-opening, g.y - rootLine, 1.35);
    float3 cup = lerp(inner, float3(1.,.858,.772), smoothstep(.39,1.18,h));
    cup = lerp(cup, float3(.70,.34,.36), .46 * smoothstep(.45,-1.,dx) * smoothstep(.93,.28,h));
    float fold = furArc(g,float2(.63,16.85),float2(3.45,6.),.032,1.09,aa);
    float gleam = furArc(g,float2(-.55,16.5),float2(-3.72,7.85),-.058,.58,aa);
    cup = lerp(cup, float3(1.,.888,.823), max(.71 * fold, .46 * gleam));
    float tuft = furArc(g,float2(3.7,4.1),float2(1.44,9.2),.19,1.32,aa);
    tuft = max(tuft,furArc(g,float2(-2.7,4.16),float2(.8,8.),-.208,1.38,aa));
    float lining = cover(opening,aa) * front * (1. - tuft);
    // The short pinna emerges through the softer hair of the crown.
    float3 base = lerp(float3(1.,.991,.982), shadeC, .09 * edge);
    return lerp(base,lerp(wool,cup,lining),smoothstep(.12,.415,h));
}

float4 westie(float2 at) {
    float aa = 1.05 / u.view.x;
    float2 p = float2(at.x, u.view.y - at.y) / u.view.x;
    float D = 1e3, S = 1e3, contact = 1e3, best = -1e4, nearest = 1e3;
    float headD = 1e3, headZ = -1e4, noseD = 1e3;
    float curls = 0., fringe = 0.;
    float earShade = 0., earZ = -1e4;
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
        // The coat sits on top of the same solid volumes. Let those
        // volumes cast the floor shadow once, and skip individual locks
        // outside the soft joins, stroke and glow.
        bool trim = ((id == 2 || id == 14) && q.info.y != 0.) || (id < 2 && q.info.w != 0.);
        if (trim) {
            float2 low = min(q.a.xy - q.a.w, q.b.xy - q.b.w) - 13.;
            float2 high = max(q.a.xy + q.a.w, q.b.xy + q.b.w) + 13.;
            if (any(p < low) || any(p > high)) continue;
        }
        Prim shape = q;
        float2 coord = p;
        if (id == 8) {
            float3 axis = q.b.xyz - q.a.xyz;
            coord = earPlane(p - q.a.xy, q);
            shape.a.xyz = float3(0,0,0);
            shape.b.xy = earPlane(axis.xy, q);
            shape.b.z = abs(q.info.w) * (axis.z + q.info.z * dot(axis.xy,q.up.xy));
        }
        float d = cone(coord, shape.a.xy, shape.b.xy, q.a.w, q.b.w);
        if (id == 8) {
            float2 axis = shape.b.xy;
            float t = saturate(dot(coord,axis) / max(.0001, dot(axis,axis)));
            float2 radial = coord - t * axis;
            d *= max(.001,length(radial)) / max(.001,length(earPlane(radial,q)));
            if (d < 4.) {
                float shade = smoothstep(4.,-.2,d) * smoothstep(.15,.62,t);
                earShade = max(earShade,shade);
                earZ = max(earZ,lerp(q.a.z,q.b.z,t));
            }
        }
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
        // A compact jacket and longer furnishings. Anchor the root high
        // on the shoulder so the stroke follows it into a play bow.
        if (id < 2 && q.info.w != 0. && q.info.z > .08 && d < 6.) {
            bool shortHair = q.info.y < 0.;
            float2 root = q.a.xy + q.up.xy * (id == 0 ? 5.7 : 3.1);
            float2 tip = q.b.xy + q.up.xy * .76;
            float bend = q.info.w * ((id == 1 && !shortHair) ? -.194 : .17);
            float start = shortHair ? .12 : .25;
            float mark = feather(p,lerp(root,tip,start),lerp(root,tip,.92),bend,.515,aa);
            if (q.info.y > .8 || (id == 1 && shortHair))
                mark = max(mark,.72 * furArc(p,root + q.up.xy * 1.8,lerp(root,tip,.55) + 3.4 * q.up.xy,bend,.45,aa));
            fringe = max(fringe, mark * smoothstep(.08,.76,q.info.z));
        }
        // Accents are attached to the three overlapping fans of hair:
        // the back of the head, the cheeks and the lower whiskers.
        if ((id == 2 || id == 14) && q.info.w != 0. && q.info.y != 3. && d < 3.) {
            float side = q.info.w;
            float2 outward = side * u.headL.xy;
            float2 up = u.headU.xy;
            bool rear = q.info.y < 0.;
            bool whisker = q.info.y > 3.;
            float forward = rear ? -.81 : .81;
            float visibility = smoothstep(.10,.76, u.headF.z * forward + side * u.headL.z * .63);
            float height = dot(q.b.xyz - u.headC.xyz, u.headU.xyz);
            // Longer guard hairs cover the short undercoat in pairs.
            float longLock = smoothstep(1.48,1.18,q.b.w);
            float2 root = lerp(q.a.xy,q.b.xy, .48 - .36 * longLock);
            float2 tip = q.b.xy + q.b.w * (.56 * outward - .38 * up);
            root += (2.83 - .07 * height) * up;
            root += (rear ? -3.4 : 5.1) * u.headF.xy;
            if (whisker) root += 1.4 * outward - 2.5 * up;
            float width = .38 + .12 * longLock;
            float bend = side * (rear ? -.154 : .176);
            float mark = feather(p,root,tip,bend,width,aa);
            curls = max(curls, visibility * mark * (.57 + .43 * longLock));
        }
        if (id == 12) snout = q.a;
        if (id == 13) noseD = smin(noseD, d, .66);
        if (d < 0.) {
            float4 hit = coatSurface(shape, coord);
            if (id == 8) {
                float depth = abs(q.info.w);
                hit.w = q.a.z + hit.w / depth - q.info.z * dot(p - q.a.xy,q.up.xy);
                hit.z *= depth;
                hit.xyz = normalize(float3(earPlane(hit.xy,q) + q.up.xy * (q.info.z * hit.z), hit.z));
            }
            float weight = smoothstep(-2.6, 2.6, hit.w - best);
            blendN = lerp(blendN, hit.xyz, weight);
            if (hit.w > best) {
                best = hit.w;
                win = i;
                normal = hit.xyz;
            }
        }
        if (!trim) {
            float2 groundScale = float2(1., 2.1);
            float ground = cone(p * groundScale, q.sh.xy * groundScale, q.sh.zw * groundScale, .85*q.a.w, .85*q.b.w);
            S = smin(S, ground, 6.);
            if (id == 7) contact = min(contact, ground + 13. * smoothstep(6.,21.,q.info.w));
        }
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
    float3 hv = float3(.938 * local, sqrt(max(0.,1. - .88 * dot(local, local))));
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
        col = earCoat(col, w, float3(p, best), N, u.inner.rgb, shadeC, u.lineC.rgb, aa);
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
                col = lerp(col,u.lineC.rgb,.39 * fringe);
            }
        }
        // The near legs cast a soft shadow on the far pair.
        if (part >= 3 && part <= 7) {
            float farLeg = smoothstep(.11,-.91,w.info.y);
            col = lerp(col,shadeC,.45 * farLeg);
            if (part == 4 || part == 6) {
                float2 bone = w.a.xy - w.b.xy;
                float len = max(.001,length(bone));
                float2 axis = bone / len;
                float2 off = p - w.b.xy;
                float2 g = float2(abs(cross2(off,axis)),dot(off,axis)) / w.b.w;
                float tuft = feather(g,float2(.47,1.24),float2(.79,.31),.14,.066,aa/w.b.w);
                col = lerp(col, u.lineC.rgb,.31 * tuft * smoothstep(2.,8.,len));
            }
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
        // A broad ivory dome over a cooler layer of short, dense hair.
        // Keep the large gradients legible even at minimum desktop size.
        float falloff = dot(local, float2(.44,-.82));
        float edgeShade = smoothstep(-6.8, -.3, headD);
        float ruff = .39 * edgeShade * smoothstep(-.47, .69, falloff);
        float low = smoothstep(.05,1.16,falloff);
        float3 ivory = lerp(u.fur.rgb, ((float3)(1)), smoothstep(.77,-.35,falloff));
        float shade = .18 * smoothstep(.23,-.63,lux);
        col = lerp(ivory, shadeC, ruff + .198 * low + shade);
        // Only a visible pinna can cast a shadow over the crown.
        float cast = smoothstep(-4.,4.,earZ-best) * earShade;
        col = lerp(col,u.lineC.rgb,.19 * cast);
        float pixel = aa / u.headC.w;
        float detail = smoothstep(.89,2.2,u.view.x);
        // The painted parting sits on the domed core. It must not kink
        // across the seam where two locks of hair reach different depths.
        float2 uv = float2(dot(hv,L), dot(hv,U0));
        if (F.z > .04) {
            // An off-centre part and fine guard hairs sweeping down over
            // the brows. At desktop scale only the wider tufts remain.
            float fore = feather(uv,float2(-.167,.95),float2(-.112,.586),-.212,.019,pixel);
            fore = max(fore,feather(uv,float2(-.112,.586), float2(.316,.889), .206, .021, pixel));
            fore = max(fore,feather(uv,float2(.134,.678),float2(.421,.728),.153,.014,pixel));
            fore = max(fore,furArc(uv,float2(-.225,.675),float2(-.492,.717),-.174,.016,pixel));
            float guard = furArc(uv,float2(.102,.944),float2(-.021,.738),-.11,.012,pixel);
            guard = max(guard,furArc(uv,float2(.143,.664),float2(.305,.764),.228,.012,pixel));
            guard = max(guard,furArc(uv,float2(-.265,.777),float2(-.427,.822),-.153,.011,pixel));
            float visor = smoothstep(.04,.66,F.z) * smoothstep(.19,.51,dot(hv,F));
            col = lerp(col, u.lineC.rgb, (.353 * fore + .275 * detail * guard) * visor);
        }
        col = lerp(col, u.lineC.rgb, .47 * curls);
        // On the back the coat divides at the crown, sweeping down
        // around the ears before it meets the longer hair of the neck.
        if (F.z < .23) {
            float2 back = float2(abs(uv.x), uv.y);
            float parting = feather(uv,float2(-.295,.939),float2(.077,.585),-.104,.025,pixel);
            parting = max(parting,feather(uv,float2(.077,.585),float2(.191,.86),.155,.019,pixel));
            parting = max(parting,furArc(uv,float2(-.22,.645),float2(-.435,.755),-.14,.016,pixel));
            float nape = feather(back,float2(.038,.524),float2(.53,.197),-.147,.023,pixel);
            nape = max(nape,furArc(back,float2(.53,.197),float2(.466,.39),.121,.015,pixel));
            nape = max(nape,feather(back,float2(.34,.206),float2(.027,-.205),.114,.022,pixel));
            nape = max(nape,furArc(back,float2(.433,.057),float2(.318,-.213),.154,.016,pixel));
            float wrap = smoothstep(.23,-.62,F.z) * smoothstep(.09,-.56,dot(hv,F));
            col = lerp(col,u.lineC.rgb,wrap * max(.35 * nape,.41 * parting));
        }
        if (F.z > -.31) {
            [loop] for (int k = -1; k <= 1; k+=2) {
                float side = float(k);
                float3 axis = .85 * F + .504 * side * L + .151 * U0;
                if (axis.z > .115 && part != 13) {
                    float hidden = max(smoothstep(.337,.121,axis.z),smoothstep(.018,-.262,F.z));
                    float2 g = tangentPatch(local - axis.xy * .96, axis, U0);
                    float2 cheek = float2(g.x * side, g.y);
                    float edge = .39 - .54 * hidden - cheek.x - 1.74 * cheek.y * cheek.y;
                    float visible = smoothstep(-.062 - pixel,.099 + pixel,edge) * smoothstep(.659,.288,hidden);
                    float blush = smoothstep(.29,.02,length((cheek - float2(.22,-.248)) * float2(.88,1.5)));
                    col = lerp(col, float3(1.,.709,.659), .38 * blush * visible);
                    float2 focus = float2(u.headL.w,u.headU.w);
                    cheek.y -= .041 * focus.y - .115 * side * u.headF.w;
                    float lift = smoothstep(.15,.55,axis.z) * (1.-hidden);
                    float brow = feather(cheek, float2(-.246,.259), float2(.387,.20), .164,.024,pixel);
                    float arch = furArc(cheek, float2(-.026,.426), float2(.356,.246), .114,.016,pixel);
                    float ledge = furArc(cheek, float2(-.216,.248), float2(.379,.205), .126,.073,pixel+.072);
                    float down = furArc(cheek, float2(.386,.20),float2(.255,.241),-.063,.012,pixel);
                    col = lerp(col, shadeC, .54 * ledge * lift);
                    col = lerp(col, u.lineC.rgb, max(max(.46 * brow,.29 * arch),.36 * down) * lift);
                    if (dot(g,g) < .16) {
                        float size = u.p2.w * .235;
                        float3 eye = westieEye(col, g / size, focus, u.p1.w, int(u.p1.z), pixel / size, u.p3.y, u.eye.rgb, u.pupil.rgb);
                        col = lerp(col, eye, visible);
                    }
                }
            }
        }
        if (F.z > -.18 && snout.w > 0. && part != 13) {
            float2 v = (p - snout.xy) / snout.w;
            if (dot(v,v) < 3.4) {
                float3 smile = muzzleCoat(col,v,(u.acc.xy - snout.xy) / snout.w,aa / snout.w,F,L,U0,shadeC,u.lineC.rgb,saturate(u.p2.x),saturate(u.p2.y));
                col = lerp(col,smile,smoothstep(-.12,.12,.95 - abs(U0.z)));
            }
        }
    }
    if (part == 13 || (face && best < u.acc.z + .64 && noseD < aa)) {
        float3 nose = noseLeather(p - u.acc.xy,L,U0,u.pupil.rgb,aa);
        col = lerp(col, nose, cover(noseD, aa));
    }
    // Keep the ink legible on a pale desktop at the two smallest zooms.
    float strokeWidth = clamp(.96 / u.view.x, .96, 1.85);
    float4 stroke = lerp(edge, float4(u.outline.rgb,1), cover(D - strokeWidth, aa));
    return lerp(stroke, float4(saturate(col),1), cover(D, aa));
}
