uniform sampler2DArray u_pile;
in vec4 v_worn;
flat in vec4 v_wears;
void main() { // the shadow of what has holes in its picture, like leaves and hair
    float least = v_wears.x - floor(v_wears.x);
    if (least > .05 && texture(u_pile, vec3(v_worn.xy, floor(v_wears.x))).a < (least - .1) / .8) discard;
}
