uniform highp sampler2DShadow u_shade_near, u_shade_far;
uniform mat4 u_to_near, u_to_far;
uniform vec4 u_shade; // 1 / size, near reach, far reach, on
const vec2 SPOTS[8] = vec2[8](vec2(-.33, -.9), vec2(.7, -.65), vec2(-.92, -.2), vec2(.25, -.15), vec2(.95, .2), vec2(-.4, .4), vec2(.4, .75), vec2(-.65, .95));
float shade_of(highp sampler2DShadow map, vec3 at, float soft) {
#ifdef BARE
    return texture(map, at);
#else
    float turn = hash1(gl_FragCoord.xy) * 6.283, s = sin(turn), c = cos(turn), sum = 0.;
    mat2 spin = mat2(c, s, -s, c);
    for (int i = 0; i < 8; i++) sum += texture(map, vec3(at.xy + spin * SPOTS[i] * u_shade.x * soft, at.z));
    return sum / 8.;
#endif
}
// 1 in the sun, 0 in shadow.
float sunny(vec3 at, vec3 n) {
    if (u_shade.w < .5) return 1.;
    float far = length(at - u_eye.xyz);
    float slope = 1. - max(dot(n, u_sun.xyz), 0.);
    float lit = 1.;
    vec4 p = u_to_near * vec4(at + n * (.015 + .06 * slope), 1.);
    vec3 q = p.xyz * .5 + .5;
    vec3 e = abs(p.xyz);
    float edge = smoothstep(.82, .98, max(e.x, e.y));
    if (edge < 1.) lit = shade_of(u_shade_near, vec3(q.xy, q.z - .0006), 1.8);
    if (edge > 0.) {
        p = u_to_far * vec4(at + n * (.1 + .35 * slope), 1.);
        q = p.xyz * .5 + .5;
        e = abs(p.xyz);
        float rim = smoothstep(.85, .98, max(e.x, e.y));
        float more = rim < 1. ? mix(shade_of(u_shade_far, vec3(q.xy, q.z - .0012), 1.3), 1., rim) : 1.;
        lit = mix(lit, more, edge);
    }
    return lit;
}
