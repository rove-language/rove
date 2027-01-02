// The clouds, as real heaps of them high up with the sun in them, drawn flat
// into a round picture of the whole sky, a strip at a time. The sky, the sea
// and all that shines take them from there.
in vec2 v_uv;
uniform vec4 u_strip; // 0, 0, where the wind has taken them
layout(location = 0) out vec4 o_color;
float noise3(vec3 p) {
    float i = floor(p.z), f = p.z - i;
    f = f * f * (3. - 2. * f);
    return mix(noise(p.xy + i * 37.3), noise(p.xy + (i + 1.) * 37.3), f);
}
float much(vec3 p, int fine) {
    float up = (p.y - 900.) / 1100.;
    if (up < 0. || up > 1.) return 0.;
    vec3 q = vec3(p.x + u_strip.z, p.y * 1.3, p.z + u_strip.w) * .00085;
    float big = noise3(q * .55 + 4.) * .55 + noise3(q * 1.7) * .3, share = u_sunlight.a;
    if (fine > 0) big += noise3(q * 4.3 + 9.) * .15 + (noise3(q * 11.) - .5) * .09; else big += .075;
    // Flat below, heaped above.
    float shape = smoothstep(0., .12, up) * (1. - smoothstep(.25 + .5 * big, 1.02, up));
    float need = .70 - .46 * share;
    return clamp((big * mix(.62, 1., shape) - need) * 5.5, 0., 1.) * shape;
}
void main() {
    vec2 q = v_uv * 2. - 1.;
    float r2 = dot(q, q);
    if (r2 > 1.06) { o_color = vec4(0., 0., 0., 1.); return; }
    r2 = min(r2, .998);
    vec3 d = normalize(vec3(2. * q.x, 1. - r2, 2. * q.y));
    float slant = d.y + .07, from = 900. / slant, to = 2000. / slant;
    to = min(to, from + 5200.);
    const int STEPS = 30;
    float step_ = (to - from) / float(STEPS), at_ = from + step_ * hash1(gl_FragCoord.xy), through = 1.;
    float to_sun = dot(d, u_sun.xyz);
    float forward = .55 / pow(1.36 - 1.2 * max(to_sun, -.2), 1.5) * .35 + .22;
    vec3 sum = vec3(0.), high = mix(u_zenith.rgb, u_horizon.rgb, .55), low = mix(u_ground.rgb, u_horizon.rgb, .5);
    for (int i = 0; i < STEPS; i++) {
        vec3 p = vec3(d.x * at_, (d.y + .07) * at_, d.z * at_);
        float m = much(p, 1);
        if (m > .005) {
            float shade = 0.;
            for (int k = 1; k < 5; k++) shade += much(p + u_sun.xyz * float(k * k) * 42., 0) * float(2 * k - 1) * 42.;
            float sun_ = exp(-shade * .0125) * .9 + .1 * exp(-shade * .002);
            sun_ *= 1. - .6 * exp(-m * 3.);
            float up = clamp((p.y - 900.) / 1100., 0., 1.);
            vec3 c = u_sunlight.rgb * sun_ * forward * 1.5 + mix(low, high * 1.15, up) * (.5 + .4 * up);
            float gone = exp(-m * step_ * .0105);
            sum += through * (1. - gone) * c;
            through *= gone;
            if (through < .02) { through = 0.; break; }
        }
        at_ += step_;
    }
    // Far ones sink into the air.
    float haze = exp(-max(1. / slant - 1.5, 0.) * .11);
    o_color = vec4(mix(u_horizon.rgb * (1. - through), sum, haze), through);
}
