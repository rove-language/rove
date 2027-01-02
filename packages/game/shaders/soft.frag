// Light that bounces from thing to thing, and how open each spot is: a few
// short rays for each, a little different in every picture, kept and mixed.
in vec2 v_uv;
uniform mat4 u_back, u_view, u_was;
uniform highp sampler2D u_deep, u_last_deep;
uniform sampler2D u_scene, u_before;
uniform vec4 u_seen;
layout(location = 0) out vec4 o_color;
vec3 place(vec2 uv) {
    vec4 p = u_back * vec4(vec3(uv, texture(u_deep, uv).r) * 2. - 1., 1.);
    return p.xyz / p.w;
}
void main() {
    float deep = texture(u_deep, v_uv).r;
    if (deep >= 1.) { o_color = vec4(0., 0., 0., 1.); return; }
    vec3 at = place(v_uv);
    vec2 px = u_size.zw * 2.;
    vec3 r = place(v_uv + vec2(px.x, 0.)) - at, l = at - place(v_uv - vec2(px.x, 0.));
    vec3 u = place(v_uv + vec2(0., px.y)) - at, b = at - place(v_uv - vec2(0., px.y));
    vec3 n = normalize(cross(dot(r, r) < dot(l, l) ? r : l, dot(u, u) < dot(b, b) ? u : b));
    float far = length(at - u_eye.xyz);
    vec3 t = normalize(abs(n.y) < .9 ? cross(n, vec3(0, 1, 0)) : cross(n, vec3(1, 0, 0))), s_ = cross(n, t);
    vec4 sum = vec4(0.);
    vec2 seed = hash2(gl_FragCoord.xy + mod(u_weather.z, 64.) * vec2(17.3, 9.1));
    for (int i = 0; i < 6; i++) {
        vec2 q = fract(seed + vec2(float(i) * .61803, float(i) * .75488));
        float turn = q.x * 6.283, out_ = sqrt(q.y);
        vec3 d = (t * cos(turn) + s_ * sin(turn)) * out_ + n * sqrt(1. - q.y);
        float step_ = .09 + far * .006, went = step_ * (.4 + fract(seed.x * 7. + float(i) * .37));
        float open = 1.;
        for (int k = 0; k < 8; k++) {
            vec4 p = u_view * vec4(at + n * (.02 + far * .003) + d * went, 1.);
            if (p.w < .15) break;
            vec2 uv = p.xy / p.w * .5 + .5;
            if (uv.x < 0. || uv.x > 1. || uv.y < 0. || uv.y > 1.) break;
            float gap = p.w - metres(texture(u_deep, uv).r);
            if (gap > .004 * p.w && gap < step_ * 1.8 + .1) {
                vec3 c = texture(u_scene, uv).rgb;
                sum.rgb += c / (1. + max(c.r, max(c.g, c.b)) * .12);
                open = smoothstep(.3, 5., went) * .8;
                break;
            }
            step_ *= 1.5;
            went += step_;
        }
        sum.a += open;
    }
    sum /= 6.;
    sum.rgb *= .9;
    // What was worked out before, if this spot was in the last picture.
    vec4 w = u_was * vec4(at, 1.);
    vec2 old = w.xy / w.w * .5 + .5;
    float keep = 0.;
    if (u_seen.x > .5 && w.w > .15 && old.x > 0. && old.x < 1. && old.y > 0. && old.y < 1.)
        keep = .93 * (1. - smoothstep(.02, .06, abs(metres(texture(u_last_deep, old).r) - w.w) / w.w));
    o_color = mix(sum, texture(u_before, old), min(keep, 1. - 1. / (1. + u_weather.z)));
}
