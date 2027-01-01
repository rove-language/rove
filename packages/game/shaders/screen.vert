out vec2 v_uv;
void main() {
    vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
    v_uv = p * .5 + .5;
    gl_Position = vec4(p, 1., 1.);
}
