// Shared by every shader: numbers from the game, noise, the sky and the sun's shadow.
uniform vec4 u_eye;       // camera place, seconds
uniform vec4 u_sun;       // direction to the sun or moon, 1 by day
uniform vec4 u_sunlight;  // its light, share of cloud
uniform vec4 u_zenith;    // sky straight up, how starry
uniform vec4 u_horizon;   // sky at the edge, mist per metre
uniform vec4 u_ground;    // light from below, height mist thins over
uniform vec4 u_glare;     // colour round the sun, wind
uniform vec4 u_size;      // picture size, 1 / size
uniform vec4 u_weather;   // rain, how wet things are, this picture's number, how deep the air glows
uniform vec4 u_shore;     // where the sea began (sand reaches a bit above), how far off a world of blocks ends
const float PI = 3.14159265;

float hash1(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * .1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
vec2 hash2(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * vec3(.1031, .1030, .0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3. - 2. * f);
    return mix(mix(hash1(i), hash1(i + vec2(1, 0)), f.x), mix(hash1(i + vec2(0, 1)), hash1(i + vec2(1, 1)), f.x), f.y);
}
float cloudy(vec2 p, int n) {
    float sum = 0., size = .5;
    for (int i = 0; i < n; i++) {
        sum += size * noise(p);
        p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.3;
        size *= .5;
    }
    return sum;
}
// The air: no clouds, sun disc or stars. For mist, water and shiny things too.
vec3 air(vec3 d) {
    float up = max(d.y, 0.);
    vec3 c = mix(u_horizon.rgb, u_zenith.rgb, 1. - exp(-up * 4.2));
    float near_sun = max(dot(d, u_sun.xyz), 0.);
    c += u_glare.rgb * (pow(near_sun, 5.) * .28 + pow(near_sun, 60.) * .5) * (1. - .7 * u_sunlight.a);
    return c;
}
vec3 misty(vec3 c, vec3 at) {
    vec3 way = at - u_eye.xyz;
    float far = length(way);
    vec3 d = way / max(far, .001);
    float low = exp(-max(mix(u_eye.y, at.y, .5), 0.) / u_ground.a);
    float thick = 1. - exp(-pow(far * u_horizon.a, 1.35) * mix(.35, 1., low));
    return mix(c, air(normalize(vec3(d.x, max(d.y, .015), d.z))), clamp(thick, 0., 1.));
}
// A depth picture's number as metres ahead of the camera.
float metres(float d) { return 480. / (1600.15 - (d * 2. - 1.) * 1599.85); }
uniform sampler2D u_dome; // the clouds of the whole sky, and how much of the sky shows through
vec3 heaven(vec3 d) { // the air with its clouds
    vec3 c = air(d);
    d.y = max(d.y, 0.);
    vec4 k = texture(u_dome, d.xz / (length(d) + d.y) * .5 + .5);
    return c * k.a + k.rgb;
}
// Where a world of blocks ends, it fades into the sky.
vec3 edge_of_view(vec3 c, vec3 at) {
    if (u_shore.y <= 0.) return c;
    vec3 way = at - u_eye.xyz;
    float gone = smoothstep(.72, .98, length(way.xz) / u_shore.y);
    return gone > 0. ? mix(c, heaven(normalize(vec3(way.x, max(way.y, .015), way.z))), gone) : c;
}
