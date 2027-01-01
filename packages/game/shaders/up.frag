in vec2 v_uv;
uniform sampler2D u_from;
uniform vec4 u_from_size;
layout(location = 0) out vec4 o_color;
void main() {
    vec2 s = u_from_size.xy;
    vec3 c = texture(u_from, v_uv).rgb * 4.;
    c += (texture(u_from, v_uv + vec2(s.x, 0)).rgb + texture(u_from, v_uv - vec2(s.x, 0)).rgb + texture(u_from, v_uv + vec2(0, s.y)).rgb + texture(u_from, v_uv - vec2(0, s.y)).rgb) * 2.;
    c += texture(u_from, v_uv + s).rgb + texture(u_from, v_uv - s).rgb + texture(u_from, v_uv + vec2(s.x, -s.y)).rgb + texture(u_from, v_uv + vec2(-s.x, s.y)).rgb;
    o_color = vec4(c / 16. * u_from_size.w, 1.);
}
