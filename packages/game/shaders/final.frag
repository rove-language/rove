in vec2 v_uv;
uniform sampler2D u_scene, u_bloom;
uniform highp sampler2D u_deep;
uniform vec4 u_film; // exposure, bloom, vignette, warmth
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
    c = mix(vec3(grey), c, 1.04);
    c = pow(c, vec3(1. / 2.2));
    c = mix(c, c * c * (3. - 2. * c), .12);
    c += vec3(.012, .004, -.014) * u_film.w;
    c += (hash1(gl_FragCoord.xy + fract(u_eye.w)) - .5) / 255.;
    o_color = vec4(c, 1.);
}
