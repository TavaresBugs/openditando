#version 440

// Single-pass GPU year-of-days heatmap renderer.
// Draws all 53x7 rounded cells from a 53x7 level texture (0..4 activity, 5 future/hidden).
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec4 gridParams;   // x: weeks, y: cellSize, z: colStep, w: rowStep
    vec4 accentColor;  // rgb: theme.accent, a: cornerRadius
    vec4 emptyColor;   // rgba: level 0 fill
};

layout(binding = 1) uniform sampler2D levelTex;

float roundRectSdf(vec2 p, vec2 b, float r) {
    float rr = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

void main() {
    vec2 px = qt_TexCoord0 * itemSize;
    float col = floor(px.x / gridParams.z);
    float row = floor(px.y / gridParams.w);
    if (col < 0.0 || col >= gridParams.x || row < 0.0 || row >= 7.0) {
        fragColor = vec4(0.0);
        return;
    }

    float cellX = floor(col * gridParams.z + 0.5);
    float cellY = row * gridParams.w;
    float halfCell = gridParams.y * 0.5;
    vec2 local = px - vec2(cellX + halfCell, cellY + halfCell);
    float d = roundRectSdf(local, vec2(halfCell), accentColor.a);
    float cover = 1.0 - smoothstep(-0.6, 0.6, d);
    if (cover <= 0.001) {
        fragColor = vec4(0.0);
        return;
    }

    vec2 uv = vec2((col + 0.5) / gridParams.x, (row + 0.5) / 7.0);
    float lv = floor(texture(levelTex, uv).r * 5.0 + 0.5);
    if (lv >= 4.5) {
        fragColor = vec4(0.0);
        return;
    }

    vec4 colOut;
    if (lv < 0.5) {
        colOut = emptyColor;
    } else {
        float a = lv < 1.5 ? 0.28 : (lv < 2.5 ? 0.50 : (lv < 3.5 ? 0.75 : 1.0));
        colOut = vec4(accentColor.rgb, a);
    }
    float outA = colOut.a * cover * qt_Opacity;
    fragColor = vec4(colOut.rgb * outA, outA);
}
