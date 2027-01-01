in vec2 v_uv;
uniform sampler2D u_from;
layout(location = 0) out vec4 o_color;
void main() { o_color = texture(u_from, v_uv); }
