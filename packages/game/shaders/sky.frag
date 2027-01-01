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
    if (d.y > .008) { // clouds, on a sheet high up
        vec2 q = d.xz / (d.y + .09) * 1.15 + u_eye.w * .006 + u_eye.xz * .0004;
        float share = u_sunlight.a;
        float shape = cloudy(q, 6);
        float thick = smoothstep(.72 - .5 * share, 1.0 - .42 * share, shape + .14 * cloudy(q * 4.1 + 3., 3));
        float toward = cloudy(q + normalize(u_sun.xz + .0001) * .16, 4);
        float dark = clamp((shape - toward) * 2.6 + .55, 0., 1.);
        vec3 bright = u_sunlight.rgb * (.24 + .5 * pow(max(to_sun, 0.), 8.)) + u_horizon.rgb * .75;
        vec3 under = mix(u_zenith.rgb, u_horizon.rgb, .6) * .72 + u_sunlight.rgb * .04;
        vec3 cloud = mix(under, bright, dark * (1. - .55 * share * thick));
        c = mix(c, cloud, thick * smoothstep(.008, .16, d.y) * .95);
    }
    o_color = vec4(c, 1.);
}
