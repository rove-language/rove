in vec2 v_uv;
uniform sampler2D u_scene, u_corners;
uniform vec4 u_corner_size; // 1 / size, how much
layout(location = 0) out vec4 o_color;
void main() {
    float sum = 0.;
    for (int x = 0; x < 4; x++) for (int y = 0; y < 4; y++) sum += texture(u_corners, v_uv + (vec2(x, y) - 1.5) * u_corner_size.xy).r;
    float open = mix(1., sum / 16., u_corner_size.z);
    vec3 c = texture(u_scene, v_uv).rgb;
    // Bright, sunlit places keep more of their light.
    float light = dot(c, vec3(.3, .6, .1));
    o_color = vec4(c * mix(open, 1., smoothstep(.6, 2.5, light) * .7), 1.);
}
