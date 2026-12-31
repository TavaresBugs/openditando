#version 440

// Unified SDF capsule shader for OpenDitando controls:
//   - Optional capsule background fill (bgColor; set alpha=0 for overlay-only rim mode)
//   - Optional clipped progress fill on left side [0 .. progress*width] (UiDownload)
//   - Smooth 1px curved inner ring following the capsule SDF around all corners,
//     with top light edge full at y=0 fading cleanly to 0 at ~1/3 of the height,
//     plus subtle all-around inner hairline (UiButton, UiSelect trigger, UiHighlight, UiDownload).
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec4 bgColor;      // optional neutral fill (a=0 to draw rim only over an existing fill/gradient)
    vec4 fillColor;    // optional progress fill (UiDownload)
    vec4 rimParams;    // x: progress (0..1), y: topRimAlpha, z: borderAlpha, w: cornerRadius
};

float roundRectSdf(vec2 p, vec2 b, float r) {
    float rr = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

void main() {
    vec2 px = qt_TexCoord0 * itemSize;
    vec2 halfSz = itemSize * 0.5;
    vec2 local = px - halfSz;
    float r = min(rimParams.w, min(halfSz.x, halfSz.y));
    float d = roundRectSdf(local, halfSz, r);
    float cover = 1.0 - smoothstep(-0.6, 0.6, d);
    if (cover <= 0.001) {
        fragColor = vec4(0.0);
        return;
    }

    // 1. Optional base fill + SDF-clipped progress bar
    vec4 col = bgColor;
    float cutX = rimParams.x * itemSize.x;
    float progMask = 1.0 - smoothstep(cutX - 0.5, cutX + 0.5, px.x);
    if (rimParams.x > 0.001 && progMask > 0.001 && fillColor.a > 0.001) {
        float fa = fillColor.a * progMask;
        vec3 outRgb = fillColor.rgb * fa + col.rgb * col.a * (1.0 - fa);
        float outA = fa + col.a * (1.0 - fa);
        col = vec4(outA > 1e-4 ? outRgb / outA : vec3(0.0), outA);
    }

    // 2. Curved 1px inner ring following the capsule SDF around corners:
    //    inner ring peaks between d = -1.0 and d = 0.0 (strictly inside the capsule edge)
    float ring1px = smoothstep(-1.55, -0.55, d) * (1.0 - smoothstep(-0.15, 0.45, d));
    float hairline = smoothstep(-1.05, -0.35, d) * (1.0 - smoothstep(-0.05, 0.45, d));

    // Top light fades smoothly by height: full (1.0) at top edge (px.y=0), zero at ~1/3 height
    float yNorm = clamp(px.y / max(itemSize.y, 1.0), 0.0, 1.0);
    float topFade = smoothstep(0.36, 0.0, yNorm);
    // Smooth quadratic falloff so the corner curve blends gently without a hard stop
    topFade = topFade * topFade;

    float rimA = clamp(rimParams.y * topFade * ring1px + rimParams.z * hairline, 0.0, 1.0);

    // Composite premultiplied white rim over optional fill
    vec3 basePremul = col.rgb * col.a;
    vec3 outPremul = basePremul * (1.0 - rimA) + vec3(rimA);
    float outAlpha = rimA + col.a * (1.0 - rimA);
    fragColor = vec4(outPremul, outAlpha) * cover * qt_Opacity;
}
