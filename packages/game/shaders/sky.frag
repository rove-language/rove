in vec2 v_uv;
uniform mat4 u_back; // screen to world
layout(location = 0) out vec4 o_color;
void main() {
    vec4 p = u_back * vec4(v_uv * 2. - 1., 1., 1.);
    vec3 d = normalize(p.xyz / p.w - u_eye.xyz);
    vec3 c = air(d);
    float to_sun = dot(d, u_sun.xyz);
    float day = u_sun.w;
    if (u_zenith.a > .01 && d.y > 0.) { // stars
        vec3 q = d * 160.;
        vec2 cell = vec2(atan(d.z, d.x) * 90., d.y * 130.);
        vec2 id = floor(cell);
        vec2 spot = hash2(id);
        float star = smoothstep(.10, .0, length(fract(cell) - .2 - .6 * spot)) * step(.86, hash1(id + 3.));
        c += vec3(.8, .9, 1.) * star * (1.2 + .8 * sin(u_eye.w * 3. + spot.x * 40.)) * u_zenith.a * smoothstep(0., .25, d.y) * (.4 + 2. * hash1(id + 11.));
        float milky = cloudy(d.xz * 3. + d.y, 4) * smoothstep(.45, .0, abs(dot(d, normalize(vec3(.6, .3, -.7)))));
        c += vec3(.10, .12, .2) * milky * u_zenith.a * .35;
    }
    if (day > .5) c += u_sunlight.rgb * smoothstep(.99965, .9998, to_sun) * 18. * (1. - u_sunlight.a * .95);
    else {
        float disc = smoothstep(.99935, .9995, to_sun);
        vec3 m = d - u_sun.xyz * to_sun;
        c = mix(c, vec3(1.7, 1.75, 1.9) * (.7 + .45 * cloudy(m.xy * 90. + 3., 3)), disc);
    }
    if (d.y > 0.) {
        vec4 k = texture(u_dome, d.xz / (1. + d.y) * .5 + .5);
        float low = smoothstep(.0, .035, d.y);
        c = mix(c, c * k.a + k.rgb, low);
    }
    o_color = vec4(c, 1.);
}
