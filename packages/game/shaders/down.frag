in vec2 v_uv;
uniform sampler2D u_from;
uniform vec4 u_from_size; // 1 / size, 1 for the first step, 0
layout(location = 0) out vec4 o_color;
vec3 tap(vec2 o) {
    vec3 c = min(texture(u_from, v_uv + o * u_from_size.xy).rgb, vec3(24.));
    if (u_from_size.z > .5) { // only what's bright glows
        float l = max(c.r, max(c.g, c.b));
        c *= max(l - 1.05, 0.) / max(l, .001);
        c /= 1. + max(c.r, max(c.g, c.b)) * .12;
    }
    return c;
}
void main() {
    vec3 c = tap(vec2(0)) * .25;
    c += (tap(vec2(-1, -1)) + tap(vec2(1, -1)) + tap(vec2(-1, 1)) + tap(vec2(1, 1))) * .125;
    c += (tap(vec2(-2, 0)) + tap(vec2(2, 0)) + tap(vec2(0, -2)) + tap(vec2(0, 2))) * .0625;
    o_color = vec4(c, 1.);
}
