// Air that glows: the sun's light between the shadows, and a halo round each
// lamp and along each beam.
in vec2 v_uv;
uniform mat4 u_back;
uniform highp sampler2D u_deep;
uniform vec4 u_lights[16], u_light_colors[16], u_light_ways[16], u_counts;
layout(location = 0) out vec4 o_color;
float in_sun(vec3 at) {
    vec3 p = (u_to_near * vec4(at, 1.)).xyz;
    vec3 e = abs(p);
    if (max(e.x, e.y) < .98) return texture(u_shade_near, p * .5 + .5);
    p = (u_to_far * vec4(at, 1.)).xyz;
    e = abs(p);
    return max(e.x, e.y) < .98 ? texture(u_shade_far, p * .5 + .5) : 1.;
}
void main() {
    vec4 p = u_back * vec4(vec3(v_uv, texture(u_deep, v_uv).r) * 2. - 1., 1.);
    vec3 d = p.xyz / p.w - u_eye.xyz;
    float far = length(d);
    d /= far;
    float thick = u_weather.w, shift = hash1(gl_FragCoord.xy + mod(u_weather.z, 16.) * 3.1);
    vec3 sum = vec3(0.);
    float end = min(far, 70.), to_sun = dot(d, u_sun.xyz);
    if (u_shade.w > .5 && max(u_sunlight.r, u_sunlight.b) > .03) {
        float lit = 0., g = .62, forward = (1. - g * g) / pow(1. + g * g - 2. * g * to_sun, 1.5) * .08;
        for (int i = 0; i < 16; i++) {
            float k = (float(i) + shift) / 16.;
            vec3 at = u_eye.xyz + d * end * k;
            lit += in_sun(at) * exp(-max(at.y - u_eye.y, 0.) / 22.) * exp(-thick * end * k * .5);
        }
        sum += u_sunlight.rgb * (forward + .02) * lit / 16. * end * thick * .8;
    }
    int count = int(u_counts.x);
    for (int i = 0; i < 16; i++) {
        if (i >= count) break;
        vec3 before = sum;
        vec3 to = u_lights[i].xyz - u_eye.xyz;
        float along = dot(to, d), reach = u_lights[i].w, h2 = max(dot(to, to) - along * along, .02);
        if (h2 > reach * reach || along < -reach) continue;
        if (u_light_colors[i].w < .5) { // all of a round light's glow along the way, in one go
            float h = sqrt(h2 + .05), got = (atan((min(far, along + reach) - along) / h) - atan((max(-along, -reach)) / h)) / h;
            sum += u_light_colors[i].rgb * max(got, 0.) * pow(1. - h2 / (reach * reach), 2.) * thick * .16;
        } else {
            float from = max(along - reach, 0.), to_ = min(far, along + reach), got = 0.;
            for (int k = 0; k < 10; k++) {
                float s = mix(from, to_, (float(k) + shift) / 10.);
                vec3 q = u_eye.xyz + d * s - u_lights[i].xyz;
                float l = length(q), cone = dot(q / max(l, .01), u_light_ways[i].xyz), fade = clamp(1. - l / reach, 0., 1.);
                got += fade * fade / (1. + l * l * .05) * smoothstep(mix(u_light_ways[i].w, 1., .2), 1., cone);
            }
            sum += u_light_colors[i].rgb * got / 10. * max(to_ - from, 0.) * thick * .35;
        }
        vec3 more = sum - before; // a bang close by lights the air up, but doesn't hide everything
        sum = before + more / (1. + max(more.r, max(more.g, more.b)) * .6);
    }
    o_color = vec4(sum, 0.);
}
