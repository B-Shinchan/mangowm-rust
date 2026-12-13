#version 100
//_DEFINES_
#ifdef EXTERNAL
#extension GL_OES_EGL_image_external : require
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
precision mediump float;
varying vec2 v_coords;
uniform float alpha;
uniform vec2 step_uv;
uniform vec4 grading;
#ifdef DEBUG_FLAGS
uniform float tint;
#endif

// A symmetric Gaussian approximation, sampling only the wallpaper texture.
// Clamping to the edge avoids wraparound on outputs with no outer gap.
vec4 tap(vec2 delta) {
    return texture2D(tex, clamp(v_coords + delta * step_uv, 0.0, 1.0));
}
void main() {
    vec4 sum = vec4(0.0);
    for (int j = -2; j <= 2; j++) {
        float wy = (j == 0) ? 6.0 : (abs(float(j)) == 1.0 ? 4.0 : 1.0);
        for (int i = -2; i <= 2; i++) {
            float wx = (i == 0) ? 6.0 : (abs(float(i)) == 1.0 ? 4.0 : 1.0);
            sum += tap(vec2(float(i), float(j))) * (wx * wy / 256.0);
        }
    }
#ifdef NO_ALPHA
    sum.a = 1.0;
#endif
    float luma = dot(sum.rgb, vec3(0.2126, 0.7152, 0.0722));
    vec3 rgb = mix(vec3(luma), sum.rgb, grading.z);
    rgb = ((rgb - 0.5 * sum.a) * grading.y + 0.5 * sum.a) * grading.x;
    float noise = fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584))));
    rgb += (noise - 0.5) * grading.w * sum.a;
    gl_FragColor = vec4(clamp(rgb, vec3(0.0), vec3(sum.a)), sum.a) * alpha;
#ifdef DEBUG_FLAGS
    gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.0, 0.5, 0.0), tint * 0.2);
#endif
}
