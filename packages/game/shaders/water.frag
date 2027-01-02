in vec3 v_at;
uniform mat4 u_view, u_back;
uniform sampler2D u_scene;
uniform highp sampler2D u_deep;
uniform vec4 u_sea;
uniform vec4 u_sea_color; // colour of deep water, 1 to mirror the scene
layout(location = 0) out vec4 o_color;
vec3 place(vec2 uv) {
    vec4 p = u_back * vec4(vec3(uv, texture(u_deep, uv).r) * 2. - 1., 1.);
    return p.xyz / p.w;
}
float waves(vec2 p, float t) {
    float h = 0.;
    h += noise(p * .55 + vec2(t * .5, t * .22)) * .9;
    h += noise(mat2(.8, .6, -.6, .8) * p * 1.3 - vec2(t * .7, -t * .3)) * .45;
    h += noise(mat2(.6, -.8, .8, .6) * p * 3.1 + vec2(-t * .9, t * .8)) * .2;
    return h;
}
void main() {
    vec2 uv = gl_FragCoord.xy * u_size.zw;
    vec3 way = v_at - u_eye.xyz;
    float far = length(way);
    vec3 d = way / far;
    float t = u_eye.w, e = .06 + far * .004;
    float h = waves(v_at.xz, t), hx = waves(v_at.xz + vec2(e, 0.), t), hz = waves(v_at.xz + vec2(0., e), t);
    float choppy = (.16 + .55 * u_sea.y) / (1. + far * .012);
    vec3 n = normalize(vec3((h - hx) / e * choppy, 1., (h - hz) / e * choppy));
    // What's under the water, bent a little.
    vec2 bent = uv + n.xz * .045 / (1. + far * .05);
    vec3 floor_ = place(bent);
    if (floor_.y > v_at.y) { bent = uv; floor_ = place(uv); }
    float depth = max(length(floor_ - u_eye.xyz) - far, 0.);
    float down = max(v_at.y - place(uv).y, 0.);
    vec3 under = texture(u_scene, bent).rgb;
    vec3 clear = exp(-depth * vec3(.42, .13, .10) * .9);
    vec3 light = u_sunlight.rgb * max(u_sun.y, .06) + mix(u_horizon.rgb, u_zenith.rgb, .5);
    vec3 body = u_sea_color.rgb * light * .55;
    float hump = clamp(h - .7, 0., 1.);
    body += vec3(.02, .16, .13) * light * hump * .5;
    vec3 c = mix(body, under, clear);
    // The mirror: the scene where the screen has it, or else the sky.
    vec3 r = reflect(d, normalize(vec3(n.x * .6, 1., n.z * .6)));
    r.y = abs(r.y);
    vec3 mirror = heaven(r);
    if (u_sea_color.a > .5) {
        float step_ = .35 + far * .012, gone = 0.;
        vec3 q = v_at;
        float shift = hash1(gl_FragCoord.xy + fract(t) * 61.);
        for (int i = 0; i < 26; i++) {
            q += r * step_ * (i == 0 ? shift : 1.);
            step_ *= 1.17;
            vec4 s = u_view * vec4(q, 1.);
            if (s.w <= 0.) break;
            vec2 at = s.xy / s.w * .5 + .5;
            if (at.x < 0. || at.x > 1. || at.y > 1. || at.y < 0.) break;
            float scene = texture(u_deep, at).r;
            if (scene >= 1.) continue;
            float ahead = length(place(at) - u_eye.xyz), here = length(q - u_eye.xyz);
            if (here > ahead && here - ahead < step_ * 2.2 + .5) {
                vec2 rim = smoothstep(vec2(0.), vec2(.08), at) * smoothstep(vec2(0.), vec2(.08), 1. - at);
                gone = rim.x * rim.y;
                mirror = mix(mirror, texture(u_scene, at).rgb, gone);
                break;
            }
        }
    }
    float facing = max(dot(-d, n), 0.);
    float edge = .02 + .98 * pow(1. - facing, 5.);
    c = mix(c, mirror, clamp(edge, 0., .92));
    vec3 half_ = normalize(u_sun.xyz - d);
    float lit = u_sun.y > 0. ? 1. : 0.;
    c += u_sunlight.rgb * pow(max(dot(n, half_), 0.), 420.) * 5. * lit * (1. - .9 * u_sunlight.a);
    // Foam at the shore, and on the tops of big waves.
    float lace = noise(v_at.xz * 2.2 + n.xz * 2.) * .6 + noise(v_at.xz * 6.5 - t * .3) * .4;
    float swash = sin(down * 7. - t * 1.6) * .5 + .5;
    float foam = smoothstep(.75, 0., down) * smoothstep(.38, .7, lace + .35 * swash * smoothstep(.9, .1, down));
    foam = max(foam, smoothstep(.10, .0, down) * .7);
    foam = max(foam, smoothstep(.95, 1.35, h) * u_sea.y * smoothstep(.45, .7, lace) * .7);
    c = mix(c, light * .62, foam);
    o_color = vec4(edge_of_view(misty(c, v_at), v_at), 1.);
}
