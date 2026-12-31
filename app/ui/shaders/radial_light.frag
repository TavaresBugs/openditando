#version 440

// Lightweight GPU radial spotlight following the pointer inside a capsule button
// Matches meio-termo-8d2a.html: radial-gradient(70px circle at var(--x) var(--y), rgba(255,255,255,.17), transparent 70%)
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec2 pointerPos;   // px inside button
    vec4 lightColor;   // rgb + max alpha
    float radiusPx;
    float cornerRadius;
};

float roundRectSdf(vec2 p, vec2 b, float r) {
    float rr = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

void main() {
    vec2 px = qt_TexCoord0 * itemSize;
    vec2 halfSz = itemSize * 0.5;
    float d = roundRectSdf(px - halfSz, halfSz, cornerRadius);
    float mask = 1.0 - smoothstep(-0.7, 0.7, d);
    float dist = length(px - pointerPos);
    float glow = (1.0 - smoothstep(0.0, radiusPx, dist));
    glow = glow * glow;
    float a = glow * lightColor.a * mask * qt_Opacity;
    fragColor = vec4(lightColor.rgb * a, a);
}
