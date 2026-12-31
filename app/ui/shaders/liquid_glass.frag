#version 440

// Literal port of Liquid Glass React's WebGL2 fragment shader to Qt 6 Quick (QSB / RHI).
// Source: https://github.com/bilalgursen/liquid-glass (MIT License)
//         https://github.com/unzoid/liquid-glass (MIT License, corners.glsl / squircleTurn)
//         Material & readability notices: Glass HQ, unzoid, ktiays (UiUi / IPR / Respring).
// Ported verbatim: squircleTurn, squircle, tabProfile, faceCover, faceLine, faceLuma,
// faceFinish, faceHairline, faceGlass tone/chroma-damped saturation curve, adaptive tint,
// chromatic dispersion split, and press glow.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;       // full ShaderEffect size in px (glass + 2*pad)
    vec2 halfSize;       // half-size of the glass body in px
    vec4 geomParams;     // x: cornerRadius, y: squircleMuch (0=roundRect, 1=squircle), z: hasBackdrop, w: isDark
    vec4 faceParams;     // x: lift, y: gain, z: curve, w: saturation (FROSTED / HYBRID / CLEAR)
    vec4 bendParams;     // x: bezelPx, y: pullStrength, z: dispSplit, w: frostMix (0=clear, 1=frosted)
    vec4 lightParams;    // x: shine, y: sheen, z: hairline, w: hairlineCap
    vec4 tintColor;      // rgb: tint color (PANEL_DARK or accent), a: tint opacity
    vec4 baseColor;      // rgb: surface under resting control when hasBackdrop == 0, a: unused
    vec4 shadowParams;   // x: offsetY, y: sigma, z: alpha, w: rimBoost (hover/focus)
    vec4 pointerParams;  // x: lightDirX, y: lightDirY, z: follow (0..1), w: pressGlow (0..1)
    vec4 accentRim;      // rgb: optional outline/rim accent, a: strength (0..1)
};

layout(binding = 1) uniform sampler2D sharpSrc;
layout(binding = 2) uniform sampler2D blurSrc;

// Literal port of engine.ts L1409-1440 (unzoid/liquid-glass corners.glsl, MIT)
vec2 squircleTurn(float s, float psi) {
    float from = 1.5707963 - 0.7853982 * s;
    if (s < 1e-3 || psi <= from) return vec2(1.0, 0.0);
    float span = 1.5707963 + atan(s) - from;
    float root = sqrt(1.0 + s * s);
    float m1 = s * root * span;
    float k1 = s * s * (-0.76417 + s * (0.00658 + s * (1.63745 - 0.77474 * s)));
    float k2 = s * s * (0.29963 + s * (-0.15395 + s * (0.60184 + 0.57503 * s)));
    float u = clamp((psi - from) / span, 0.0, 1.0);
    float v = 1.0 - u;
    float bump = u * u * v * v;
    float bumps = 2.0 * u * v * v - 2.0 * u * u * v;
    float at = 1.0 + u * u * ((3.0 - 2.0 * u) * (root - 1.0) + (u - 1.0) * m1) + k1 * bump + k2 * bump * u;
    float slope = u * (6.0 * v * (root - 1.0) + (3.0 * u - 2.0) * m1) + k1 * bumps + k2 * (bumps * u + bump);
    return vec2(at, slope / span);
}

float squircle(vec2 p, vec2 b, float r, float much) {
    r = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + r;
    float edge = max(q.x, q.y) - r;
    if (r < 1e-3) return edge;
    vec2 s = clamp(b / r - 1.0, 0.0, 0.8125 * much);
    float span = length(q);
    if (span < 1e-4 || q.y < -s.y * q.x || q.x < -s.x * q.y) return edge;
    float phi = atan(q.y, q.x);
    bool top = phi > 0.7853982;
    vec2 turn = squircleTurn(top ? s.x : s.y, top ? phi : 1.5707963 - phi);
    float slope = turn.y / turn.x;
    return max((span - r * turn.x) * inversesqrt(1.0 + slope * slope), edge);
}

