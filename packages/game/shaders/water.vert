layout(location = 0) in vec3 a_at;
uniform mat4 u_view;
uniform vec4 u_sea; // height, wave height, 0, 0
out vec3 v_at;
void main() {
    // The sheet follows the camera, with small squares near it.
    vec2 p = a_at.xz * length(a_at.xz) * 1500. + floor(u_eye.xz / 2.) * 2.;
    float t = u_eye.w, y = 0.;
    y += sin(dot(p, vec2(.31, .12)) + t * 1.1) * .5 + sin(dot(p, vec2(-.17, .41)) + t * 1.4) * .3 + sin(dot(p, vec2(.7, -.52)) + t * 2.) * .14;
    float calm = 1. - smoothstep(60., 200., length(p - u_eye.xz));
    v_at = vec3(p.x, u_sea.x + y * u_sea.y * calm, p.y);
    gl_Position = u_view * vec4(v_at, 1.);
}
