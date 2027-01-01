in vec2 v_uv;
in vec3 v_at;
in vec4 v_tint;
flat in float v_kind;
uniform mat4 u_back;
uniform highp sampler2D u_deep;
layout(location = 0) out vec4 o_color;
void main() {
    float r = length(v_uv);
    if (r > 1.) discard;
    vec2 uv = gl_FragCoord.xy * u_size.zw;
    vec4 p = u_back * vec4(vec3(uv, texture(u_deep, uv).r) * 2. - 1., 1.);
    float behind = length(p.xyz / p.w - u_eye.xyz) - length(v_at - u_eye.xyz);
    if (behind < 0.) discard;
    float a = v_tint.a * clamp(behind * 2., 0., 1.);
    vec3 c = v_tint.rgb;
    if (v_kind < .5) { // smoke, dust, spray: soft, and lit
        float ragged = cloudy(v_uv * 1.7 + v_tint.a * 3. + v_at.xz * .05, 3);
        a *= smoothstep(1., .15, r + (ragged - .45) * .8);
        c *= u_sunlight.rgb * (.35 + .25 * v_uv.y) + mix(u_horizon.rgb, u_zenith.rgb, .4);
        c = misty(c, v_at);
        o_color = vec4(c * a, a);
    } else { // sparks and glow: only add light
        float g = pow(1. - r, 2.) + 2. * smoothstep(.25, 0., r);
        if (v_kind > 1.5) { // flames lick and have a white heart
            float ragged = cloudy(v_uv * 1.9 + v_at.xz * .4 - vec2(0., u_eye.w * 1.7), 3);
            g = pow(smoothstep(1., .05, r + (ragged - .4) * 1.1), 1.6) * .8;
            c = mix(c * vec3(1.1, .75, .6), c * vec3(1.3, 1.5, 1.9), g * g);
        }
        o_color = vec4(c * a * g, 0.);
    }
}
