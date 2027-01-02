layout(location = 0) in vec3 a_at;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color; // colour, glow
layout(location = 3) in float a_look;
layout(location = 4) in vec4 i_x;     // rows of where it stands
layout(location = 5) in vec4 i_y;
layout(location = 6) in vec4 i_z;
layout(location = 7) in vec4 i_tint;  // colour, glow
layout(location = 8) in vec4 a_worn;  // for models from files: place in the picture, rough, metal
layout(location = 9) in vec4 a_wears; // which pictures
layout(location = 10) in vec4 a_bones;
layout(location = 11) in vec4 a_pulls;
uniform sampler2D u_poses;
uniform mat4 u_view;
out vec3 v_at, v_local, v_normal, v_local_normal;
out vec4 v_color;
out float v_sky; // how much of the sky it sees: only blocks know
flat out float v_look, v_own;
out vec4 v_worn;
flat out vec4 v_wears;
vec4 pose(int i) { return texelFetch(u_poses, ivec2(i % 1023, i / 1023), 0); }
void main() {
    vec4 p = vec4(a_at, 1.);
    vec3 normal = a_normal;
    float glow = i_tint.a;
    v_worn = a_worn;
    v_wears = a_wears;
    if (a_pulls.x > 0.) { // it follows bones: where they start is above the glow
        int slot = int(glow / 64.) * 48;
        glow = mod(glow, 64.);
        vec4 a = vec4(0.), b = a, c = a;
        for (int k = 0; k < 4; k++) if (a_pulls[k] > 0.) {
            int o = slot + int(a_bones[k] + .5) * 3;
            a += pose(o) * a_pulls[k]; b += pose(o + 1) * a_pulls[k]; c += pose(o + 2) * a_pulls[k];
        }
        p.xyz = vec3(dot(a, p), dot(b, p), dot(c, p));
        normal = normalize(vec3(dot(a.xyz, normal), dot(b.xyz, normal), dot(c.xyz, normal)));
    }
    vec3 at = vec3(dot(i_x, p), dot(i_y, p), dot(i_z, p));
    vec3 size = vec3(length(vec3(i_x.x, i_y.x, i_z.x)), length(vec3(i_x.y, i_y.y, i_z.y)), length(vec3(i_x.z, i_y.z, i_z.z)));
    vec3 n = normal / max(size * size, vec3(1e-6));
    v_normal = normalize(vec3(dot(i_x.xyz, n), dot(i_y.xyz, n), dot(i_z.xyz, n)));
    int look = int(a_look + .5);
    if (look == 9 || look == 10 || look == 19) {
        // Leaves and grass bend with the wind, more the higher they are.
        float bend = look == 10 ? a_at.y * size.y * .35 : clamp(a_at.y * size.y - .8, 0., 6.) * .022;
        float gust = noise(at.xz * .06 - u_eye.w * vec2(.7, .4) * (.5 + u_glare.a));
        float t = u_eye.w * (1.4 + u_glare.a);
        at.x += bend * u_glare.a * (gust * 1.6 - .3 + .35 * sin(t * 2.1 + at.x * .9 + at.z * .6));
        if (look == 19) at += .018 * u_glare.a * sin(vec3(5.1, 6.3, 4.7) * t + a_at.yzx * 9.); // each leaf flutters
        at.z += bend * u_glare.a * (gust * .8 - .2 + .3 * sin(t * 1.7 + at.z * 1.1));
    }
    if (look == 10) { // blades far off sink away, so none pop up
        float gone = smoothstep(30., 45., length(at.xz - u_eye.xz));
        at.y -= gone * a_at.y * size.y;
    }
    v_at = at;
    v_local = a_at * size;
    v_local_normal = normal;
    v_color = vec4(a_color.rgb * i_tint.rgb, a_color.a + glow);
    v_look = a_look;
    v_sky = 1.;
    if (a_look >= 32.) { // blocks: what's after the point is the sky's share of their light
        v_look = floor(a_look);
        v_sky = fract(a_look) / .9;
        v_local = a_at;
        if (v_look >= 96.) { v_look -= 64.; v_local.xz += .5; v_sky = 1.; }
    }
    v_own = fract(i_x.w * .137 + i_z.w * .219);
    gl_Position = u_view * vec4(at, 1.);
}
