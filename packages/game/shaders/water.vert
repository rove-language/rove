layout(location = 0) in vec3 a_at;
layout(location = 4) in vec4 i_x; // where a pond among blocks stands; all 0 for the open sea
layout(location = 5) in vec4 i_y;
layout(location = 6) in vec4 i_z;
uniform mat4 u_view;
uniform vec4 u_sea; // height, wave height, 0, 0
out vec3 v_at;
void main() {
    if (i_x.x > 0.) {
        v_at = a_at + vec3(i_x.w, i_y.w, i_z.w);
        v_at.y += (sin(v_at.x * 1.3 + u_eye.w * 1.5) + sin(v_at.z * 1.7 + u_eye.w * 1.2)) * .02 - .02;
        gl_Position = u_view * vec4(v_at, 1.);
        return;
    }
    // The sheet follows the camera, with small squares near it.
    vec2 p = a_at.xz * length(a_at.xz) * 1500. + floor(u_eye.xz / 2.) * 2.;
    float t = u_eye.w, y = 0.;
    y += sin(dot(p, vec2(.31, .12)) + t * 1.1) * .5 + sin(dot(p, vec2(-.17, .41)) + t * 1.4) * .3 + sin(dot(p, vec2(.7, -.52)) + t * 2.) * .14;
    float calm = 1. - smoothstep(60., 200., length(p - u_eye.xz));
    v_at = vec3(p.x, u_sea.x + y * u_sea.y * calm, p.y);
    gl_Position = u_view * vec4(v_at, 1.);
}
