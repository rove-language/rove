// Evens out a half size picture, but not across edges.
in vec2 v_uv;
uniform sampler2D u_from;
uniform highp sampler2D u_deep;
uniform vec4 u_from_size;
layout(location = 0) out vec4 o_color;
void main() {
    float here = metres(texture(u_deep, v_uv).r), all = 0.;
    vec4 sum = vec4(0.);
    for (int x = -2; x <= 2; x++) for (int y = -2; y <= 2; y++) {
        vec2 uv = v_uv + vec2(x, y) * u_from_size.xy * u_from_size.z;
        float w = exp(-abs(metres(texture(u_deep, uv).r) - here) / (here * .02 + .02)) * (3. - .3 * float(x * x + y * y)) + .0001;
        sum += texture(u_from, uv) * w;
        all += w;
    }
    o_color = sum / all;
}
