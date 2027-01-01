layout(location = 0) in vec3 a_at;
layout(location = 4) in vec4 i_x;    // place, size
layout(location = 5) in vec4 i_y;    // kind, turn, 0, 0
layout(location = 7) in vec4 i_tint; // colour, how solid
uniform mat4 u_view;
uniform vec4 u_right, u_up;
out vec2 v_uv;
out vec3 v_at;
out vec4 v_tint;
flat out float v_kind;
void main() {
    float s = sin(i_y.y), c = cos(i_y.y);
    vec2 q = mat2(c, s, -s, c) * a_at.xy;
    v_at = i_x.xyz + (u_right.xyz * q.x + u_up.xyz * q.y) * i_x.w;
    v_uv = a_at.xy;
    v_tint = i_tint;
    v_kind = i_y.x;
    gl_Position = u_view * vec4(v_at, 1.);
}