float roundRectSdf(vec2 p, vec2 b, float r) {
    r = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float bodySdf(vec2 p, vec2 b, float r) {
    if (geomParams.y > 0.001) return squircle(p, b, r, geomParams.y);
    return roundRectSdf(p, b, r);
}

vec2 bodyNormal(vec2 p, vec2 b, float r) {
    float e = 0.5;
    float dx = bodySdf(p + vec2(e, 0.0), b, r) - bodySdf(p - vec2(e, 0.0), b, r);
    float dy = bodySdf(p + vec2(0.0, e), b, r) - bodySdf(p - vec2(0.0, e), b, r);
    return normalize(vec2(dx, dy) + vec2(1e-6, 0.0));
}

// Literal port of engine.ts L1240-1261
float tabProfile(float within, float band) {
    float t = clamp(within / max(band, 1e-4), 0.0, 1.0);
    return 1.0 - sqrt(t * (2.0 - t));
}

float faceCover(float d) {
    return 1.0 - smoothstep(-0.8, 0.8, d);
}

float faceLine(float d, float width) {
    float line = 7.0 * (faceCover(d - width * 0.173) + faceCover(d - width * 0.827))
               + 16.0 * faceCover(d - width * 0.5);
    return max(line / 30.0 - faceCover(d), 0.0);
}

float faceLuma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// Literal port of engine.ts L1265-1283: faceFinish
vec3 faceFinish(vec3 seen, vec2 n, float d, vec2 light, float follow) {
    if (d <= -18.0 || follow < 0.0) return seen;
    float depth = max(-d, 0.0);
    vec2 from = normalize(mix(vec2(0.0, -1.0), pointerParams.xy, follow) + vec2(1e-4, 0.0));
    float facing = follow > 0.0 ? dot(n, from) : -n.y;
    float flank = 1.0 - abs(facing);
    float bump = depth < 7.0 ? smoothstep(0.0, 7.0, depth) : 1.0 - smoothstep(7.0, 18.0, depth);
    seen *= 1.0 - 0.019 * (max(facing, 0.0) * bump + flank * (1.0 - smoothstep(5.0, 17.0, depth)));
    float shine = abs(facing * facing * facing);
    shine *= mix(1.0, facing > 0.0 ? 2.8 : 0.6, follow);
    // Subtle hover boost preserves exact geometry while responding to pointer
    float boost = 1.0 + 0.25 * shadowParams.w;
    seen += (1.0 - seen) * light.y * shine * boost * max(1.0 - depth / 6.0, 0.0);
    return min(seen + light.x * shine * boost * faceLine(-d, 1.02) / max(faceCover(d), 1e-4), vec3(1.0));
}

// Literal port of engine.ts L1286-1288: faceHairline
float faceHairline(vec3 page, vec2 n, float d, vec2 dark) {
    return faceLine(d, 0.85) * min(dark.x * mix(dark.y, 1.0, 1.0 - abs(n.y)) / max(faceLuma(page), 0.35), 0.9);
}

vec3 sampleBackdrop(vec2 uv, float frostMix) {
    vec2 cUv = clamp(uv, vec2(0.002), vec2(0.998));
    if (frostMix <= 0.001) return texture(sharpSrc, cUv).rgb;
    if (frostMix >= 0.999) return texture(blurSrc, cUv).rgb;
    return mix(texture(sharpSrc, cUv).rgb, texture(blurSrc, cUv).rgb, frostMix);
}

void main() {
    vec2 pxPos = qt_TexCoord0 * itemSize;
    vec2 local = pxPos - itemSize * 0.5;

    float r = min(geomParams.x, min(halfSize.x, halfSize.y));
    float d = bodySdf(local, halfSize, r);
    float cover = faceCover(d);
    vec2 n = bodyNormal(local, halfSize, r);

    // --- 1. Outer drop shadow (FROSTED.shadow) + faceHairline ---
    float sh = 0.0;
    if (shadowParams.z > 0.001) {
        float offY = shadowParams.x;
        float sig = max(shadowParams.y, 1.0);
        float dSh = bodySdf(local - vec2(0.0, offY), halfSize, r);
        // Gaussian-like smooth drop shadow matching FROSTED.shadow { y, sigma, alpha }
        float nearSh = 1.0 - smoothstep(-sig * 0.45, sig * 1.25, dSh);
        float dContact = bodySdf(local - vec2(0.0, offY * 0.35), halfSize, r);
        float contactSh = 1.0 - smoothstep(-1.5, max(3.5, sig * 0.35), dContact);
        sh = clamp((nearSh * 0.78 + contactSh * 0.32) * shadowParams.z, 0.0, 0.85);
        vec2 edgeDist = min(pxPos, itemSize - pxPos);
        sh *= smoothstep(0.0, 3.0, min(edgeDist.x, edgeDist.y));
    }

    vec3 pageApprox = geomParams.z > 0.5 ? texture(sharpSrc, clamp(qt_TexCoord0, vec2(0.002), vec2(0.998))).rgb : baseColor.rgb;
    float hl = faceHairline(pageApprox, n, d, lightParams.zw);
    float outsideAlpha = clamp(sh + hl * (1.0 - sh), 0.0, 1.0);
    vec4 outsideCol = vec4(0.0, 0.0, 0.0, outsideAlpha);

    if (cover <= 0.001) {
        fragColor = outsideCol * qt_Opacity;
        return;
    }

    // --- 2. Optical refraction along rim + chromatic split (engine.ts L1970-1984) ---
    float within = max(-d, 0.0);
    float halfMin = min(halfSize.x, halfSize.y);
    float pull = halfMin * bendParams.y * tabProfile(within, clamp(bendParams.x, 1.0, halfMin));

    vec3 frost;
    if (geomParams.z > 0.5) {
        vec2 uv = qt_TexCoord0;
        vec2 refrUv = uv - (n * pull) / itemSize;
        frost = sampleBackdrop(refrUv, bendParams.w);
        float parted = bendParams.z * pull / max(halfMin * bendParams.y, 1e-3);
        if (parted > 0.001) {
            vec2 redUv = uv - (n * pull * (1.0 - parted)) / itemSize;
            vec2 blueUv = uv - (n * pull * (1.0 + parted)) / itemSize;
            frost.r = sampleBackdrop(redUv, bendParams.w).r;
            frost.b = sampleBackdrop(blueUv, bendParams.w).b;
        }
    } else {
        // Resting control on flat card (0 backdrop capture): uses baseColor directly
        frost = baseColor.rgb;
    }

    // --- 3. Literal faceGlass tone & chroma-damped saturation curve (engine.ts L1638-1652) ---
    vec3 seen;
    if (faceParams.x > 0.0001) {
        float luma = faceLuma(frost);
        float most = max(max(frost.r, frost.g), frost.b);
        float chroma = most - min(min(frost.r, frost.g), frost.b);
        float saturation = faceParams.w * (1.0 - 0.38 * smoothstep(0.12, 0.72, chroma));
        seen = clamp(vec3(faceParams.x + luma * (faceParams.y - faceParams.z * luma)) + (frost - luma) * saturation, 0.0, 1.0);
    } else {
        seen = frost;
    }

    // --- 4. Adaptive tint (engine.ts L1651: PANEL_DARK / colored glass) ---
    if (tintColor.a > 0.001) {
        seen = mix(seen, clamp(tintColor.rgb * (0.75 + 0.5 * faceLuma(seen)), 0.0, 1.0), tintColor.a);
    }

    // --- 5. Literal faceFinish (inner shade, top/bottom Fresnel sheen, 1.02px specular rim) ---
    vec3 lit = faceFinish(seen, n, d, lightParams.xy, pointerParams.z);

    // Subtle full-perimeter glass edge line (1px) for crisp dark-mode boundary + optional focus/accent rim
    float rimLine = faceLine(-d, 1.0) / max(cover, 1e-4);
    float baseRim = geomParams.w > 0.5 ? 0.08 : 0.14;
    lit = min(lit + vec3(1.0) * baseRim * rimLine, vec3(1.0));
    if (accentRim.a > 0.001) {
        lit = mix(lit, accentRim.rgb, clamp(accentRim.a * rimLine * 1.15, 0.0, 0.92));
    }

    // --- 6. Press glow (engine.ts L2003-2004) ---
    if (pointerParams.w > 0.001) {
        float faceL = max(faceLuma(lit), 1e-4);
        lit *= pow(faceL, 1.0 / (1.0 + pointerParams.w * 0.55)) / faceL;
    }

    vec4 finalCol = mix(outsideCol, vec4(clamp(lit, 0.0, 1.0), 1.0), cover);
    fragColor = finalCol * qt_Opacity;
}
