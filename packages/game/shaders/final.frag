in vec2 v_uv;
uniform sampler2D u_scene, u_bloom;
uniform highp sampler2D u_deep;
uniform mat4 u_back;
uniform vec4 u_film; // exposure, bloom, vignette, warmth
uniform vec4 u_lens; // sharp at these metres, how soft the rest, which film, 1 for the finer touches
uniform vec4 u_rush; // where the camera is going, how far in one picture
uniform vec4 u_rays; // sun on screen, strength, share of width to height
layout(location = 0) out vec4 o_color;
vec3 film(vec3 x) { // bright colours roll off softly, keeping their hue
    const mat3 into = mat3(.59719, .07600, .02840, .35458, .90834, .13383, .04823, .01566, .83777);
    const mat3 back = mat3(1.60475, -.10208, -.00327, -.53108, 1.10813, -.07276, -.07367, -.00605, 1.07602);
    x = into * x;
    x = (x * (x + .0245786) - .000090537) / (x * (.983729 * x + .4329510) + .238081);
    return clamp(back * x, 0., 1.);
}
void main() {
    vec3 c = texture(u_scene, v_uv).rgb;
    float ahead_ = metres(texture(u_deep, v_uv).r);
    if (u_lens.y > .001) { // out of focus: light spreads into small discs
        float off = clamp(abs(1. / u_lens.x - 1. / ahead_) * u_lens.x * 1.1 - .04, 0., 1.) * u_lens.y * .02, all = 1.;
        float turn = hash1(gl_FragCoord.xy) * 6.283;
        for (int i = 0; i < 28; i++) {
            float k = sqrt((float(i) + .5) / 28.), a = float(i) * 2.39996 + turn * .15;
            float wide = max(off, .0);
            vec2 uv = v_uv + vec2(cos(a) / u_rays.w, sin(a)) * k * u_lens.y * .02;
            float d = metres(texture(u_deep, uv).r), its = clamp(abs(1. / u_lens.x - 1. / d) * u_lens.x * 1.1 - .04, 0., 1.) * u_lens.y * .02;
            if (d > ahead_ + .3) its = min(its, off); // what's behind doesn't spread over what's sharp before it
            float w = smoothstep(k * u_lens.y * .02 - .0015, k * u_lens.y * .02 + .0005, its);
            vec3 one = texture(u_scene, uv).rgb;
            w *= 1. + min(dot(one, vec3(.3)), 6.); // bright spots stay bright
            c += one * w;
            all += w;
        }
        c /= all;
    } else if (u_lens.w > .5) { // a bit crisper
        vec3 round_ = texture(u_scene, v_uv + vec2(u_size.z, 0.)).rgb + texture(u_scene, v_uv - vec2(u_size.z, 0.)).rgb + texture(u_scene, v_uv + vec2(0., u_size.w)).rgb + texture(u_scene, v_uv - vec2(0., u_size.w)).rgb;
        vec3 crisp = c + (c - round_ * .25) * .35;
        c = clamp(crisp, min(c, round_ * .25) * .8, max(c, round_ * .25) * 1.25);
    }
    if (u_rush.z > .001) { // near things rush past in a smear, but not what the camera follows
        float d = texture(u_deep, v_uv).r * 2. - 1.;
        float z = 480. / (1600.15 - d * 1599.85);
        vec2 mid = (v_uv - vec2(.5, .42)) * vec2(min(u_rays.w, 1.6), 1.);
        vec2 smear = (v_uv - u_rush.xy) * min(u_rush.z / z, .09) * smoothstep(.16, .42, length(mid));
        float shift = hash1(gl_FragCoord.xy + 7.) - .5;
        vec3 sum = c;
        for (int i = 0; i < 8; i++) sum += texture(u_scene, v_uv + smear * ((float(i) + shift) / 7. - .5)).rgb;
        c = sum / 9.;
    }
    c += texture(u_bloom, v_uv).rgb * u_film.y;
    if (u_weather.x > .01) { // rain: streaks on sheets round the camera, near ones in front
        vec4 p = u_back * vec4(v_uv * 2. - 1., 1., 1.);
        vec3 d = normalize(p.xyz / p.w - u_eye.xyz);
        float ahead = ahead_, level = length(d.xz), fall = 0.;
        float turn = atan(d.z, d.x);
        if (level > .15) for (int i = 0; i < 4; i++) {
            float off = 2.5 + float(i * i) * 3.5;
            if (off > ahead) break;
            float many = 46. * off;
            vec2 q = vec2(turn / 6.28319 * floor(many), d.y / level * off + u_eye.y * .8 + u_eye.w * (13. + float(i)));
            q.x += q.y * .06 * u_glare.a;
            float id = floor(q.x), at = q.y * .32 + hash1(vec2(id, float(i))) * 9.;
            float one = step(1. - .5 * u_weather.x, hash1(vec2(id, floor(at) + float(i) * 31.)));
            fall += one * smoothstep(.34, .0, abs(fract(q.x) - .5) * (1.3 + .25 * float(i))) * smoothstep(0., .25, fract(at)) * smoothstep(.34, .25, fract(at)) * (1. - .17 * float(i));
        }
        vec3 glow = texture(u_bloom, v_uv).rgb * .22 + mix(u_horizon.rgb, u_zenith.rgb, .5) * .3 + u_sunlight.rgb * .04;
        c += glow * fall * .5;
    }
    if (u_lens.w > .5) { // very bright lights draw a faint line across the lens
        vec3 line = vec3(0.);
        for (int i = 1; i < 7; i++) { float o = float(i * i) * .006; line += (texture(u_bloom, v_uv + vec2(o, 0.)).rgb + texture(u_bloom, v_uv - vec2(o, 0.)).rgb) * (1. - float(i) / 7.); }
        c += max(line - .9, 0.) * vec3(.006, .009, .016);
    }
    if (u_rays.z > .001) { // light through gaps, streaming from the sun
        vec2 step_ = (u_rays.xy - v_uv) / 22.;
        vec2 at = v_uv + step_ * hash1(gl_FragCoord.xy);
        float sum = 0.;
        for (int i = 0; i < 20; i++) {
            if (at.x > 0. && at.x < 1. && at.y > 0. && at.y < 1.) sum += step(1., texture(u_deep, at).r) * (1. - float(i) / 24.);
            at += step_;
        }
        vec2 gap = (v_uv - u_rays.xy) * vec2(u_rays.w, 1.);
        c += u_glare.rgb * sum / 20. * u_rays.z * exp(-dot(gap, gap) * 2.2);
    }
    c *= u_film.x;
    vec2 q = v_uv - .5;
    c *= 1. - dot(q, q) * u_film.z;
    c = film(c * 1.35);
    float grey = dot(c, vec3(.3, .59, .11));
    int kind = int(u_lens.z + .5);
    if (kind == 1) c *= mix(vec3(1.02, .96, .90), vec3(1.10, 1.01, .84), grey);
    else if (kind == 2) c *= mix(vec3(.84, .97, 1.14), vec3(.96, 1.02, 1.05), grey);
    else if (kind == 3) c = vec3(1.02, 1., .96) * smoothstep(.0, .9, grey) * 1.05;
    else if (kind == 5) c = mix(c, 1. - (1. - c) * (1. - texture(u_bloom, v_uv).rgb * .5), .5) * vec3(1.05, .98, 1.04) + .012;
    c = kind == 3 ? c : mix(vec3(grey), c, kind == 4 ? 1.35 : 1.04);
    c = pow(c, vec3(1. / 2.2));
    c = mix(c, c * c * (3. - 2. * c), .12);
    c += vec3(.012, .004, -.014) * u_film.w;
    c += (hash1(gl_FragCoord.xy + fract(u_eye.w)) - .5) / 255.;
    o_color = vec4(c, 1.);
}
