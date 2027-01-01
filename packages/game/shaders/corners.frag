// Corners and creases get less light from around: how much, for each spot.
in vec2 v_uv;
uniform mat4 u_back, u_view;
uniform highp sampler2D u_deep;
layout(location = 0) out vec4 o_color;
vec3 place(vec2 uv) {
    vec4 p = u_back * vec4(vec3(uv, texture(u_deep, uv).r) * 2. - 1., 1.);
    return p.xyz / p.w;
}
void main() {
    float deep = texture(u_deep, v_uv).r;
    if (deep >= 1.) { o_color = vec4(1.); return; }
    vec3 at = place(v_uv);
    vec2 px = u_size.zw * 2.;
    vec3 r = place(v_uv + vec2(px.x, 0.)) - at, l = at - place(v_uv - vec2(px.x, 0.));
    vec3 u = place(v_uv + vec2(0., px.y)) - at, b = at - place(v_uv - vec2(0., px.y));
    vec3 n = normalize(cross(dot(r, r) < dot(l, l) ? r : l, dot(u, u) < dot(b, b) ? u : b));
    float far = length(at - u_eye.xyz);
    float reach = .55 + far * .018;
    float turn = hash1(gl_FragCoord.xy) * 6.283, sum = 0.;
    for (int i = 0; i < 10; i++) {
        float k = (float(i) + .5) / 10., a = turn + float(i) * 2.4;
        float up = 1. - k * .85, out_ = sqrt(1. - up * up);
        vec3 tangent = normalize(abs(n.y) < .9 ? cross(n, vec3(0, 1, 0)) : cross(n, vec3(1, 0, 0)));
        vec3 q = at + (tangent * cos(a) * out_ + cross(n, tangent) * sin(a) * out_ + n * (up + .08)) * reach * mix(.15, 1., k);
        vec4 s = u_view * vec4(q, 1.);
        vec2 uv = s.xy / s.w * .5 + .5;
        vec3 hit = place(uv);
        float gap = length(q - u_eye.xyz) - length(hit - u_eye.xyz);
        sum += step(.02 + far * .001, gap) * smoothstep(reach * 3., reach * .8, gap);
    }
    float open = 1. - sum / 10. * 1.15;
    o_color = vec4(mix(clamp(open, 0., 1.), 1., smoothstep(90., 220., far)));
}
