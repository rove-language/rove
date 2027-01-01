#ifndef LITE
// The last picture, for what a place mirrors, for the light it gets from what's
// around it, and for the small shadows right where things meet.
uniform sampler2D u_last, u_soft;
uniform highp sampler2D u_last_deep;
uniform mat4 u_was; // from the world to the last picture
uniform vec4 u_seen; // 1 if there's a last picture, 1 to follow mirrors, 1 for small shadows, 0
float dither(float n) { return fract(52.9829189 * fract(dot(gl_FragCoord.xy + n * 5.588238, vec2(.06711056, .00583715)))); }
// Goes from a place along d until something is in the way. Where on the
// screen that is, and in z how far it went, or -1 when nothing was hit.
vec3 follow(vec3 at, vec3 d, float step_, float grow, int steps, float thick) {
    float went = step_ * dither(1.), before = 0., hidden = 0.;
    bool behind = false;
    for (int i = 0; i < 32; i++) {
        if (i >= steps) break;
        vec4 s = u_was * vec4(at + d * went, 1.);
        if (s.w < .15) break;
        vec2 uv = s.xy / s.w * .5 + .5;
        if (uv.x < 0. || uv.x > 1. || uv.y < 0. || uv.y > 1.) break;
        float gap = s.w - metres(texture(u_last_deep, uv).r);
        if (gap > .002 * s.w && !behind) {
            float low = before, high = went, left = gap; // closer in
            vec2 best = uv;
            for (int k = 0; k < 6; k++) {
                float mid = (low + high) * .5;
                s = u_was * vec4(at + d * mid, 1.);
                uv = s.xy / s.w * .5 + .5;
                float g = s.w - metres(texture(u_last_deep, uv).r);
                if (g > 0.) { high = mid; left = g; best = uv; } else low = mid;
            }
            if (left < .03 + thick * (high * .03 + step_ * .06)) return vec3(best, high);
            behind = true; // went behind something: its back isn't in the picture
            if (gap < 12.) hidden = 1.;
        } else if (gap <= 0.) behind = false;
        before = went;
        step_ *= grow;
        went += step_;
    }
    return vec3(hidden, 0., -1.);
}
// What's mirrored along r: the last picture where it was on it, or else the air.
vec3 mirrored(vec3 at, vec3 n, vec3 r, float rough, float far, vec3 air_) {
    if (u_seen.y < .5) return air_;
    vec3 hit = follow(at + n * (.02 + far * .002), r, .1 + far * .006, 1.19, 24, 1.6);
    if (hit.z < 0.) return air_ * (1. - .8 * hit.x);
    vec2 rim = smoothstep(vec2(0.), vec2(.1), hit.xy) * smoothstep(vec2(0.), vec2(.1), 1. - hit.xy);
    // A rough mirror blurs what's further off, mostly up and down.
    float wide = rough * hit.z / (far + hit.z) * .35;
    vec3 sum = vec3(0.);
    for (int i = 0; i < 6; i++) {
        float k = (float(i) + dither(3.)) / 6. - .5;
        sum += min(texture(u_last, hit.xy + vec2((dither(5. + float(i)) - .5) * .3, k) * wide).rgb, vec3(12.));
    }
    return mix(air_, sum / 6., rim.x * rim.y);
}
// Light that reaches a place from what's around it, and in w how open it is.
vec4 around_here(vec3 at) {
    if (u_seen.x < .5) return vec4(0., 0., 0., 1.);
    vec4 s = u_was * vec4(at, 1.);
    vec2 uv = s.xy / s.w * .5 + .5;
    if (s.w < .15 || uv.x < 0. || uv.x > 1. || uv.y < 0. || uv.y > 1.) return vec4(0., 0., 0., 1.);
    float off = abs(metres(texture(u_last_deep, uv).r) - s.w);
    return mix(texture(u_soft, uv), vec4(0., 0., 0., 1.), smoothstep(.04, .12, off / s.w));
}
#endif
