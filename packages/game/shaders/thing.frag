in vec3 v_at, v_local, v_normal, v_local_normal;
in vec4 v_color;
in float v_sky;
flat in float v_look, v_own;
in vec4 v_worn;
flat in vec4 v_wears;
uniform sampler2DArray u_pile;
uniform vec4 u_lights[16];       // place, reach
uniform vec4 u_light_colors[16]; // colour, share of light that's a beam (0 or 1)
uniform vec4 u_light_ways[16];   // where a beam points, how wide (cosine)
uniform vec4 u_hero;             // whom nothing may hide, how wide around them (0: nobody)
uniform vec4 u_counts;           // lights, sea height, 1 if there's a sea, night
layout(location = 0) out vec4 o_color;

float g_blur; // 1 where a pattern is finer than the picture's dots
float g_room = 0.; // 1 where what's seen is a room, which has its own light
float g_high; // how far the surface sticks out here, for the bumps

void surface(int look, vec3 p, vec3 n, float far, inout vec3 c, inout float rough, inout float metal, inout float glow, inout float clear) {
    vec3 side = abs(n);
    vec2 uv = side.y > .6 ? p.xz : side.x > side.z ? p.zy : p.xy;
    float fine = 1. - smoothstep(20., 70., far);
    g_high = 0.;
    float dots = max(length(dFdx(uv)), length(dFdy(uv)));
    g_blur = smoothstep(.02, .085, dots);
    if (look == 0) { // plain
        rough = .75;
        c *= .95 + .1 * noise(uv * 3.);
    } else if (look == 1) { // metal
        rough = .32 + .15 * noise(uv * vec2(2., 30.));
        metal = 1.;
        c *= .9 + .15 * noise(uv * 2.);
    } else if (look == 2) { // glass
        rough = .04;
        clear = 1.;
        c *= .35;
    } else if (look == 3) { // brick
        vec2 b = uv / vec2(.44, .15);
        b.x += .5 * mod(floor(b.y), 2.);
        vec2 f = fract(b), id = floor(b);
        vec2 e = min(f, 1. - f) * vec2(.44, .15);
        float joint = smoothstep(.006, .018, min(e.x, e.y));
        float r = hash1(id);
        vec3 one = c * (.72 + .5 * r) * (.85 + .3 * noise(uv * 26.));
        c = mix(mix(vec3(.55, .52, .47) * (.8 + .3 * noise(uv * 40.)), one, joint), mix(vec3(.55, .52, .47), c, .8), g_blur);
        g_high = joint * (.010 + .004 * r) * fine;
        rough = .88;
    } else if (look == 4) { // wood planks
        vec2 b = side.y > .6 ? uv.yx : uv;
        float id = floor(b.y / .2);
        float f = fract(b.y / .2);
        float grain = cloudy(vec2(b.x * 1.6 + id * 9.1, b.y * 34.), 3);
        float joint = smoothstep(.0, .05, min(f, 1. - f));
        c *= (.68 + .3 * hash1(vec2(id, 3.)) + .4 * (grain - .4)) * mix(mix(.45, 1., joint), .93, g_blur);
        g_high = (joint * .008 + grain * .002) * fine;
        rough = .7;
    } else if (look == 5) { // cut stone
        vec2 b = uv / vec2(.8, .4);
        b.x += .37 * mod(floor(b.y), 2.) + .2 * hash1(vec2(floor(b.y), 1.));
        vec2 f = fract(b), id = floor(b);
        vec2 e = min(f, 1. - f) * vec2(.8, .4);
        float joint = smoothstep(.004, .035, min(e.x, e.y));
        float spots = cloudy(uv * 7. + id * 3., 3);
        c *= (.7 + .3 * hash1(id) + .35 * (spots - .45)) * mix(mix(.5, 1., joint), .93, g_blur);
        g_high = (joint * .02 + spots * .012) * fine;
        rough = .85;
    } else if (look == 6 || look == 14) { // grass ground, and wild land
        vec2 w = v_at.xz;
        float big = cloudy(w * .035, 3), mid = noise(w * .45), tiny = noise(w * 9.) * .6 + noise(w * 23.) * .4;
        vec3 green = c * mix(vec3(.86, .92, .95), vec3(1.42, 1.16, 1.15), smoothstep(.25, .7, big));
        green *= .8 + .28 * mid;
        green *= mix(1., .62 + .76 * tiny, fine);
        g_high = tiny * .03 * fine;
        rough = .95;
        c = green;
        if (look == 14) { // stone on slopes, sand by the sea
            float steep = 1. - normalize(v_normal).y;
            float rocky = smoothstep(.2, .34, steep + (mid - .5) * .12);
            float layers = cloudy(vec2(v_at.y * 1.3 + big * 3., (w.x + w.y) * .12), 3);
            vec3 stone = vec3(.40, .37, .34) * (.6 + .8 * layers) * (.85 + .3 * tiny);
            c = mix(c, stone, rocky);
            g_high = mix(g_high, layers * .35 * fine, rocky);
            if (u_counts.z > .5) {
                float over = v_at.y - u_counts.y, shore = 1. - smoothstep(.7, 2.3, v_at.y - u_shore.x + (mid - .5) * 1.4);
                vec3 sand = vec3(.60, .49, .33) * (.88 + .16 * tiny + .1 * mid);
                c = mix(c, sand, shore * (1. - .7 * rocky));
                // Sand the tide has left: rippled, darker, with pools that mirror the sky.
                float flats = shore * (1. - smoothstep(-.1, .9, v_at.y - u_shore.x)) * (1. - rocky);
                float ripple = sin(w.y * 7. + 5. * noise(w * .35) + w.x * 1.5) * .5 + .5;
                float pool = flats * smoothstep(.57, .66, cloudy(w * .11 + 9., 3) + .06 * ripple);
                c *= 1. - flats * (.22 + .12 * ripple * fine);
                g_high = mix(g_high, ripple * .02 * fine, flats * (1. - pool));
                float wet = max(1. - smoothstep(-.05, .45, over), pool);
                c *= mix(1., .48, wet);
                rough = mix(mix(rough, .6, flats), mix(.25, .05, pool), wet);
            }
        }
    } else if (look == 7) { // sand
        float ripple = sin((uv.x + 1.5 * noise(uv * .7)) * 14. + uv.y * 3.) * .5 + .5;
        c *= .86 + .1 * ripple * fine + .14 * noise(uv * 19.);
        g_high = ripple * .012 * fine;
        rough = .92;
    } else if (look == 8) { // road
        float bits = noise(uv * 42.) * .6 + noise(uv * 90.) * .4;
        float patchy = cloudy(uv * .5, 3);
        c *= (.75 + .5 * patchy) * mix(1., .7 + .6 * bits, fine);
        g_high = bits * .006 * fine;
        rough = .82 - .2 * smoothstep(.55, .75, patchy);
    } else if (look == 9 || look == 10) { // leaves, grass blades
        rough = .8;
        float clumps = noise(uv * 4.5 + v_own * 40.) * .6 + noise(uv * 13.) * .4;
        c *= .55 + .85 * clumps;
        c *= mix(vec3(.85, .95, .9), vec3(1.2, 1.05, .8), v_own);
        if (look == 10) c *= .45 + .75 * clamp(p.y * 2.2, 0., 1.);
        else g_high = clumps * .22 * fine;
    } else if (look == 20) { // a window: glass with a room behind it, lit at night in some
        rough = .05;
        vec2 id = floor(p.xz / 2.1 + .5) + floor(p.y / 2.8) * 7. + floor(v_own * 97.);
        float lit = step(.45, hash1(id + 5.)) * u_counts.w;
        bool shop = glow > .05; // a shop: always lit, wide, and with full shelves
        if (shop) { id = vec2(floor(v_own * 97.), 3.); lit = 1.; glow = 0.; }
        vec3 warm = mix(vec3(1., .46, .13), vec3(1., .68, .32), hash1(id + 9.));
        warm = mix(warm, vec3(.45, .62, 1.), step(shop ? .6 : .86, hash1(id + 2.)));
        if (side.y < .6 && fine > .02) {
            // Where the eye's line meets the room's far wall, sides, floor or ceiling.
            vec3 out_ = normalize(v_normal), along = normalize(cross(vec3(0., 1., 0.), out_)), d = normalize(v_at - u_eye.xyz);
            float way = dot(dFdx(v_at), along) * dFdx(uv.x) + dot(dFdy(v_at), along) * dFdy(uv.x) < 0. ? -1. : 1.;
            vec3 go = vec3(dot(d, along) * way, d.y, max(-dot(d, out_), .02));
            vec3 room = vec3(2.1, 2.8, 2.6 + 1.5 * hash1(id + 21.)), in_ = vec3(fract(uv.x / 2.1 + .5) * 2.1, fract(uv.y / 2.8) * 2.8, 0.);
            if (shop) { room = vec3(6.1, 2.8, 4.5); in_.x = fract(uv.x / 6.1) * 6.1; }
            vec3 walls = (step(0., go) * room - in_) / (abs(go) + 1e-4) * sign(go);
            float t = min(walls.x, min(walls.y, walls.z));
            vec3 hit = in_ + go * t;
            vec3 tone = mix(vec3(.62, .55, .45), vec3(.42, .5, .55), hash1(id + 31.));
            if (t == walls.y) tone = go.y < 0. ? vec3(.3, .2, .13) * (.8 + .3 * step(.5, fract(hit.x * 2.5))) : vec3(.8);
            else if (t == walls.z || shop) { // a picture on the far wall, something standing before it
                vec2 on = abs(hit.xy - vec2(1.05, 1.6)) - vec2(.38, .28);
                tone = mix(tone, mix(vec3(.5, .2, .1), vec3(.1, .3, .4), hash1(id + 41.)), step(max(on.x, on.y), 0.));
                if (shop) { // rows of goods
                    vec2 spot = vec2((t == walls.z ? hit.x : hit.z + 9.) * 4.5, hit.y * 2.2);
                    vec2 on_ = fract(spot), which = floor(spot);
                    tone = vec3(.25, .17, .11);
                    if (on_.y > .12 && on_.y < .55 + .35 * hash1(which + id) && abs(on_.x - .5) < .42) tone = (.3 + .17 * cos(6.283 * (hash1(which * 1.7 + id) + vec3(0., .33, .67)))) * (.45 + .8 * hash1(which + 7.));
                } else if (hit.y < .75 + .5 * hash1(id + 51.) && abs(hit.x - .9) < .65) tone = vec3(.17, .11, .07);
            }
            float lamp_ = 1.2 / (.5 + length(hit - vec3(1.05, 2.4, 1.3)) * .9);
            if (shop) lamp_ = 1.9 / (.8 + length(hit - vec3(clamp(hit.x, 1., 5.1), 2.5, 2.)) * .7);
            float drawn = shop ? 0. : smoothstep(.0, .05, abs(in_.x - 1.05) - .62 - .3 * hash1(id + 61.)); // curtains
            vec3 day = tone * mix(vec3(.10, .11, .12), vec3(.02), u_counts.w) * (1.4 - hit.z / room.z);
            vec3 inside = mix(day, tone * warm * lamp_ * (.7 + .7 * hash1(id)), lit);
            vec3 cloth = vec3(.75, .68, .58) * (.75 + .25 * sin(in_.x * 46.)) * mix(vec3(.16), warm * .6, lit);
            inside = mix(inside, cloth, drawn);
            c = mix(c * .35, inside, fine);
            glow = mix(glow + lit * .8, 1., fine);
            if (fine < 1. && fine > 0.) c = max(c, vec3(0.));
            g_room = fine;
        } else {
            c = mix(c * .35, shop ? warm * .55 : warm, lit);
            glow += lit * (.55 + .5 * hash1(id));
        }
        clear = mix(1., .6, lit);
    } else if (look == 19) { // one leaf of many
        rough = .62;
        c *= mix(vec3(.88, .95, .9), vec3(1.16, 1.04, .85), v_own);
    } else if (look == 11) { // a wall with windows, lit at night
        vec2 b = uv / vec2(1.9, 2.8);
        vec2 f = fract(b), id = floor(b) + floor(v_own * 97.);
        rough = .85;
        if (side.y < .6) {
            float in_x = smoothstep(.27, .285, f.x) * (1. - smoothstep(.715, .73, f.x));
            float in_y = smoothstep(.27, .28, f.y) * (1. - smoothstep(.77, .78, f.y));
            float pane = in_x * in_y;
            float frame = smoothstep(.22, .23, f.x) * (1. - smoothstep(.77, .78, f.x)) * smoothstep(.235, .24, f.y) * (1. - smoothstep(.805, .81, f.y));
            float bars = max(step(abs(f.x - .5), .012), step(abs(f.y - .55), .008));
            c *= .92 + .12 * noise(uv * 11.) - .1 * smoothstep(.5, 0., p.y) * noise(uv * 2.);
            c = mix(c, vec3(.82, .80, .75), frame * (1. - pane));
            float lit = step(.42, hash1(id + 5.)) * u_counts.w;
            vec3 warm = mix(vec3(1., .62, .27), vec3(1., .83, .55), hash1(id + 9.));
            vec3 inside = mix(vec3(.05, .065, .08), warm, lit);
            c = mix(c, mix(inside, vec3(.75), bars), pane);
            glow = mix(glow, lit * (1.6 + 1.2 * hash1(id)) * (1. - bars) * (.65 + .5 * f.y), pane);
            rough = mix(rough, .06, pane * (1. - bars));
            clear = pane * (1. - bars) * .8;
            g_high = (frame - pane * 2.) * .025 * fine;
        }
    } else if (look == 21) { // painted plaster: uneven, and stained by rain near the ground and the eaves
        float soft = cloudy(uv * .9 + v_own * 13., 4), tiny = noise(uv * 34.);
        float drips = noise(vec2(uv.x * 5., uv.y * .35)) * noise(vec2(uv.x * 17., uv.y * .6));
        c *= .84 + .26 * soft + .05 * tiny * fine;
        c *= 1. - .34 * smoothstep(1.5, .1, p.y + soft) - .16 * drips;
        c = mix(c, c * vec3(.93, .97, .88), smoothstep(.45, .7, soft));
        g_high = (tiny * .0035 + soft * .01) * fine;
        rough = .9;
    } else if (look == 12) { // shiny paint
        rough = .3;
        clear = .55;
    } else if (look == 13) { // roof tiles
        vec2 b = vec2(uv.x / .32, p.y / .26 + uv.y * .001);
        if (side.y > .95) b = uv / .3;
        b.x += .5 * mod(floor(b.y), 2.);
        vec2 f = fract(b), id = floor(b);
        float curve = 1. - pow(abs(f.x - .5) * 2., 2.);
        float lap = smoothstep(0., .16, f.y);
        c *= mix((.7 + .45 * hash1(id)) * mix(.5, 1., lap) * (.75 + .3 * curve), .84, g_blur);
        g_high = (curve * .02 + (1. - f.y) * .025) * fine;
        rough = .8;
    } else if (look == 15) { // rough rock
        float big = cloudy(uv * .9 + v_own * 31., 4), small = noise(uv * 8.);
        c *= .55 + .75 * big + .15 * small;
        c = mix(c, vec3(.22, .30, .12), smoothstep(.55, .95, n.y) * smoothstep(.35, .6, big) * .8);
        g_high = (big * .16 + small * .012) * fine;
        rough = .92;
    } else if (look == 16) { // concrete
        vec2 b = fract(uv / 2.4);
        float seam = smoothstep(.0, .012, min(min(b.x, 1. - b.x), min(b.y, 1. - b.y)));
        c *= (.82 + .3 * cloudy(uv * 1.3, 4)) * mix(.65, 1., seam);
        g_high = seam * .01 * fine;
        rough = .85;
    } else if (look == 17) { // snow
        rough = .65;
        c *= .93 + .09 * noise(uv * 2.);
        g_high = noise(uv * 3.) * .02 * fine;
    } else if (look == 22) { // marble: polished, with veins
        float bend = cloudy(uv * 1.3 + v_own * 17., 4), vein = abs(sin((uv.x * .8 + uv.y * 1.1 + bend * 5.) * 2.2));
        float thin = pow(1. - vein, 9.) + .5 * pow(1. - abs(sin((uv.x - uv.y * .7 + bend * 6.) * 3.1)), 14.);
        c *= mix(1.02, .86, smoothstep(.35, .7, bend));
        c = mix(c, c * vec3(.34, .33, .36), clamp(thin, 0., 1.) * .8);
        rough = .28;
        clear = .9;
    } else if (look == 23) { // iron that rusts
        float eaten = cloudy(uv * 1.9 + v_own * 11., 5), grit = noise(uv * 46.);
        float gone = smoothstep(.40, .56, eaten + .1 * (grit - .5));
        vec3 rusty = mix(vec3(.20, .065, .022), vec3(.50, .19, .055), cloudy(uv * 7., 3)) * (.7 + .5 * grit);
        c = mix(c * .8, rusty, gone);
        metal = 1. - gone;
        rough = mix(.38, .95, gone);
        g_high = gone * (.006 + .008 * eaten + .003 * grit) * fine;
    } else if (look == 24) { // chrome
        rough = .04;
        metal = 1.;
        c = mix(c, vec3(.9), .5);
    } else if (look == 25) { // gravel: pebbles of all sizes
        vec2 q = uv * 11., id = floor(q);
        float near = 9., one = 0.;
        for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) {
            vec2 k = id + vec2(x, y), at = k + .2 + .6 * hash2(k);
            float d = length(q - at) / (.45 + .5 * hash1(k + 3.));
            if (d < near) { near = d; one = hash1(k + 9.); }
        }
        float top = sqrt(max(1. - near * near, 0.));
        c *= mix(.3, .6 + .75 * one, smoothstep(0., .5, top)) * (.85 + .3 * noise(uv * 60.));
        c = mix(c, c * mix(vec3(1.15, 1., .85), vec3(.85, .95, 1.1), fract(one * 7.)), .6);
        g_high = top * .028 * fine;
        rough = .88;
    } else if (look == 26) { // bark: deep cracks running up
        float twist = noise(uv * vec2(2., .6)) * 1.6;
        float ridge = abs(fract(uv.x * 5.5 + twist + .4 * noise(uv * vec2(9., 2.5))) - .5) * 2.;
        float cross_ = noise(vec2(uv.x * 9., uv.y * 5.)), high = smoothstep(.12, .7, ridge) * (.65 + .5 * cross_);
        c *= .35 + .9 * high + .15 * noise(uv * 30.);
        c = mix(c, vec3(.17, .22, .08), smoothstep(.55, .8, noise(uv * 1.1 + 5.)) * .35);
        g_high = high * .04 * fine;
        rough = .95;
    } else if (look == 27) { // leather
        vec2 q = uv * 34., id = floor(q);
        float near = 9., second = 9.;
        for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) {
            vec2 k = id + vec2(x, y);
            float d = length(q - k - hash2(k));
            if (d < near) { second = near; near = d; } else second = min(second, d);
        }
        float crease = smoothstep(.0, .25, second - near);
        c *= (.72 + .3 * crease) * (.85 + .3 * cloudy(uv * 3., 3));
        g_high = crease * .0016 * fine;
        rough = .48;
    } else if (look == 28) { // ice: clear, cracked and white inside
        float deep = cloudy(uv * 1.5 + v_own * 7., 4), crack = pow(1. - abs(sin((uv.x + deep * 3.) * 3.)), 18.) + pow(1. - abs(sin((uv.y * 1.3 - deep * 4.) * 2.3)), 22.);
        c = mix(c * vec3(.35, .62, .78), vec3(.85, .95, 1.), clamp(crack * .8 + smoothstep(.5, .8, deep) * .5, 0., 1.));
        glow += .06;
        g_high = deep * .01 * fine;
        rough = .12;
        clear = 1.;
    } else if (look == 29) { // lava: a dark crust that drifts on fire
        vec2 w = side.y > .6 ? v_at.xz : uv;
        float t = u_eye.w * .05, flow_ = cloudy(w * .5 + vec2(t, -t * .6), 4), skin_ = cloudy(w * 1.7 + flow_ * 3. - t, 4);
        float hot = smoothstep(.56, .36, skin_ + .18 * (flow_ - .5));
        c = mix(vec3(.035, .026, .024) * (.6 + skin_), mix(vec3(1., .11, .01), vec3(1., .55, .12), hot * hot), hot);
        glow += hot * (1. + 2.6 * hot);
        g_high = (1. - hot) * skin_ * .09 * fine;
        rough = .8;
    } else if (look == 18) { // cloth and skin
        rough = .9;
        c *= .94 + .1 * noise(uv * 60.) * fine;
    }
}

// Blocks: sixteen dots along each side, like a picture made by hand.
void blocky(int look, vec3 p, vec3 n, inout vec3 c, inout float rough, inout float glow, inout float clear) {
    vec3 side = abs(n);
    if (look == 49 || look == 50) { // grass and flowers stand on two crossed sheets; n says where on them
        vec2 uv = n.xy;
        uv.y = n.z;
        float col = floor(uv.x * 16.), row = floor(uv.y * 16.);
        float who = hash1(floor(v_at.xz) + 3.);
        if (look == 49) {
            float high = 3. + 9. * hash1(vec2(col, floor(who * 31.)));
            if (row > high || hash1(vec2(col, 9. + floor(who * 31.))) < .28) discard;
            c *= .55 + .55 * uv.y + .25 * hash1(vec2(col, row));
        } else {
            vec2 q = vec2(col - 7.5, row - 10.5);
            float head = step(dot(q, q), 7.5), stem = step(abs(col - 7.5), .6) * step(row, 9.), leaf = step(abs(q.x + 2.), 1.1) * step(abs(row - 3.), 1.1);
            if (head + stem + leaf < .5) discard;
            c = head > .5 ? (dot(q, q) < 1.6 ? vec3(.75, .50, .06) : c * (.8 + .3 * hash1(vec2(col, row)))) : vec3(.10, .26, .05) * (.7 + .5 * uv.y);
        }
        rough = .9;
        return;
    }
    vec2 uv = side.y > .6 ? p.xz : side.x > side.z ? p.zy : p.xy;
    vec2 id = floor(uv), f = fract(uv), px = floor(f * 16.);
    float dots = max(length(dFdx(uv)), length(dFdy(uv)));
    float fine = 1. - smoothstep(.05, .16, dots); // from far off only the middle colour is left
    vec3 cell = floor(v_at - v_normal * .1);
    float own = hash1(cell.xz + cell.y * 7.1);
    float r = mix(.5, hash1(px + id * 17. + own * 90.), fine), big = mix(.5, hash1(floor(px / 2.) + id * 9. + own * 50.), fine);
    float edge = mix(1., (px.x < 1. || px.y < 1. || px.x > 14. || px.y > 14.) ? .93 : 1., fine);
    vec3 dirt = vec3(.235, .135, .070), stone = vec3(.235, .232, .225);
    float shade = .80 + .26 * r + .14 * big;
    rough = .93;
    if (look == 32) { // stone
        float crack = step(.80, hash1(vec2(floor((px.x + px.y * .5) / 4.), px.y) + own * 40.)) * fine;
        shade = .84 + .16 * r + .20 * big - .20 * crack;
    } else if (look == 33) shade = .66 + .44 * r + .24 * big; // dirt
    else if (look == 34) shade = .74 + .34 * r + .18 * big; // grass from above
    else if (look == 35) { // and from the side: it hangs over the dirt
        float hang = 11.5 - 2.6 * hash1(vec2(px.x, own * 31.));
        shade = .68 + .42 * r + .2 * big;
        if (f.y * 16. < mix(11.8, hang, fine)) c = dirt;
    } else if (look == 36) shade = .88 + .15 * r + .08 * big; // sand
    else if (look == 37 || look == 54) { // bark
        float line = mix(.5, hash1(vec2(px.x + own * 7., floor(px.y / 5. + hash1(vec2(px.x, 2.)) * 3.))), fine);
        shade = .62 + .58 * line + .1 * r;
        if (look == 54) { shade = .92 + .12 * r; if (hash1(vec2(floor(px.x / 5.) + own * 9., px.y)) > .80) shade = mix(.9, .22, fine); }
    } else if (look == 38) { // the end of a trunk: rings
        float ring = max(abs(px.x - 7.5), abs(px.y - 7.5));
        shade = ring > 7. ? .5 : mix(.85, .78 + .28 * step(1., mod(ring, 2.5)), fine) + .1 * r;
    } else if (look == 39) { // leaves: dark gaps between light ones
        shade = mix(.72, r < .24 ? .30 : .55 + .62 * big + .16 * r, fine);
        rough = .8;
    } else if (look == 40) { // planks
        float board = floor(px.y / 4.);
        float end = step(abs(px.x - floor(hash1(vec2(board, 4.)) * 15.)), .4);
        shade = .78 + .16 * hash1(vec2(board, own * 20.)) + .16 * mix(.5, hash1(vec2(floor(px.x / 5.) + board * 3., px.y)), fine);
        shade *= mix(1., (mod(px.y, 4.) < 1. || end > .5) ? .62 : 1., fine);
    } else if (look == 41 || look == 53) { // cobble and gravel: rounded stones
        float k = look == 41 ? 3.2 : 5.5, near_ = 9., next_ = 9., which = 0.;
        vec2 g = (px + .5) / 16. * k;
        for (int a = -1; a < 2; a++) for (int b = -1; b < 2; b++) {
            vec2 i = floor(g) + vec2(a, b), w = mod(i, ceil(k));
            float d = length(i + .2 + .6 * hash2(w + 3.) - g);
            if (d < near_) { next_ = near_; near_ = d; which = hash1(w + 8.); } else next_ = min(next_, d);
        }
        shade = mix(.82, (.62 + .5 * which + .1 * r) * mix(.45, 1., smoothstep(.02, .22, next_ - near_)), fine);
    } else if (look == 42) { // glass: a frame, and a few streaks
        bool frame = px.x < 1. || px.y < 1. || px.x > 14. || px.y > 14.;
        float streak = mod(px.x + px.y, 16.);
        if (!frame && !(streak > 5. && streak < 7. && px.x > 2. && px.x < 9.)) discard;
        rough = .2;
        clear = .5;
        shade = 1.;
    } else if (look == 43 || look == 51) { // bricks, small or large
        vec2 size = look == 43 ? vec2(8., 4.) : vec2(16., 8.);
        float row = floor(px.y / size.y), at = px.x + mod(row, 2.) * size.x * .5;
        bool joint = mod(px.y, size.y) < 1. || mod(at, size.x) < 1.;
        shade = .84 + .22 * hash1(vec2(floor(at / size.x), row) + own) + .1 * r;
        if (joint) { c = mix(c, look == 43 ? vec3(.42, .39, .35) : c * .5, mix(.25, 1., fine)); }
    } else if (look == 44) { shade = .94 + .07 * r; rough = .7; } // snow
    else if (look == 45) { if (f.y * 16. < mix(11.5, 12. - 2. * hash1(vec2(px.x, own * 9.)), fine)) { c = dirt; shade = .68 + .42 * r + .2 * big; } else shade = .96; }
    else if (look == 46) { // ore: coloured bits in stone
        vec2 q = floor(px / 2.);
        float bit = step(.70, hash1(q + own * 23.)) * step(.5, min(min(q.x, 7. - q.x), min(q.y, 7. - q.y)) + .0);
        bit = mix(.22, bit, fine);
        shade = mix(.84 + .16 * r + .2 * big, .8 + .5 * r, bit);
        c = mix(stone, c, bit);
        glow += bit * .05;
        rough = mix(.93, .35, bit);
    } else if (look == 47) { // crystal: lit from inside
        float facet = hash1(floor(vec2(px.x + px.y, px.x - px.y) / 5.) + own * 9.);
        shade = .7 + .6 * facet;
        rough = .25;
        clear = .5;
    } else if (look == 48) { // a torch: wood, and its flame
        if (n.y > .5 || fract(p.y) > .50) { c = vec3(1., .62, .22); glow = 1.; shade = 2.4; }
        else shade = .8 + .3 * r;
    } else if (look == 55) { // cracks over a block that's being dug: more, the more glow
        vec2 q = px - 7.5;
        float ray = abs(fract(atan(q.y, q.x) * .9549 + .13 * hash1(floor(px / 2.))) - .5), out_ = max(abs(q.x), abs(q.y)) / 8.;
        if (ray < .5 - .11 / (.25 + out_) || out_ > glow * 1.1 || hash1(px + 5.) < .15) discard;
        c = vec3(.01); glow = 0.; shade = 1.;
    } else shade = .93 + .1 * r; // one even colour
    c *= shade * edge;
}

vec3 bumpy(vec3 n, vec3 at) {
#ifdef BARE
    return n;
#endif
    vec3 px = dFdx(at), py = dFdy(at);
    float hx = dFdx(g_high), hy = dFdy(g_high);
    vec3 a = cross(py, n), b = cross(n, px);
    float det = dot(px, a);
    vec3 slope = sign(det) * (hx * a + hy * b);
    return normalize(max(abs(det), 1e-9) * n - slope);
}

#ifdef BARE // without a graphics card
#define far_off air
#define LIGHTS 6
#else
#define far_off heaven
#define LIGHTS 16
#endif

// How light bounces off: the usual GGX, with cheap visibility.
float shine(vec3 n, vec3 v, vec3 l, float rough) {
    vec3 h = normalize(v + l);
    float a = rough * rough, a2 = a * a;
    float nh = max(dot(n, h), 0.), d = nh * nh * (a2 - 1.) + 1.;
    float lh = max(dot(l, h), .05);
    return a2 / (PI * d * d) / (4. * lh * lh * (rough + .5));
}

void main() {
    vec3 way = u_eye.xyz - v_at;
    float far = length(way);
    vec3 v = way / far;
    if (u_hero.w > 0.) { // a tree between the camera and the one it follows is seen through
        vec3 to = u_hero.xyz - u_eye.xyz;
        float along = dot(-way, to) / dot(to, to);
        if (along < .93 && along > 0. && v_at.y > u_hero.y - u_hero.w * .25) {
            float off = length(-way - to * along) / u_hero.w;
            ivec2 d = ivec2(gl_FragCoord.xy) & 3;
            float grain = float(((d.x ^ d.y) & 1) * 8 + (d.y & 1) * 4 + (((d.x ^ d.y) >> 1) & 1) * 2 + (d.y >> 1)) / 16.;
            if (grain + .06 > smoothstep(.55, 1., off) * 1.1) discard;
        }
    }
    vec3 n = normalize(v_normal);
    vec3 face_way = cross(dFdx(v_at), dFdy(v_at));
    if (dot(face_way, v) < 0.) face_way = -face_way;
    if (dot(n, face_way) < 0. && int(v_look + .5) != 19) n = -n;
    vec3 c = v_color.rgb;
    float rough = .8, metal = 0., glow = v_color.a, clear = 0.;
    int look = int(v_look + .5);
    bool block = look >= 32;
    vec3 shines = vec3(0.);
    if (look == 30) { // from a file: its pictures say what it's like
        vec2 uv = v_worn.xy, dx = dFdx(uv), dy = dFdy(uv);
        vec4 wears = floor(v_wears);
        rough = v_worn.z; metal = v_worn.w; g_high = 0.;
        if (wears.x >= 0.) {
            vec4 dot_ = textureGrad(u_pile, vec3(uv, wears.x), dx, dy);
            if (v_wears.x - wears.x > .05 && dot_.a < (v_wears.x - wears.x - .1) / .8) discard;
            c *= pow(dot_.rgb, vec3(2.2));
        }
        if (wears.z >= 0.) {
            vec3 how = textureGrad(u_pile, vec3(uv, wears.z), dx, dy).rgb;
            rough *= how.g; metal *= how.b;
            if (v_wears.z - wears.z > .1) c *= how.r;
        }
        if (wears.w >= 0.) { shines = pow(textureGrad(u_pile, vec3(uv, wears.w), dx, dy).rgb, vec3(2.2)) * v_color.a; glow = 0.; }
        if (wears.y >= 0.) {
            vec3 bump = textureGrad(u_pile, vec3(uv, wears.y), dx, dy).xyz * 2. - 1.;
            vec3 px = dFdx(v_at), py = dFdy(v_at), qx = cross(py, n), qy = cross(n, px);
            vec3 t = qx * dx.x + qy * dy.x, b = qx * dx.y + qy * dy.y;
            float big = max(dot(t, t), dot(b, b));
            if (big > 0.) { float k = inversesqrt(big); n = normalize(t * bump.x * k - b * bump.y * k + n * max(bump.z, .1)); }
        }
        rough = clamp(rough, .05, 1.);
    } else if (block) blocky(look, v_local, v_local_normal, c, rough, glow, clear);
    else surface(look, v_local, normalize(v_local_normal), far, c, rough, metal, glow, clear);
    if (look == 49 || look == 50) n = vec3(0., 1., 0.);
    vec3 flat_n = n, coat = n;
    bool leafy = look == 9 || look == 10 || look == 19;
    float coat_rough = .1;
    if (u_weather.y > .01) { // rain darkens what soaks it up, and lies on what's flat
        float wet = u_weather.y * smoothstep(-.3, .6, n.y) * (block ? smoothstep(.6, .95, v_sky) : 1.), flat_ = smoothstep(.93, .99, n.y);
        float soaks = (1. - metal) * smoothstep(.45, .8, rough);
        bool ground_ = look == 8 || look == 5 || look == 16 || look == 7 || look == 14 || look == 6 || look == 0 || look == 4 || block;
        float low = cloudy(v_at.xz * .21 + 3.7, 3) + .12 * noise(v_at.xz * 1.7);
        float pool = ground_ && look != 6 ? flat_ * smoothstep(.74 - .34 * u_weather.y, .80 - .30 * u_weather.y, low) : 0.;
        if (look == 14) pool *= .6;
        c *= mix(1., leafy ? .8 : .5, wet * soaks);
        c *= mix(1., .7, pool);
        rough = mix(rough, leafy ? .45 : .38, wet);
        pool *= block ? wet : 1.;
        g_high *= 1. - pool;
        float film_ = leafy || look == 18 ? .15 : look == 6 ? .2 : .75;
        clear = max(clear, max(wet * film_, pool));
        coat_rough = mix(mix(.34, .1, clamp(clear - wet * .6, 0., 1.)), .035, pool);
        if (u_weather.x > .02 && far < 40.) { // rings where drops land
            vec2 slope = vec2(0.);
            for (int k = 0; k < 2; k++) {
                vec2 q = v_at.xz * (k == 0 ? 3.1 : 4.7) + float(k) * 7.7, id = floor(q);
                float when = u_eye.w * 1.5 + hash1(id + float(k)) * 9., age = fract(when);
                vec2 to = fract(q) - .5 - (hash2(id + floor(when)) - .5) * .5;
                float d = length(to), ring = sin((d - age * .5) * 42.) * smoothstep(.12, 0., abs(d - age * .5)) * (1. - age) * step(hash1(id + floor(when) + 3.), u_weather.x);
                slope += to / max(d, .01) * ring;
            }
            coat = normalize(coat + vec3(slope.x, 0., slope.y) * .22 * flat_ * mix(.25, 1., pool) * (1. - far / 40.));
        }
        vec3 rough_coat = block ? n : bumpy(n, v_at);
        coat = normalize(mix(coat, rough_coat, .35 * (1. - pool) * wet));
    }
    if (!block) n = bumpy(n, v_at);
    if (look == 10) n = normalize(vec3(n.x * .3, 1., n.z * .3));

    float nl = max(dot(n, u_sun.xyz), 0.);
    float lit = nl > 0. || leafy ? sunny(v_at, look == 10 || look == 49 || look == 50 ? vec3(0., 1., 0.) : flat_n) : 0.;
#ifndef LITE
    if (u_seen.z > .5 && lit > .01 && nl > 0. && far < 60. && !leafy) { // the thin shadow right where things meet
        vec3 hit = follow(v_at + flat_n * (.01 + far * .002), u_sun.xyz, .03 + far * .002, 1.25, 9, 2.);
        if (hit.z > 0.) lit *= smoothstep(.3, .6, hit.z / (.5 + far * .03));
    }
    vec4 near_by = around_here(v_at);
#else
    vec4 near_by = vec4(0., 0., 0., 1.);
#endif
    vec3 f0 = mix(vec3(.04), c, metal);
    vec3 matte = c * (1. - metal) * (1. - g_room);
    if (block) lit *= smoothstep(.05, .6, v_sky); // past where shadows are drawn, caves are dark too
    float open = near_by.a * (block ? max(v_sky * v_sky, .012) : 1.);
    vec3 sum = matte * u_sunlight.rgb * nl * lit;
#ifdef BARE
    if (rough < .6)
#endif
    sum += u_sunlight.rgb * nl * lit * shine(n, v, u_sun.xyz, max(rough, .12)) * f0;
    if (clear > 0.) sum += u_sunlight.rgb * nl * lit * shine(coat, v, u_sun.xyz, max(coat_rough, .07)) * .04 * clear;
    if (leafy) { // light comes through
        float through = pow(max(dot(-v, u_sun.xyz), 0.), 3.) * .9 + max(dot(-n, u_sun.xyz), 0.) * .35;
        sum += matte * vec3(1.1, 1.15, .5) * u_sunlight.rgb * through * lit;
    }
    // Light from the whole sky, from the ground, and a little bounce.
    vec3 high = mix(u_horizon.rgb, u_zenith.rgb, .55);
    vec3 around = mix(u_ground.rgb * 1.5, high * 1.55, n.y * .5 + .5) + u_horizon.rgb * .3 * max(dot(n, vec3(u_sun.x, 0., u_sun.z)), 0.);
    sum += matte * (around * (leafy ? 1.25 : block ? 1.55 : 1.) * open + near_by.rgb);
    float edge = pow(1. - max(dot(n, v), 0.), 5.);
    float smooth_ = 1. - rough;
    vec3 r = reflect(-v, n);
    vec3 mirror = mix(u_ground.rgb, far_off(r), .1 + .9 * smoothstep(-.25, .15, r.y)) * mix(1., open, .8);
    vec3 share = (f0 + (max(vec3(smooth_), f0) - f0) * edge) * smooth_ * smooth_ * (metal > .5 ? 1.6 : 1.);
#ifndef LITE
    if (clear < .1 && max(share.r, max(share.g, share.b)) > .04) mirror = mirrored(v_at, flat_n, r, rough, far, mirror);
#endif
    sum += mirror * share;
    if (clear > 0.) { // glass, lacquer, or water lying on top
        float rim = .03 + .97 * pow(1. - max(dot(coat, v), 0.), 5.);
        r = reflect(-v, coat);
        if (dot(r, flat_n) < 0.) r = reflect(r, flat_n);
        vec3 over = mix(u_ground.rgb, far_off(r), smoothstep(-.15, .1, r.y)) * mix(1., open, .8);
#ifndef LITE
        if (rim * clear > .012) over = mirrored(v_at, flat_n, r, coat_rough, far, over);
#endif
        sum = mix(sum, over, rim * clear);
    }
    int count = int(u_counts.x);
    for (int i = 0; i < LIGHTS; i++) {
        if (i >= count) break;
        vec3 to = u_lights[i].xyz - v_at;
        float d2 = dot(to, to), reach = u_lights[i].w;
        if (d2 > reach * reach) continue;
        vec3 l = to * inversesqrt(d2);
        float fade = 1. - d2 / (reach * reach);
        float power = fade * fade / (1. + d2 * .35);
        if (u_light_colors[i].w > .5) {
            float cone = dot(-l, u_light_ways[i].xyz);
            power = fade * fade / (1. + d2 * .02) * smoothstep(u_light_ways[i].w, mix(u_light_ways[i].w, 1., .55), cone);
        }
        if (power < .0005) continue;
#ifndef LITE
        if (u_seen.z > .5 && i < 5 && far < 45. && power > .01 && !leafy) { // what's in the light's way, where the picture shows it
            float d = sqrt(d2);
            vec3 hit = follow(v_at + flat_n * (.02 + far * .003), l, min(d * .035, .3) + .02, 1.18, 12, 1.2);
            if (hit.z > 0. && hit.z < d * .85) power *= .12;
        }
#endif
        float face = max(dot(n, l), 0.);
        if (leafy) face = face * .6 + .4;
        vec3 bright = u_light_colors[i].rgb * power * face;
        sum += matte * bright + bright * f0 * min(shine(n, v, l, max(rough, .15)), 8.);
        if (clear > 0.) sum += u_light_colors[i].rgb * power * max(dot(coat, l), 0.) * min(shine(coat, v, l, max(coat_rough, .14)), 60.) * .04 * clear;
    }
    if (block) sum += c * vec3(1.25, .74, .36) * glow * glow * (look == 47 ? 2.2 : 1.9); // light of torches nearby
    else sum += c * glow + shines;
    if (look == 47) sum += c * glow * 1.6;
    o_color = vec4(edge_of_view(misty(sum, v_at), v_at), 1.);
}
