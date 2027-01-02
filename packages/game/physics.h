/* How things fall, tumble, stack, float and crash.
 *
 * This file is the source of physics.js too: `rove run tools/physics.rv`
 * writes it. So it keeps to what both languages have: numbers, whole
 * numbers, arrays and functions.
 *
 * Each picture is done in small steps. What touches what is worked out
 * once, before them: a touch for each place where two bodies meet. Then, in
 * every small step, each touch pushes its two bodies apart just enough, and
 * rubs. Bodies that lie still fall asleep and cost next to nothing. */
#ifndef ROVE_PHYSICS_H
#define ROVE_PHYSICS_H
#include "blocks.h"

/* ---- What's kept for each body, touch, car and rope ---- */
enum { /* body */
    PX, PY, PZ, QX, QY, QZ, QW, VX, VY, VZ, WX, WY, WZ, LIGHT, LA, LB, LC, HW, HH, HD, BALL, REACH, BOUNCE, RUB, WEIGHT,
    STILL, ASLEEP, BUMP, WET, PUSH, R00, R01, R02, R10, R11, R12, R20, R21, R22, I00, I01, I02, I11, I12, I22,
    GX, GY, GZ, TX, TY, TZ, KIND, CAR, HITX, HITZ, HITV, HELD, JOINED, GROUP, NB
};
enum { NOTHING = 0, SOLID = 1, WALKER = 2 }; /* KIND */
enum { /* touch */
    KEY, TA, TB, NX, NY, NZ, GAP, AX, AY, AZ, BX, BY, BZ, SX, SY, SZ, UX, UY, UZ,
    A1, A2, A3, A4, A5, A6, A7, A8, A9, B1, B2, B3, B4, B5, B6, B7, B8, B9,
    C1, C2, C3, C4, C5, C6, C7, C8, C9, D1, D2, D3, D4, D5, D6, D7, D8, D9,
    NM, SM, UM, JN, JS, JU, CLOSING, GRIP, SPRINGY, MOST, NT
};
enum { /* car */
    BODY, GAS, WHEEL, BRAKING, DRIVEN, TOP, POWER, HOLD, BETWEEN, AHEAD, ASIDE, DOWN, OVER, FLOOD, SPOTS, DIPS = 26, NC = 30
};
enum { /* joint: its kind, two bodies, then in each body's own ways a place, an axis and a way across it */
    LK, L1, L2, LP, LQ = 6, LX = 9, LY = 12, LU = 15, LV = 18, LLOW = 21, LHIGH, LMOTOR, LPOWER, LBREAK, LSTIFF, LDAMP, LLONG,
    LI = 29, LFORCE = 38, LANGLE, NJ
};
enum { GONE = 0, BALL_JOINT = 1, HINGE = 2, FIXED = 3, SLIDE = 4, SPRING = 5 }; /* LK */
enum { RA, RB, OX, OY, OZ, EX, EY, EZ, LONG, NR };
enum { HASH = 16384, STEPS = 4 };

static num *B = 0, *T = 0, *LAST = 0, *K = 0, *R = 0, *W = 0, *G = 0, *H = 0, *LH = 0, *Z = 0;
static int nb = 1, room_b = 0, nt = 0, nl = 0, room_t = 0, nk = 0, room_k = 0, nr = 0, room_r = 0, nw = 0, room_w = 0, ng = 0, room_g = 0;
static num *J = 0;
static int nj = 0, room_j = 0;
static int cells = 0;
static num land_size = 0, land_gap = 1, sea_y = -1000, edge_ = 1e9, PULL = 14, SAG = 0.13;
static num back_rate = 0, back_share = 1, back_less = 0;
/*c*/static num V_[48]; /*js const V_ = new Float64Array(48);*/
/*c*/static num F[15], E[15], M[9], MA[9], P2[64], Q2[64], P3[3], Q3[3]; /*js const F = new Float64Array(15), E = new Float64Array(15), M = new Float64Array(9), MA = new Float64Array(9), P2 = new Float64Array(64), Q2 = new Float64Array(64), P3 = new Float64Array(3), Q3 = new Float64Array(3); */

/*c*/static void rp_unjoin(int j);
static num clamp_(num v, num low, num high) { return v < low ? low : v > high ? high : v; }

/* ---- The world: ground, walls, sea ---- */
static void rp_land(int n, num size, num gap, num half) {
    LH = more_room(LH, n * n);
    cells = n; land_size = size; land_gap = gap; edge_ = half;
}
static void rp_height(int i, num y) { LH[i] = y; }
static void rp_sea(num y) { sea_y = y; }
static num ground(num x, num z) {
    if (bhigh > 0) return rb_top(x, z);
    if (cells == 0) return 0;
    num fx = clamp_((x + land_size / 2) / land_gap, 0, cells - 1.001), fz = clamp_((z + land_size / 2) / land_gap, 0, cells - 1.001);
    int ix = FLOOR(fx), iz = FLOOR(fz);
    fx -= ix; fz -= iz;
    num a = LH[iz * cells + ix], b = LH[iz * cells + ix + 1], c = LH[(iz + 1) * cells + ix], d = LH[(iz + 1) * cells + ix + 1];
    /* The two triangles the ground is drawn with. */
    if (fx > fz) return a + (b - a) * fx + (d - b) * fz;
    return a + (c - a) * fz + (d - c) * fx;
}

/* A wall: middle x and z, half its width and depth, sine and cosine of its
 * turn, its bottom and top, and how much it rises per metre along its own z
 * (a ramp). Kept by the 8 metre squares it's near. */
enum { NW = 24 };
static int square(num x, num z) { return ((FLOOR(x / 8) * 31 + FLOOR(z / 8) * 1009) % HASH + HASH) % HASH; }
static void rp_wall(num x, num z, num hw, num hd, num turn, num low, num high, num tilt) {
    if (nw == room_w) { W = more_room(W, (room_w + 256) * NW); room_w += 256; }
    if (!G) { G = more_room(G, HASH); for (int i = 0; i < HASH; i++) G[i] = -1; }
    int w = nw * NW;
    num s = sin(turn), c = cos(turn), st = sin(tilt), ct = cos(tilt), hh = (high - low) / 2;
    W[w] = x; W[w + 1] = z; W[w + 2] = hw; W[w + 3] = hd; W[w + 4] = s; W[w + 5] = c; W[w + 6] = low; W[w + 7] = high; W[w + 8] = tilt;
    /* As a box: its middle, three ways and half sizes. */
    W[w + 9] = x; W[w + 10] = (low + high) / 2; W[w + 11] = z;
    W[w + 12] = c; W[w + 13] = 0; W[w + 14] = -s;
    W[w + 15] = s * st; W[w + 16] = ct; W[w + 17] = c * st;
    W[w + 18] = s * ct; W[w + 19] = -st; W[w + 20] = c * ct;
    W[w + 21] = hw; W[w + 22] = hh; W[w + 23] = hd;
    num r = sqrt(hw * hw + hd * hd) + 4;
    for (int iz = FLOOR((z - r) / 8); iz <= FLOOR((z + r) / 8); iz++) for (int ix = FLOOR((x - r) / 8); ix <= FLOOR((x + r) / 8); ix++) {
        if (ng == room_g) { H = more_room(H, (room_g + 1024) * 2); room_g += 1024; }
        int q = square(ix * 8 + 4, iz * 8 + 4);
        H[ng * 2] = nw; H[ng * 2 + 1] = G[q]; G[q] = ng; ng++;
    }
    nw++;
}
/* The top of a wall at a place, or -1e9 when it isn't there. */
static num wall_top(int w, num x, num z) {
    num dx = x - W[w], dz = z - W[w + 1], u = dx * W[w + 5] - dz * W[w + 4], v = dx * W[w + 4] + dz * W[w + 5];
    if (W[w + 8] == 0) return fabs(u) < W[w + 2] && fabs(v) < W[w + 3] ? W[w + 7] : -1e9;
    num ct = W[w + 16], st = -W[w + 19], t = W[w + 22];
    num along = (v - t * st) / ct; /* on its upper side */
    if (fabs(u) >= W[w + 2] || fabs(along) >= W[w + 3]) return -1e9;
    return W[w + 10] + t * ct - along * st;
}
/* The ground, or what's built on it if that's no higher than y. */
static num built(num x, num y, num z) {
    num best = bhigh > 0 ? rb_below(x, y, z) : ground(x, z);
    if (nw == 0) return best;
    for (int g = (int)G[square(x, z)]; g >= 0; g = (int)H[g * 2 + 1]) {
        num top = wall_top((int)H[g * 2] * NW, x, z);
        if (top > best && top <= y) best = top;
    }
    return best;
}
/* The same with the tops of bodies. */
static num rp_floor(num x, num y, num z) {
    num best = built(x, y, z);
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        if (B[b + KIND] != SOLID) continue;
        num far = B[b + REACH], dx = x - B[b], dz = z - B[b + 2];
        if (dx * dx + dz * dz > far * far || B[b + 1] + far < best || B[b + 1] - far > y) continue;
        num top = -1e9;
        if (B[b + BALL] > 0) top = B[b + 1] + sqrt(far * far - dx * dx - dz * dz);
        else {
            /* Straight down through the box: where it goes in. */
            num in_ = -1e9, out = 1e9;
            for (int k = 0; k < 3; k++) {
                num o = dx * B[b + R00 + k] + dz * B[b + R20 + k], d = -B[b + R10 + k], h = B[b + HW + k];
                o += (y + 20 - B[b + 1]) * B[b + R10 + k];
                if (fabs(d) < 1e-6) { if (fabs(o) > h) in_ = 1e9; continue; }
                num p = (-h - o) / d, q = (h - o) / d;
                if (p > q) { num s = p; p = q; q = s; }
                if (p > in_) in_ = p;
                if (q < out) out = q;
            }
            if (in_ <= out) top = y + 20 - in_;
        }
        if (top > best && top <= y) best = top;
    }
    return best;
}

/* ---- Bodies ---- */
static void face(int b) { /* the turn as nine numbers, and how hard it is to turn in the world */
    num x = B[b + QX], y = B[b + QY], z = B[b + QZ], w = B[b + QW];
    num a = 1 - 2 * (y * y + z * z), c = 2 * (x * y - w * z), d = 2 * (x * z + w * y);
    num e = 2 * (x * y + w * z), f = 1 - 2 * (x * x + z * z), g = 2 * (y * z - w * x);
    num h = 2 * (x * z - w * y), i = 2 * (y * z + w * x), j = 1 - 2 * (x * x + y * y);
    B[b + R00] = a; B[b + R01] = c; B[b + R02] = d; B[b + R10] = e; B[b + R11] = f; B[b + R12] = g; B[b + R20] = h; B[b + R21] = i; B[b + R22] = j;
    num p = B[b + LA], q = B[b + LB], r = B[b + LC];
    B[b + I00] = a * a * p + c * c * q + d * d * r; B[b + I01] = a * e * p + c * f * q + d * g * r; B[b + I02] = a * h * p + c * i * q + d * j * r;
    B[b + I11] = e * e * p + f * f * q + g * g * r; B[b + I12] = e * h * p + f * i * q + g * j * r; B[b + I22] = h * h * p + i * i * q + j * j * r;
}
static void wake(int b) { if (B[b + HELD] == 1) return; B[b + ASLEEP] = 0; B[b + STILL] = 0; }
static void wake_near(num x, num y, num z, num far) {
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        num r = far + B[b + REACH];
        if (B[b + ASLEEP] == 1 && fabs(B[b] - x) < r && fabs(B[b + 1] - y) < r && fabs(B[b + 2] - z) < r) wake(b);
    }
}
static void first_body(void) { /* number 0 is the world, which nothing moves */
    if (room_b) return;
    B = more_room(B, 64 * NB); room_b = 64;
    for (int k = 0; k < NB; k++) B[k] = 0;
    B[QW] = 1; B[R00] = B[R11] = B[R22] = 1; B[RUB] = 0.7; B[PUSH] = 1e9; B[CAR] = -1;
}
/* weight 0: someone who walks, `hh` tall and `ball` wide, who pushes but isn't pushed here. */
static int rp_add(num weight, num hw, num hh, num hd, num ball, num bounce, num rub) {
    first_body();
    int i = 1;
    while (i < nb && B[i * NB + KIND] != NOTHING) i++;
    if (i == nb) {
        if (nb == room_b) { B = more_room(B, room_b * 2 * NB); room_b *= 2; }
        nb++;
    }
    int b = i * NB;
    for (int k = 0; k < NB; k++) B[b + k] = 0;
    B[b + KIND] = weight > 0 ? SOLID : WALKER; B[b + CAR] = -1; B[b + QW] = 1; B[b + PUSH] = weight > 0 ? 1e9 : 900;
    B[b + HW] = hw; B[b + HH] = hh; B[b + HD] = hd; B[b + BALL] = ball; B[b + BOUNCE] = bounce; B[b + RUB] = rub; B[b + WEIGHT] = weight;
    B[b + REACH] = ball > 0 ? ball : sqrt(hw * hw + hh * hh + hd * hd);
    if (weight > 0) {
        B[b + LIGHT] = 1 / weight;
        if (ball > 0) { B[b + LA] = B[b + LB] = B[b + LC] = 2.5 / (weight * ball * ball); }
        else { B[b + LA] = 3 / (weight * (hh * hh + hd * hd)); B[b + LB] = 3 / (weight * (hw * hw + hd * hd)); B[b + LC] = 3 / (weight * (hw * hw + hh * hh)); }
    }
    face(b);
    return i;
}
/* One that goes only where it's put, and carries or pushes the others: a lift, a moving bridge. */
static void rp_upright(int i) { int b = i * NB; B[b + LA] = B[b + LB] = B[b + LC] = 0; face(b); } /* it slides and falls, but never turns */
static void rp_hold(int i) { int b = i * NB; B[b + HELD] = 1; B[b + ASLEEP] = 1; B[b + LIGHT] = B[b + LA] = B[b + LB] = B[b + LC] = 0; B[b + WEIGHT] = 0; face(b); }
static void rp_drop(int i) {
    int b = i * NB;
    wake_near(B[b], B[b + 1], B[b + 2], B[b + REACH] + 0.5);
    B[b + KIND] = NOTHING;
    for (int r = 0; r < nr; r++) if (R[r * NR + RA] == i || R[r * NR + RB] == i) R[r * NR + LONG] = -1;
    for (int j = 0; j < nj; j++) if (J[j * NJ + L1] == b || J[j * NJ + L2] == b) rp_unjoin(j);
    if (B[b + CAR] >= 0) K[(int)B[b + CAR] * NC + BODY] = -1;
}
static num rp_get(int i, int k) { return B[i * NB + k]; }
/* 0 to 2: turned, tilted, rolled. 3: how hard it was hit. 4: asleep. 5 to 7: thrown at someone this fast, and which way. 8: how wet. */
static num rp_about(int i, int k) {
    int b = i * NB;
    if (k == 0) return atan2(B[b + R02], B[b + R22]);
    if (k == 1) return -atan2(B[b + R12], sqrt(B[b + R10] * B[b + R10] + B[b + R11] * B[b + R11]));
    if (k == 2) return atan2(B[b + R10], B[b + R11]);
    return B[b + (k == 3 ? BUMP : k == 4 ? ASLEEP : k == 5 ? HITV : k == 6 ? HITX : k == 7 ? HITZ : WET)];
}
static void rp_set(int i, int k, num v) { B[i * NB + k] = v; }
static void rp_wake(int i) { wake(i * NB); }
/* Puts a body somewhere, turned round up, then tilted, then rolled. */
static void rp_place(int i, num x, num y, num z, num turn, num tilt, num roll) {
    int b = i * NB;
    num sa = sin(turn / 2), ca = cos(turn / 2), sb = sin(tilt / 2), cb = cos(tilt / 2), sc = sin(roll / 2), cc = cos(roll / 2);
    B[b] = x; B[b + 1] = y; B[b + 2] = z;
    B[b + QX] = ca * sb * cc + sa * cb * sc; B[b + QY] = sa * cb * cc - ca * sb * sc; B[b + QZ] = ca * cb * sc - sa * sb * cc; B[b + QW] = ca * cb * cc + sa * sb * sc;
    face(b); wake(b);
}
static void hit(int b, num px, num py, num pz, num ix, num iy, num iz) { /* a push at a place: weight times speed */
    num rx = px - B[b], ry = py - B[b + 1], rz = pz - B[b + 2], mx = ry * iz - rz * iy, my = rz * ix - rx * iz, mz = rx * iy - ry * ix, l = B[b + LIGHT];
    B[b + VX] += ix * l; B[b + VY] += iy * l; B[b + VZ] += iz * l;
    B[b + WX] += B[b + I00] * mx + B[b + I01] * my + B[b + I02] * mz; B[b + WY] += B[b + I01] * mx + B[b + I11] * my + B[b + I12] * mz; B[b + WZ] += B[b + I02] * mx + B[b + I12] * my + B[b + I22] * mz;
}
static void rp_hit(int i, num px, num py, num pz, num ix, num iy, num iz) { wake(i * NB); hit(i * NB, px, py, pz, ix, iy, iz); }
/* Everything near is thrown outwards. */
static void rp_blast(num x, num y, num z, num power, num far) {
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        if (B[b + KIND] != SOLID) continue;
        num dx = B[b] - x, dy = B[b + 1] - y, dz = B[b + 2] - z, d = sqrt(dx * dx + dy * dy + dz * dz) + 0.01;
        if (d > far) continue;
        num p = power * (1 - d / far) * B[b + WEIGHT] / (1 + B[b + WEIGHT] / 300);
        wake(b);
        /* A bit low, so things are thrown up and tumble. */
        hit(b, B[b] - dx / d * B[b + REACH] * 0.3, B[b + 1] - B[b + REACH] * 0.25, B[b + 2] - dz / d * B[b + REACH] * 0.3, dx / d * p, (dy / d * 0.6 + 0.6) * p, dz / d * p);
    }
}

/* ---- What touches what ---- */
static int old_at(num key) { /* where last picture's touches of this pair start, or -1 */
    int h = MOD(key * 7, HASH);
    for (int n = 0; n < HASH; n++) {
        int at = (int)Z[h];
        if (at < 0) return -1;
        if (LAST[at * NT + KEY] == key) return at;
        h = (h + 1) % HASH;
    }
    return -1;
}
static void arm(int t, int b, int arms, int raw, int turned, int way) { /* how a push along `way` at the end of an arm turns a body */
    num x = T[t + arms], y = T[t + arms + 1], z = T[t + arms + 2], nx = T[t + way], ny = T[t + way + 1], nz = T[t + way + 2];
    num mx = y * nz - z * ny, my = z * nx - x * nz, mz = x * ny - y * nx;
    T[t + raw] = mx; T[t + raw + 1] = my; T[t + raw + 2] = mz;
    T[t + turned] = B[b + I00] * mx + B[b + I01] * my + B[b + I02] * mz; T[t + turned + 1] = B[b + I01] * mx + B[b + I11] * my + B[b + I12] * mz; T[t + turned + 2] = B[b + I02] * mx + B[b + I12] * my + B[b + I22] * mz;
}
static num ease(int t, int a, int b, int p, int q, int r, int s) {
    num sum = B[a + LIGHT] + B[b + LIGHT];
    for (int k = 0; k < 3; k++) sum += T[t + p + k] * T[t + q + k] + T[t + r + k] * T[t + s + k];
    return sum > 0 ? 1 / sum : 0;
}
static void touch(int a, int b, num key, num nx, num ny, num nz, num gap, num px, num py, num pz) {
    if (nt == room_t) { T = more_room(T, (room_t + 512) * NT); LAST = more_room(LAST, (room_t + 512) * NT); room_t += 512; }
    int t = nt * NT;
    nt++;
    T[t + KEY] = key; T[t + TA] = a; T[t + TB] = b; T[t + NX] = nx; T[t + NY] = ny; T[t + NZ] = nz; T[t + GAP] = gap;
    T[t + AX] = px - B[a]; T[t + AY] = py - B[a + 1]; T[t + AZ] = pz - B[a + 2]; T[t + BX] = px - B[b]; T[t + BY] = py - B[b + 1]; T[t + BZ] = pz - B[b + 2];
    T[t + GRIP] = sqrt(B[a + RUB] * B[b + RUB]); T[t + SPRINGY] = B[a + BOUNCE] > B[b + BOUNCE] ? B[a + BOUNCE] : B[b + BOUNCE];
    T[t + MOST] = B[a + PUSH] < B[b + PUSH] ? B[a + PUSH] : B[b + PUSH];
    if (fabs(ny) > 0.7) { num n = sqrt(ny * ny + nz * nz); T[t + SX] = 0; T[t + SY] = -nz / n; T[t + SZ] = ny / n; }
    else { num n = sqrt(nx * nx + nz * nz); T[t + SX] = nz / n; T[t + SY] = 0; T[t + SZ] = -nx / n; }
    num sx = T[t + SX], sy = T[t + SY], sz = T[t + SZ];
    T[t + UX] = ny * sz - nz * sy; T[t + UY] = nz * sx - nx * sz; T[t + UZ] = nx * sy - ny * sx;
    arm(t, a, AX, A1, C1, NX); arm(t, a, AX, A4, C4, SX); arm(t, a, AX, A7, C7, UX);
    arm(t, b, BX, B1, D1, NX); arm(t, b, BX, B4, D4, SX); arm(t, b, BX, B7, D7, UX);
    T[t + NM] = ease(t, a, b, A1, C1, B1, D1); T[t + SM] = ease(t, a, b, A4, C4, B4, D4); T[t + UM] = ease(t, a, b, A7, C7, B7, D7);
    T[t + JN] = 0; T[t + JS] = 0; T[t + JU] = 0; T[t + CLOSING] = 0;
    for (int k = 0; k < 3; k++) T[t + CLOSING] += T[t + NX + k] * (B[b + VX + k] - B[a + VX + k]) + B[b + WX + k] * T[t + B1 + k] - B[a + WX + k] * T[t + A1 + k];
    for (int o = old_at(key); o >= 0 && o < nl && LAST[o * NT + KEY] == key; o++) {
        int q = o * NT;
        num dx = LAST[q + BX] - T[t + BX], dy = LAST[q + BY] - T[t + BY], dz = LAST[q + BZ] - T[t + BZ];
        if (dx * dx + dy * dy + dz * dz < 0.02) {
            T[t + JN] = LAST[q + JN];
            /* The two ways along the surface are only the same while it faces the same way. */
            if (LAST[q + NX] * nx + LAST[q + NY] * ny + LAST[q + NZ] * nz > 0.99) { T[t + JS] = LAST[q + JS]; T[t + JU] = LAST[q + JU]; }
            break;
        }
    }
}

static void on_ground(int b, num room) {
    num x = B[b], y = B[b + 1], z = B[b + 2], r = B[b + REACH], low = ground(x, z);
    if (y - r > low + room + r * 0.7) return;
    num gap = clamp_(r, 0.3, 1.2), nx = (ground(x - gap, z) - ground(x + gap, z)) / (gap * 2), nz = (ground(x, z - gap) - ground(x, z + gap)) / (gap * 2), ny = 1 / sqrt(1 + nx * nx + nz * nz);
    nx *= ny; nz *= ny;
    num key = b / NB;
    if (B[b + BALL] > 0) {
        num px = x - nx * r, py = y - ny * r, pz = z - nz * r, over = (py - ground(px, pz)) * ny;
        if (over < room) touch(0, b, key, nx, ny, nz, over, px, py, pz);
        return;
    }
    for (int k = 0; k < 8; k++) {
        num u = k % 2 == 0 ? B[b + HW] : -B[b + HW], v = k % 4 < 2 ? B[b + HH] : -B[b + HH], w = k < 4 ? B[b + HD] : -B[b + HD];
        num px = x + B[b + R00] * u + B[b + R01] * v + B[b + R02] * w, py = y + B[b + R10] * u + B[b + R11] * v + B[b + R12] * w, pz = z + B[b + R20] * u + B[b + R21] * v + B[b + R22] * w;
        if (py > low + r) continue;
        num over = (py - ground(px, pz)) * ny;
        if (over < room) touch(0, b, key, nx, ny, nz, over, px, py, pz);
    }
}

/* A box as 15 numbers in F (the first) or E (the second): middle, three ways, half sizes. */
static void first_box(int b) {
    for (int k = 0; k < 3; k++) { F[k] = B[b + k]; F[3 + k] = B[b + R00 + k * 3]; F[6 + k] = B[b + R01 + k * 3]; F[9 + k] = B[b + R02 + k * 3]; F[12 + k] = B[b + HW + k]; }
}
static void second_box(int b) {
    for (int k = 0; k < 3; k++) { E[k] = B[b + k]; E[3 + k] = B[b + R00 + k * 3]; E[6 + k] = B[b + R01 + k * 3]; E[9 + k] = B[b + R02 + k * 3]; E[12 + k] = B[b + HW + k]; }
}
static void wall_box(int w) { for (int k = 0; k < 15; k++) F[k] = W[w + 9 + k]; }

/* Cuts off what's outside -far to far. Corners are in P2, three numbers each. */
static int cut(int n, int i, num far) {
    for (int side = 0; side < 2; side++) {
        num way = side == 0 ? 1 : -1;
        int m = 0;
        for (int k = 0; k < n; k++) {
            int p = k * 3, q = ((k + 1) % n) * 3;
            num pd = far - P2[p + i] * way, qd = far - P2[q + i] * way;
            if (pd >= 0) { for (int c = 0; c < 3; c++) Q2[m * 3 + c] = P2[p + c]; m++; }
            if ((pd < 0) != (qd < 0)) { num t = pd / (pd - qd); for (int c = 0; c < 3; c++) Q2[m * 3 + c] = P2[p + c] + (P2[q + c] - P2[p + c]) * t; m++; }
        }
        n = m;
        for (int k = 0; k < n * 3; k++) P2[k] = Q2[k];
        if (n == 0) return 0;
    }
    return n;
}
/* Side `which` of box F (or of E when `turned`) against the nearest side of the other. */
static num f_(int turned, int k) { return turned ? E[k] : F[k]; }
static void sides(int a, int b, num key, int which, num dx, num dy, num dz, int turned, num room) {
    int o = turned ? 0 : 1, t = turned;
    num ax = f_(t, 3 + which * 3), ay = f_(t, 4 + which * 3), az = f_(t, 5 + which * 3);
    if (ax * dx + ay * dy + az * dz < 0) { ax = -ax; ay = -ay; az = -az; }
    num most = -1, way = 1;
    int other = 0;
    for (int j = 0; j < 3; j++) {
        num d = ax * f_(o, 3 + j * 3) + ay * f_(o, 4 + j * 3) + az * f_(o, 5 + j * 3);
        if (fabs(d) > most) { most = fabs(d); other = j; way = d > 0 ? -1 : 1; }
    }
    int j1 = (other + 1) % 3, j2 = (other + 2) % 3, i1 = (which + 1) % 3, i2 = (which + 2) % 3;
    num e = way * f_(o, 12 + other), h1 = f_(o, 12 + j1), h2 = f_(o, 12 + j2), out = f_(t, 12 + which);
    for (int k = 0; k < 4; k++) {
        num s = k == 0 || k == 3 ? h1 : -h1, u = k < 2 ? h2 : -h2, x = 0, y = 0, z = 0;
        for (int c = 0; c < 3; c++) {
            num v = f_(o, c) + f_(o, 3 + other * 3 + c) * e + f_(o, 3 + j1 * 3 + c) * s + f_(o, 3 + j2 * 3 + c) * u - f_(t, c);
            x += v * f_(t, 3 + i1 * 3 + c); y += v * f_(t, 3 + i2 * 3 + c); z += v * (c == 0 ? ax : c == 1 ? ay : az);
        }
        P2[k * 3] = x; P2[k * 3 + 1] = y; P2[k * 3 + 2] = z;
    }
    int n = cut(4, 0, f_(t, 12 + i1));
    if (n > 0) n = cut(n, 1, f_(t, 12 + i2));
    int m = 0;
    for (int k = 0; k < n; k++) if (P2[k * 3 + 2] - out < room) { for (int c = 0; c < 3; c++) P2[m * 3 + c] = P2[k * 3 + c]; m++; }
    n = m;
    if (n > 4) { /* four are enough to stand on: the deepest, and the ones furthest apart */
        int deep = 0, far = 0, left = 0, right = 0;
        num best = -1e9, l = -1e9, r = -1e9;
        for (int k = 1; k < n; k++) if (P2[k * 3 + 2] < P2[deep * 3 + 2] - 0.001) deep = k;
        for (int k = 0; k < n; k++) { num x = P2[k * 3] - P2[deep * 3], y = P2[k * 3 + 1] - P2[deep * 3 + 1]; if (x * x + y * y > best) { best = x * x + y * y; far = k; } }
        num ux = P2[far * 3] - P2[deep * 3], uy = P2[far * 3 + 1] - P2[deep * 3 + 1];
        for (int k = 0; k < n; k++) { num c = ux * (P2[k * 3 + 1] - P2[deep * 3 + 1]) - uy * (P2[k * 3] - P2[deep * 3]); if (c > l) { l = c; left = k; } if (-c > r) { r = -c; right = k; } }
        for (int c = 0; c < 3; c++) { Q2[c] = P2[deep * 3 + c]; Q2[3 + c] = P2[far * 3 + c]; Q2[6 + c] = P2[left * 3 + c]; Q2[9 + c] = P2[right * 3 + c]; }
        for (int k = 0; k < 12; k++) P2[k] = Q2[k];
        n = 4;
    }
    num sign = turned ? -1 : 1;
    for (int k = 0; k < n; k++) {
        num gap = P2[k * 3 + 2] - out, up = P2[k * 3 + 2] - gap / 2, s = P2[k * 3], u = P2[k * 3 + 1];
        touch(a, b, key, ax * sign, ay * sign, az * sign, gap,
            f_(t, 0) + f_(t, 3 + i1 * 3) * s + f_(t, 3 + i2 * 3) * u + ax * up, f_(t, 1) + f_(t, 4 + i1 * 3) * s + f_(t, 4 + i2 * 3) * u + ay * up, f_(t, 2) + f_(t, 5 + i1 * 3) * s + f_(t, 5 + i2 * 3) * u + az * up);
    }
}
/* Where two edges cross. */
static void edges(int a, int b, num key, int i, int j, num gap, num nx, num ny, num nz) {
    for (int k = 0; k < 3; k++) { P3[k] = F[k]; Q3[k] = E[k]; }
    for (int k = 0; k < 3; k++) {
        if (k != i) { num s = F[3 + k * 3] * nx + F[4 + k * 3] * ny + F[5 + k * 3] * nz > 0 ? F[12 + k] : -F[12 + k]; for (int c = 0; c < 3; c++) P3[c] += F[3 + k * 3 + c] * s; }
        if (k != j) { num s = E[3 + k * 3] * nx + E[4 + k * 3] * ny + E[5 + k * 3] * nz > 0 ? -E[12 + k] : E[12 + k]; for (int c = 0; c < 3; c++) Q3[c] += E[3 + k * 3 + c] * s; }
    }
    num uv = 0, uw = 0, vw = 0;
    for (int c = 0; c < 3; c++) { num u = F[3 + i * 3 + c], v = E[3 + j * 3 + c], w = P3[c] - Q3[c]; uv += u * v; uw += u * w; vw += v * w; }
    num under = 1 - uv * uv;
    if (under < 0.0001) return;
    num s = (uv * vw - uw) / under, t = (vw - uv * uw) / under;
    for (int c = 0; c < 3; c++) P3[c] = (P3[c] + F[3 + i * 3 + c] * s + Q3[c] + E[3 + j * 3 + c] * t) / 2;
    touch(a, b, key, nx, ny, nz, gap, P3[0], P3[1], P3[2]);
}
/* The boxes in F and E: along which way do they overlap least? */
static void boxes(int a, int b, num key, num room) {
    num dx = E[0] - F[0], dy = E[1] - F[1], dz = E[2] - F[2], best = -1e9;
    int which = -1;
    for (int i = 0; i < 3; i++) {
        num x = F[3 + i * 3], y = F[4 + i * 3], z = F[5 + i * 3], s = fabs(x * dx + y * dy + z * dz) - F[12 + i];
        for (int j = 0; j < 3; j++) { num m = x * E[3 + j * 3] + y * E[4 + j * 3] + z * E[5 + j * 3]; M[i * 3 + j] = m; MA[i * 3 + j] = fabs(m) + 0.00001; s -= MA[i * 3 + j] * E[12 + j]; }
        if (s > room) return;
        if (s > best) { best = s; which = i; }
    }
    for (int j = 0; j < 3; j++) {
        num s = fabs(E[3 + j * 3] * dx + E[4 + j * 3] * dy + E[5 + j * 3] * dz) - E[12 + j] - MA[j] * F[12] - MA[3 + j] * F[13] - MA[6 + j] * F[14];
        if (s > room) return;
        if (s > best + 0.005) { best = s; which = 3 + j; }
    }
    num edge_best = -1e9, ex = 0, ey = 0, ez = 0;
    int ei = -1, ej = 0;
    for (int i = 0; i < 3; i++) for (int j = 0; j < 3; j++) {
        num ax = F[3 + i * 3], ay = F[4 + i * 3], az = F[5 + i * 3], bx = E[3 + j * 3], by = E[4 + j * 3], bz = E[5 + j * 3];
        num kx = ay * bz - az * by, ky = az * bx - ax * bz, kz = ax * by - ay * bx, n = sqrt(kx * kx + ky * ky + kz * kz);
        if (n < 0.05) continue;
        int i1 = (i + 1) % 3, i2 = (i + 2) % 3, j1 = (j + 1) % 3, j2 = (j + 2) % 3;
        num along = kx * dx + ky * dy + kz * dz;
        num s = (fabs(along) - F[12 + i1] * MA[i2 * 3 + j] - F[12 + i2] * MA[i1 * 3 + j] - E[12 + j1] * MA[i * 3 + j2] - E[12 + j2] * MA[i * 3 + j1]) / n;
        if (s > room) return;
        if (s > edge_best) { edge_best = s; ei = i; ej = j; if (along < 0) n = -n; ex = kx / n; ey = ky / n; ez = kz / n; }
    }
    if (ei >= 0 && edge_best > best + 0.02) edges(a, b, key, ei, ej, edge_best, ex, ey, ez);
    else if (which < 3) sides(a, b, key, which, dx, dy, dz, 0, room);
    else sides(a, b, key, which - 3, -dx, -dy, -dz, 1, room);
}
/* A ball against the box in F. `first`: the ball is the first body. */
static void ball_box(int a, int b, num key, num x, num y, num z, num r, int first, num room) {
    num far = 0;
    for (int k = 0; k < 3; k++) {
        num v = (x - F[0]) * F[3 + k * 3] + (y - F[1]) * F[4 + k * 3] + (z - F[2]) * F[5 + k * 3];
        P3[k] = v; Q3[k] = v - clamp_(v, -F[12 + k], F[12 + k]); far += Q3[k] * Q3[k];
    }
    far = sqrt(far);
    if (far > r + room) return;
    if (far < 0.0001) { /* its middle is inside: out by the nearest side */
        int k = 0;
        for (int j = 1; j < 3; j++) if (F[12 + j] - fabs(P3[j]) < F[12 + k] - fabs(P3[k])) k = j;
        for (int j = 0; j < 3; j++) Q3[j] = j == k ? (P3[j] < 0 ? -1 : 1) : 0;
        far = fabs(P3[k]) - F[12 + k];
    } else for (int j = 0; j < 3; j++) Q3[j] /= far;
    num nx = F[3] * Q3[0] + F[6] * Q3[1] + F[9] * Q3[2], ny = F[4] * Q3[0] + F[7] * Q3[1] + F[10] * Q3[2], nz = F[5] * Q3[0] + F[8] * Q3[1] + F[11] * Q3[2];
    num s = first ? -1 : 1;
    touch(a, b, key, nx * s, ny * s, nz * s, far - r, x - nx * far, y - ny * far, z - nz * far);
}
static void balls(int a, int b, num key, num ay, num ra, num room) {
    num dx = B[b] - B[a], dy = B[b + 1] - ay, dz = B[b + 2] - B[a + 2], far = sqrt(dx * dx + dy * dy + dz * dz);
    if (far > ra + B[b + BALL] + room || far < 0.0001) return;
    touch(a, b, key, dx / far, dy / far, dz / far, far - ra - B[b + BALL], B[a] + dx / far * ra, ay + dy / far * ra, B[a + 2] + dz / far * ra);
}
static void pair(int a, int b, num room) {
    num key = a / NB * 65536 + b / NB;
    if (B[a + BALL] > 0 && B[b + BALL] > 0) balls(a, b, key, B[a + 1], B[a + BALL], room);
    else if (B[a + BALL] > 0) { first_box(b); ball_box(a, b, key, B[a], B[a + 1], B[a + 2], B[a + BALL], 1, room); }
    else if (B[b + BALL] > 0) { first_box(a); ball_box(a, b, key, B[b], B[b + 1], B[b + 2], B[b + BALL], 0, room); }
    else { first_box(a); second_box(b); boxes(a, b, key, room); }
}
static int linked(int a, int b) { /* held together by a joint, or parts of one body */
    if (B[a + GROUP] > 0 && B[a + GROUP] == B[b + GROUP]) return 1;
    for (int j = 0; j < nj; j++) { int o = j * NJ; if (J[o + LK] != GONE && J[o + LK] != SPRING && ((J[o + L1] == a && J[o + L2] == b) || (J[o + L1] == b && J[o + L2] == a))) return 1; }
    return 0;
}
/* The blocks round a body, as few boxes as they make: a level floor is one,
 * so nothing catches on the seams between its blocks. */
/*c*/static num BB[40 * 6]; /*js const BB = new Float64Array(240);*/
static void on_blocks(int a, int i, num room) {
    num x = B[a], y = B[a + 1], z = B[a + 2], r = B[a + REACH] + room;
    int x0 = FLOOR(x - r), x1 = FLOOR(x + r), y0 = FLOOR(y - r), y1 = FLOOR(y + r), z0 = FLOOR(z - r), z1 = FLOOR(z + r), n = 0;
    if ((x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 4000) return;
    for (int v = y0; v <= y1; v++) for (int w = z0; w <= z1; w++) for (int u = x0; u <= x1; u++) {
        if (rb_solid(u, v, w) == 0) continue;
        int from = u, joined = 0;
        while (u < x1 && rb_solid(u + 1, v, w) == 1) u++;
        for (int k = 0; k < n && joined == 0; k++) { /* goes on from the row before */
            int q = k * 6;
            if (BB[q] == from && BB[q + 1] == u && BB[q + 2] == v && BB[q + 5] == w - 1) { BB[q + 5] = w; joined = 1; }
        }
        if (joined == 1 || n == 40) continue;
        int q = n * 6;
        BB[q] = from; BB[q + 1] = u; BB[q + 2] = v; BB[q + 3] = v; BB[q + 4] = w; BB[q + 5] = w;
        n++;
    }
    for (int k = 0; k < n; k++) for (int o = k + 1; o < n; o++) { /* and from the layer below */
        int q = k * 6, p = o * 6;
        if (BB[p + 2] == BB[q + 3] + 1 && BB[p] == BB[q] && BB[p + 1] == BB[q + 1] && BB[p + 4] == BB[q + 4] && BB[p + 5] == BB[q + 5]) { BB[q + 3] = BB[p + 3]; BB[p + 2] = -99; }
    }
    for (int k = 0; k < n; k++) {
        int q = k * 6;
        if (BB[q + 2] == -99) continue;
        for (int c = 0; c < 3; c++) {
            F[c] = (BB[q + c * 2] + BB[q + c * 2 + 1] + 1) / 2; F[12 + c] = (BB[q + c * 2 + 1] + 1 - BB[q + c * 2]) / 2;
            for (int d = 0; d < 3; d++) F[3 + c * 3 + d] = c == d ? 1 : 0;
        }
        num key = 3e10 + i * 65536.0 + k;
        if (B[a + BALL] > 0) ball_box(0, a, key, x, y, z, B[a + BALL], 0, room);
        else { second_box(a); boxes(0, a, key, room); }
    }
}
static void find_touches(num dt) {
    /* The last ones are kept to start from. */
    num *swap = LAST; LAST = T; T = swap;
    nl = nt; nt = 0;
    if (!Z) Z = more_room(Z, HASH);
    for (int i = 0; i < HASH; i++) Z[i] = -1;
    for (int o = 0; o < nl; o++) {
        num key = LAST[o * NT + KEY];
        if (o > 0 && LAST[(o - 1) * NT + KEY] == key) continue;
        int h = MOD(key * 7, HASH);
        while (Z[h] >= 0) h = (h + 1) % HASH;
        Z[h] = o;
    }
    for (int i = 1; i < nb; i++) {
        int a = i * NB;
        if (B[a + KIND] != SOLID || B[a + ASLEEP] == 1) continue;
        num x = B[a], y = B[a + 1], z = B[a + 2], r = B[a + REACH];
        num fast = sqrt(B[a + VX] * B[a + VX] + B[a + VY] * B[a + VY] + B[a + VZ] * B[a + VZ]), room = 0.03 + fast * dt;
        if (bhigh > 0) on_blocks(a, i, room); else on_ground(a, room);
        if (nw > 0) for (int g = (int)G[square(x, z)]; g >= 0; g = (int)H[g * 2 + 1]) {
            int w = (int)H[g * 2] * NW;
            num dx = x - W[w], dz = z - W[w + 1], far = r + room + sqrt(W[w + 2] * W[w + 2] + W[w + 3] * W[w + 3]) + (W[w + 8] != 0 ? W[w + 22] : 0);
            if (dx * dx + dz * dz > far * far) continue;
            if (W[w + 8] == 0 && (y - r - room > W[w + 7] || y + r + room < W[w + 6])) continue;
            wall_box(w);
            /* Its own key for each wall, so the touches stay in order. */
            num key = 1e10 + i * 65536.0 + H[g * 2];
            if (B[a + BALL] > 0) ball_box(0, a, key, x, y, z, r, 0, room);
            else { second_box(a); boxes(0, a, key, room); }
        }
        for (int j = 1; j < nb; j++) {
            int b = j * NB;
            if (j == i || B[b + KIND] == NOTHING) continue;
            if (B[b + KIND] == WALKER) {
                num far = r + B[b + BALL] + room;
                if (fabs(x - B[b]) > far || fabs(z - B[b + 2]) > far) continue;
                /* As tall as someone standing: the part of them that's level with it. */
                num wy = clamp_(y, B[b + 1] + B[b + BALL] + 0.12, B[b + 1] + B[b + HH] - B[b + BALL]), key = 2e10 + i * 65536.0 + j;
                if (B[a + BALL] > 0) balls(b, a, key, wy, B[b + BALL], room);
                else { first_box(a); ball_box(b, a, key, B[b], wy, B[b + 2], B[b + BALL], 1, room); }
                continue;
            }
            if (j < i && B[b + ASLEEP] == 0) continue;
            num far = r + B[b + REACH] + room, dx = x - B[b], dy = y - B[b + 1], dz = z - B[b + 2];
            if (dx > far || dx < -far || dz > far || dz < -far || dx * dx + dy * dy + dz * dz > far * far) continue;
            int before = nt;
            if (B[a + JOINED] > 0 && B[b + JOINED] > 0 && linked(a, b)) continue;
            if (i < j) pair(a, b, room); else pair(b, a, room);
            if (nt > before && B[b + ASLEEP] == 1 && (fast > 0.3 || B[a + CAR] >= 0)) wake(b);
        }
    }
}

/* ---- Pushing ---- */
static void shove(int t, int a, int b, num dn, num ds, num du) {
    num ix = T[t + NX] * dn + T[t + SX] * ds + T[t + UX] * du, iy = T[t + NY] * dn + T[t + SY] * ds + T[t + UY] * du, iz = T[t + NZ] * dn + T[t + SZ] * ds + T[t + UZ] * du, l = B[a + LIGHT];
    if (l > 0) {
        B[a + VX] -= ix * l; B[a + VY] -= iy * l; B[a + VZ] -= iz * l;
        B[a + WX] -= T[t + C1] * dn + T[t + C4] * ds + T[t + C7] * du; B[a + WY] -= T[t + C2] * dn + T[t + C5] * ds + T[t + C8] * du; B[a + WZ] -= T[t + C3] * dn + T[t + C6] * ds + T[t + C9] * du;
    }
    l = B[b + LIGHT];
    if (l > 0) {
        B[b + VX] += ix * l; B[b + VY] += iy * l; B[b + VZ] += iz * l;
        B[b + WX] += T[t + D1] * dn + T[t + D4] * ds + T[t + D7] * du; B[b + WY] += T[t + D2] * dn + T[t + D5] * ds + T[t + D8] * du; B[b + WZ] += T[t + D3] * dn + T[t + D6] * ds + T[t + D9] * du;
    }
}
/* `soft` also takes back what's inside each other, a bit at a time. */
static void press(int t, int a, int b, num small, int soft) {
    num vx = B[b + VX] - B[a + VX], vy = B[b + VY] - B[a + VY], vz = B[b + VZ] - B[a + VZ];
    num ax = B[a + WX], ay = B[a + WY], az = B[a + WZ], bx = B[b + WX], by = B[b + WY], bz = B[b + WZ];
    num speed = vx * T[t + NX] + vy * T[t + NY] + vz * T[t + NZ] + bx * T[t + B1] + by * T[t + B2] + bz * T[t + B3] - ax * T[t + A1] - ay * T[t + A2] - az * T[t + A3];
    num gone = T[t + GAP] + (B[b + GX] - B[a + GX]) * T[t + NX] + (B[b + GY] - B[a + GY]) * T[t + NY] + (B[b + GZ] - B[a + GZ]) * T[t + NZ]
        + B[b + TX] * T[t + B1] + B[b + TY] * T[t + B2] + B[b + TZ] * T[t + B3] - B[a + TX] * T[t + A1] - B[a + TY] * T[t + A2] - B[a + TZ] * T[t + A3];
    num was = T[t + JN], more = 0;
    if (gone > 0) more = -T[t + NM] * (speed + gone / small);
    else if (soft) more = -T[t + NM] * back_share * (speed + clamp_(gone * back_rate, -4, 0)) - back_less * was;
    else more = -T[t + NM] * speed;
    num now = clamp_(was + more, 0, T[t + MOST] * small);
    T[t + JN] = now;
    /* Along the surface it rubs as hard as they're pressed together. */
    num rs = vx * T[t + SX] + vy * T[t + SY] + vz * T[t + SZ] + bx * T[t + B4] + by * T[t + B5] + bz * T[t + B6] - ax * T[t + A4] - ay * T[t + A5] - az * T[t + A6];
    num ru = vx * T[t + UX] + vy * T[t + UY] + vz * T[t + UZ] + bx * T[t + B7] + by * T[t + B8] + bz * T[t + B9] - ax * T[t + A7] - ay * T[t + A8] - az * T[t + A9];
    num js = T[t + JS] - rs * T[t + SM], ju = T[t + JU] - ru * T[t + UM], most = T[t + GRIP] * now, size = sqrt(js * js + ju * ju);
    if (size > most) { js *= most / size; ju *= most / size; }
    shove(t, a, b, now - was, js - T[t + JS], ju - T[t + JU]);
    T[t + JS] = js; T[t + JU] = ju;
}
static void move(int b, num h) {
    for (int k = 0; k < 3; k++) { B[b + k] += B[b + VX + k] * h; B[b + GX + k] += B[b + VX + k] * h; B[b + TX + k] += B[b + WX + k] * h; }
    num wx = B[b + WX] * h / 2, wy = B[b + WY] * h / 2, wz = B[b + WZ] * h / 2, x = B[b + QX], y = B[b + QY], z = B[b + QZ], w = B[b + QW];
    num i = x + wx * w + wy * z - wz * y, j = y + wy * w + wz * x - wx * z, k_ = z + wz * w + wx * y - wy * x, r = w - wx * x - wy * y - wz * z, n = 1 / sqrt(i * i + j * j + k_ * k_ + r * r);
    B[b + QX] = i * n; B[b + QY] = j * n; B[b + QZ] = k_ * n; B[b + QW] = r * n;
}
/* Water lifts what's under it, and holds it back. */
static void swim(int b, num dt) {
    num x = B[b], y = B[b + 1], z = B[b + 2], r = B[b + BALL], sea = sea_y;
    B[b + WET] = 0;
    if (bhigh > 0) { /* water may reach its underside, or only its middle */
        sea = rb_wet(x, y - B[b + REACH] * 0.5, z);
        if (sea < -999) sea = rb_wet(x, y, z);
        if (sea < -999) return;
    } else if (y - B[b + REACH] > sea || ground(x, z) > sea) return;
    num size = r > 0 ? 4.19 * r * r * r : 8 * B[b + HW] * B[b + HH] * B[b + HD];
    /* A car is mostly air, but it isn't tight. */
    if (B[b + CAR] >= 0) size *= 0.17;
    num tall = r > 0 ? r * 2 : 2 * (fabs(B[b + R10]) * B[b + HW] + fabs(B[b + R11]) * B[b + HH] + fabs(B[b + R12]) * B[b + HD]), wet = 0;
    for (int k = 0; k < 4; k++) {
        num u = (k % 2 == 0 ? 0.6 : -0.6) * (r > 0 ? r * 0.2 : B[b + HW]), w = (k < 2 ? 0.6 : -0.6) * (r > 0 ? r * 0.2 : B[b + HD]);
        num py = y + B[b + R10] * u + B[b + R12] * w, under = clamp_((sea - py) / tall + 0.5, 0, 1);
        wet += under / 4;
        hit(b, x + B[b + R00] * u + B[b + R02] * w, py, z + B[b + R20] * u + B[b + R22] * w, 0, under * size * 1000 * PULL * dt / 4, 0);
    }
    num hold = exp(-1.6 * wet * dt), spin = exp(-2.5 * wet * dt);
    B[b + VX] *= hold; B[b + VZ] *= hold; B[b + VY] *= exp(-3 * wet * dt); B[b + WX] *= spin; B[b + WY] *= spin; B[b + WZ] *= spin;
    B[b + WET] = wet; B[b + STILL] = 0;
}

/* ---- For those who walk ---- */
/*c*/static num way_out[5]; /*js const way_out = new Float64Array(5);*/
/* x, z, the way out, and whether a wall (1) or a body (2) was in the way */
/* A post as round as r, standing `step` above y, against the box in F. */
static void stand_off(num y, num r, num tall, num step, num keep) {
    num low = y + step + r, high = y + tall - r, cy = clamp_(F[1], low, high > low ? high : low), far = 0;
    for (int k = 0; k < 3; k++) {
        num v = (way_out[0] - F[0]) * F[3 + k * 3] + (cy - F[1]) * F[4 + k * 3] + (way_out[1] - F[2]) * F[5 + k * 3];
        P3[k] = v; Q3[k] = v - clamp_(v, -F[12 + k], F[12 + k]); far += Q3[k] * Q3[k];
    }
    if (far >= r * r) return;
    if (far < 0.000001) { /* right inside: out by the nearest upright side */
        int best = -1;
        for (int j = 0; j < 3; j++) if (fabs(F[4 + j * 3]) < 0.7 && (best < 0 || F[12 + j] - fabs(P3[j]) < F[12 + best] - fabs(P3[best]))) best = j;
        if (best < 0) return;
        for (int j = 0; j < 3; j++) Q3[j] = j == best ? (P3[j] < 0 ? -1 : 1) : 0;
        far = -(F[12 + best] - fabs(P3[best]));
    } else far = sqrt(far);
    num nx = F[3] * Q3[0] + F[6] * Q3[1] + F[9] * Q3[2], ny = F[4] * Q3[0] + F[7] * Q3[1] + F[10] * Q3[2], nz = F[5] * Q3[0] + F[8] * Q3[1] + F[11] * Q3[2], flat = sqrt(nx * nx + nz * nz), gap = 0;
    if (flat < 0.01) return;
    if (far < 0) gap = r - far; else gap = sqrt(r * r - ny * ny) - flat;
    gap -= keep;
    if (gap <= 0) return;
    way_out[0] += nx / flat * gap; way_out[1] += nz / flat * gap; way_out[2] = nx / flat; way_out[3] = nz / flat; way_out[4] = 1;
}
/* Moves someone out of walls and bodies. `me` is their own body. */
static void rp_out(int me, num x, num y, num z, num r, num tall, num step) {
    way_out[0] = x; way_out[1] = z; way_out[2] = way_out[3] = way_out[4] = 0;
    /* First the blocks straight beside them, then those at the corners, so a flat wall feels flat. */
    if (bhigh > 0 && there(FLOOR(x) >> 4, FLOOR(z) >> 4) == 1) for (int pass = 0; pass < 2; pass++)
        for (int a = FLOOR(x - r); a <= FLOOR(x + r); a++) for (int c = FLOOR(z - r); c <= FLOOR(z + r); c++) {
            if ((a == FLOOR(x) || c == FLOOR(z)) != (pass == 0)) continue;
            for (int v = FLOOR(y + step); v <= FLOOR(y + tall); v++) {
                if (rb_solid(a, v, c) == 0 || v + 1 <= y + step) continue;
                F[0] = a + 0.5; F[1] = v + 0.5; F[2] = c + 0.5; F[12] = F[13] = F[14] = 0.5;
                for (int k = 0; k < 9; k++) F[3 + k] = k % 4 == 0 ? 1 : 0;
                stand_off(y, r, tall, v + 1 < y + step + r ? v + 1 - y - r : step, 0);
            }
        }
    if (nw > 0) for (int g = (int)G[square(x, z)]; g >= 0; g = (int)H[g * 2 + 1]) {
        int w = (int)H[g * 2] * NW;
        if (W[w + 8] == 0 && (y + tall < W[w + 6] || y + step > W[w + 7])) continue;
        wall_box(w);
        stand_off(y, r, tall, W[w + 8] == 0 && W[w + 7] < y + step + r ? W[w + 7] - y - r : step, 0);
    }
    if (me < 0) return;
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        if (i == me || B[b + KIND] != SOLID) continue;
        num far = B[b + REACH] + r;
        if (fabs(B[b] - way_out[0]) > far || fabs(B[b + 2] - way_out[1]) > far || B[b + 1] - far > y + tall || B[b + 1] + far < y) continue;
        num was = way_out[4];
        way_out[4] = 0;
        first_box(b);
        if (B[b + BALL] > 0) { F[12] = F[13] = F[14] = B[b + BALL] * 0.7; }
        stand_off(y, r, tall, step, 0.04); /* stays close enough to push */
        if (way_out[4] == 1) { wake(b); way_out[4] = was == 1 ? 1 : 2; } else way_out[4] = was;
    }
}
static num rp_way_out(int k) { return way_out[k]; }
/* Is this place inside a wall? */
static int rp_inside(num x, num y, num z) {
    if (bhigh > 0 && rb_near(x, y, z, 0.12, 0.12) == 1) return 1;
    if (nw > 0) for (int g = (int)G[square(x, z)]; g >= 0; g = (int)H[g * 2 + 1]) {
        int w = (int)H[g * 2] * NW;
        num dx = x - W[w + 9], dy = y - W[w + 10], dz = z - W[w + 11];
        if (fabs(dx * W[w + 12] + dy * W[w + 13] + dz * W[w + 14]) < W[w + 21] && fabs(dx * W[w + 15] + dy * W[w + 16] + dz * W[w + 17]) < W[w + 22] && fabs(dx * W[w + 18] + dy * W[w + 19] + dz * W[w + 20]) < W[w + 23]) return 1;
    }
    return 0;
}

/* ---- Ropes ---- */
static void rope_end(int b, num u, num v, num w, int second) {
    for (int c = 0; c < 3; c++) {
        num at = B[b + c] + B[b + R00 + c * 3] * u + B[b + R01 + c * 3] * v + B[b + R02 + c * 3] * w;
        if (second) Q3[c] = at; else P3[c] = at;
    }
}
static int rp_rope(int i, int j, num ax, num ay, num az, num bx, num by, num bz, num far) {
    first_body();
    int r = 0;
    while (r < nr && R[r * NR + LONG] >= 0) r++;
    if (r == nr) { if (nr == room_r) { R = more_room(R, (room_r + 64) * NR); room_r += 64; } nr++; }
    int o = r * NR, a = i * NB, b = j * NB;
    R[o + RA] = i; R[o + RB] = j; R[o + LONG] = far;
    num dx = ax - B[a], dy = ay - B[a + 1], dz = az - B[a + 2], ex = bx - B[b], ey = by - B[b + 1], ez = bz - B[b + 2];
    for (int c = 0; c < 3; c++) { R[o + OX + c] = B[a + R00 + c] * dx + B[a + R10 + c] * dy + B[a + R20 + c] * dz; R[o + EX + c] = B[b + R00 + c] * ex + B[b + R10 + c] * ey + B[b + R20 + c] * ez; }
    wake(a); wake(b);
    return r;
}
static void rp_untie(int r) { R[r * NR + LONG] = -1; wake((int)R[r * NR + RA] * NB); wake((int)R[r * NR + RB] * NB); }
static void rope_ends(int r) { int o = r * NR; rope_end((int)R[o + RA] * NB, R[o + OX], R[o + OY], R[o + OZ], 0); rope_end((int)R[o + RB] * NB, R[o + EX], R[o + EY], R[o + EZ], 1); }
/* 0 to 2: one end, 3 to 5: the other, 6: how long, or -1 when it's gone. Ask for 0 first. */
static num rp_rope_at(int r, int k) { if (k == 6) return R[r * NR + LONG]; if (k == 0) rope_ends(r); return k < 3 ? P3[k] : Q3[k - 3]; }
static num hard_to_pull(int b, num rx, num ry, num rz, num nx, num ny, num nz) {
    num x = ry * nz - rz * ny, y = rz * nx - rx * nz, z = rx * ny - ry * nx;
    return B[b + LIGHT] + x * (B[b + I00] * x + B[b + I01] * y + B[b + I02] * z) + y * (B[b + I01] * x + B[b + I11] * y + B[b + I12] * z) + z * (B[b + I02] * x + B[b + I12] * y + B[b + I22] * z);
}
static void pull_rope(int r, num small) {
    int o = r * NR, a = (int)R[o + RA] * NB, b = (int)R[o + RB] * NB;
    num far = R[o + LONG];
    if (far < 0 || ((B[a + ASLEEP] == 1 || B[a + LIGHT] == 0) && (B[b + ASLEEP] == 1 || B[b + LIGHT] == 0))) return;
    rope_ends(r);
    num nx = Q3[0] - P3[0], ny = Q3[1] - P3[1], nz = Q3[2] - P3[2], d = sqrt(nx * nx + ny * ny + nz * nz);
    if (d < far - 0.02 || d < 0.0001) return;
    nx /= d; ny /= d; nz /= d;
    num ax = P3[0] - B[a], ay = P3[1] - B[a + 1], az = P3[2] - B[a + 2], bx = Q3[0] - B[b], by = Q3[1] - B[b + 1], bz = Q3[2] - B[b + 2];
    num vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
    num under = hard_to_pull(a, ax, ay, az, nx, ny, nz) + hard_to_pull(b, bx, by, bz, nx, ny, nz);
    if (under <= 0) return;
    num pull = (vx * nx + vy * ny + vz * nz + clamp_((d - far) * 0.25 / small, -2, 6)) / under;
    if (pull <= 0) return;
    if (B[a + ASLEEP] == 1) wake(a);
    if (B[b + ASLEEP] == 1) wake(b);
    hit(a, P3[0], P3[1], P3[2], nx * pull, ny * pull, nz * pull);
    hit(b, Q3[0], Q3[1], Q3[2], -nx * pull, -ny * pull, -nz * pull);
}

/* ---- Joints: hinges, balls, fixed ones, slides and springs ----
 *
 * Each holds two bodies by a place on both. In every small step it pushes
 * them so that what it forbids stops, starting from what it took last time. */
static void rp_unjoin(int j) {
    int o = j * NJ;
    if (J[o + LK] == GONE) return;
    J[o + LK] = GONE;
    B[(int)J[o + L1] + JOINED] -= 1; B[(int)J[o + L2] + JOINED] -= 1;
    wake((int)J[o + L1]); wake((int)J[o + L2]);
}
/* V_[to] on: a way kept in the body's own ways, as it is in the world now. */
static void now_(int b, int from, int to) { for (int c = 0; c < 3; c++) V_[to + c] = B[b + R00 + c * 3] * J[from] + B[b + R01 + c * 3] * J[from + 1] + B[b + R02 + c * 3] * J[from + 2]; }
static void own_(int b, num x, num y, num z, int to) { for (int c = 0; c < 3; c++) J[to + c] = B[b + R00 + c] * x + B[b + R10 + c] * y + B[b + R20 + c] * z; }
/* kind, the two bodies (0 is the world), a place and an axis in the world now. */
static int rp_join(int kind, int i, int k, num x, num y, num z, num ax, num ay, num az) {
    first_body();
    int j = 0;
    while (j < nj && J[j * NJ + LK] != GONE) j++;
    if (j == nj) { if (nj == room_j) { J = more_room(J, (room_j + 64) * NJ); room_j += 64; } nj++; }
    int o = j * NJ, a = i * NB, b = k * NB;
    for (int c = 0; c < NJ; c++) J[o + c] = 0;
    J[o + LK] = kind; J[o + L1] = a; J[o + L2] = b; J[o + LLOW] = -1e9; J[o + LHIGH] = 1e9; J[o + LBREAK] = 1e18;
    face(a); face(b);
    num n = sqrt(ax * ax + ay * ay + az * az);
    ax /= n; ay /= n; az /= n;
    own_(a, x - B[a], y - B[a + 1], z - B[a + 2], o + LP); own_(b, x - B[b], y - B[b + 1], z - B[b + 2], o + LQ);
    own_(a, ax, ay, az, o + LX); own_(b, ax, ay, az, o + LY);
    num ux = 0, uy = 0, uz = 0;
    if (fabs(ay) > 0.7) { num m = sqrt(ay * ay + az * az); uy = -az / m; uz = ay / m; } else { num m = sqrt(ax * ax + az * az); ux = az / m; uz = -ax / m; }
    own_(a, ux, uy, uz, o + LU); own_(b, ux, uy, uz, o + LV);
    B[a + JOINED] += 1; B[b + JOINED] += 1;
    wake(a); wake(b);
    return j;
}
static void rp_spring_end(int j, num x, num y, num z) { int b = (int)J[j * NJ + L2]; own_(b, x - B[b], y - B[b + 1], z - B[b + 2], j * NJ + LQ); }
/* 0 lowest and 1 highest angle or way, 2 speed it's driven at, 3 how hard, 4 what it takes before it breaks, 5 stiffness, 6 damping, 7 length. */
static void rp_joint_set(int j, int k, num v) { int o = j * NJ; if (J[o + LLOW + k] != v) { J[o + LLOW + k] = v; if (J[o + LK] != GONE) { wake((int)J[o + L1]); wake((int)J[o + L2]); } } }
/* 0 kind (0 when it's gone), 1 the angle or how far along, 2 the force it takes now, 3 to 5 and 6 to 8: its place on each body. */
static num rp_joint_at(int j, int k) {
    int o = j * NJ;
    if (k == 0) return J[o + LK];
    if (k == 1) return J[o + LANGLE];
    if (k == 2) return J[o + LFORCE];
    int b = (int)J[o + (k < 6 ? L1 : L2)];
    now_(b, o + (k < 6 ? LP : LQ), 0);
    return B[b + k % 3] + V_[k % 3];
}
static void rp_group(int i, int g) { B[i * NB + GROUP] = g; B[i * NB + JOINED] += 1; }
static void spin_(int b, num x, num y, num z) {
    B[b + WX] += B[b + I00] * x + B[b + I01] * y + B[b + I02] * z; B[b + WY] += B[b + I01] * x + B[b + I11] * y + B[b + I12] * z; B[b + WZ] += B[b + I02] * x + B[b + I12] * y + B[b + I22] * z;
}
static num hard_to_spin(int b, num x, num y, num z) {
    return x * (B[b + I00] * x + B[b + I01] * y + B[b + I02] * z) + y * (B[b + I01] * x + B[b + I11] * y + B[b + I12] * z) + z * (B[b + I02] * x + B[b + I12] * y + B[b + I22] * z);
}
/* phase 0: give what it took last time. 1: also take back what's wrong, a bit at a time. 2: only stop it getting worse. */
static num more_(num speed, num off, num under, num was, int phase) {
    if (phase == 1) return -back_share / under * (speed + clamp_(off * back_rate, -8, 8)) - back_less * was;
    return -speed / under;
}
/* Turning about n: kept between low and high, as pushes. */
static void turn_row(int o, int slot, int a, int b, num x, num y, num z, num off, num low, num high, int phase) {
    num was = J[o + LI + slot], add = was;
    if (phase > 0) {
        num under = hard_to_spin(a, x, y, z) + hard_to_spin(b, x, y, z);
        if (under <= 0) return;
        num speed = (B[b + WX] - B[a + WX]) * x + (B[b + WY] - B[a + WY]) * y + (B[b + WZ] - B[a + WZ]) * z;
        num now = clamp_(was + more_(speed, off, under, was, phase), low, high);
        J[o + LI + slot] = now; add = now - was;
    }
    spin_(a, -x * add, -y * add, -z * add); spin_(b, x * add, y * add, z * add);
}
/* Moving along n, at the places V_[0] on (from a) and V_[3] on (from b). `soft` above 0 is a spring's give. */
static void way_row(int o, int slot, int a, int b, num x, num y, num z, num off, num low, num high, num soft, int phase) {
    num was = J[o + LI + slot], add = was, ax = V_[0], ay = V_[1], az = V_[2], bx = V_[3], by = V_[4], bz = V_[5];
    if (phase > 0) {
        num under = hard_to_pull(a, ax, ay, az, x, y, z) + hard_to_pull(b, bx, by, bz, x, y, z);
        if (under <= 0) return;
        num vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
        num speed = vx * x + vy * y + vz * z, go = 0;
        if (soft > 0) go = -(speed + off + soft * was) / (under + soft); else go = more_(speed, off, under, was, phase);
        num now = clamp_(was + go, low, high);
        J[o + LI + slot] = now; add = now - was;
    }
    hit(a, B[a] + ax, B[a + 1] + ay, B[a + 2] + az, -x * add, -y * add, -z * add); hit(b, B[b] + bx, B[b + 1] + by, B[b + 2] + bz, x * add, y * add, z * add);
}
/* Holds the two places together, all three ways at once. */
static void hold_place(int o, int a, int b, int phase) {
    num ax = V_[0], ay = V_[1], az = V_[2], bx = V_[3], by = V_[4], bz = V_[5], x = J[o + LI], y = J[o + LI + 1], z = J[o + LI + 2];
    if (phase > 0) {
        num vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
        num l = B[a + LIGHT] + B[b + LIGHT];
        /* How much each way gives when pushed: a table of three by three, the same across its middle. */
        num p = l, q = 0, r = 0, s = l, t = 0, u = l;
        for (int n = 0; n < 2; n++) {
            int c = n == 0 ? a : b;
            num i = n == 0 ? ax : bx, j = n == 0 ? ay : by, k = n == 0 ? az : bz;
            num A = B[c + I00], D = B[c + I01], E_ = B[c + I02], F_ = B[c + I11], G_ = B[c + I12], H_ = B[c + I22];
            p += k * k * F_ - 2 * j * k * G_ + j * j * H_; q += -k * k * D + i * k * G_ + j * k * E_ - i * j * H_; r += j * k * D - j * j * E_ - i * k * F_ + i * j * G_;
            s += k * k * A - 2 * i * k * E_ + i * i * H_; t += -j * k * A + i * k * D + i * j * E_ - i * i * G_; u += j * j * A - 2 * i * j * D + i * i * F_;
        }
        num share = 1, less = 0;
        if (phase == 1) {
            share = back_share; less = back_less;
            vx += clamp_((B[b] + bx - B[a] - ax) * back_rate, -12, 12); vy += clamp_((B[b + 1] + by - B[a + 1] - ay) * back_rate, -12, 12); vz += clamp_((B[b + 2] + bz - B[a + 2] - az) * back_rate, -12, 12);
        }
        num c1 = s * u - t * t, c2 = r * t - q * u, c3 = q * t - r * s, all = p * c1 + q * c2 + r * c3;
        if (all <= 0) return;
        num gx = -(c1 * vx + c2 * vy + c3 * vz) / all * share - less * x, gy = -(c2 * vx + (p * u - r * r) * vy + (q * r - p * t) * vz) / all * share - less * y, gz = -(c3 * vx + (q * r - p * t) * vy + (p * s - q * q) * vz) / all * share - less * z;
        J[o + LI] = x + gx; J[o + LI + 1] = y + gy; J[o + LI + 2] = z + gz;
        x = gx; y = gy; z = gz;
    }
    hit(a, B[a] + ax, B[a + 1] + ay, B[a + 2] + az, -x, -y, -z); hit(b, B[b] + bx, B[b + 1] + by, B[b + 2] + bz, x, y, z);
}
static void do_joint(int j, num small, int phase) {
    int o = j * NJ, kind = (int)J[o + LK], a = (int)J[o + L1], b = (int)J[o + L2];
    if (kind == GONE || (B[a + ASLEEP] == 1 && (B[b + ASLEEP] == 1 || B[b + LIGHT] == 0)) || (B[a + LIGHT] == 0 && B[b + ASLEEP] == 1)) return;
    num most = J[o + LPOWER] * small, low = J[o + LLOW], high = J[o + LHIGH];
    if (phase != 2) { if (B[a + LIGHT] > 0) face(a); if (B[b + LIGHT] > 0) face(b); }
    now_(a, o + LP, 0); now_(b, o + LQ, 3);
    num dx = B[b] + V_[3] - B[a] - V_[0], dy = B[b + 1] + V_[4] - B[a + 1] - V_[1], dz = B[b + 2] + V_[5] - B[a + 2] - V_[2];
    if (kind == SPRING) {
        num d = sqrt(dx * dx + dy * dy + dz * dz);
        if (d < 0.001) return;
        num give = small * (J[o + LDAMP] + small * J[o + LSTIFF]), soft = give > 0 ? 1 / give : 0;
        J[o + LANGLE] = d;
        if (phase != 2 && soft > 0) way_row(o, 0, a, b, dx / d, dy / d, dz / d, (d - J[o + LLONG]) * small * J[o + LSTIFF] * soft, -1e18, 1e18, soft, phase);
        J[o + LFORCE] = fabs(J[o + LI]) / small;
        return;
    }
    now_(a, o + LX, 6); now_(b, o + LY, 9); now_(a, o + LU, 12); now_(b, o + LV, 15);
    num x = V_[6], y = V_[7], z = V_[8], ux = V_[12], uy = V_[13], uz = V_[14], wx = y * uz - z * uy, wy = z * ux - x * uz, wz = x * uy - y * ux;
    /* How b's axis leans away from a's. */
    num ex = y * V_[11] - z * V_[10], ey = z * V_[9] - x * V_[11], ez = x * V_[10] - y * V_[9];
    if (kind == BALL_JOINT) {
        num lean = atan2(sqrt(ex * ex + ey * ey + ez * ez), x * V_[9] + y * V_[10] + z * V_[11]);
        J[o + LANGLE] = lean;
        if (most > 0) { turn_row(o, 3, a, b, 1, 0, 0, 0, -most, most, phase == 1 ? 2 : phase); turn_row(o, 4, a, b, 0, 1, 0, 0, -most, most, phase == 1 ? 2 : phase); turn_row(o, 5, a, b, 0, 0, 1, 0, -most, most, phase == 1 ? 2 : phase); }
        if (lean > high && lean < 3.1) { num n = sqrt(ex * ex + ey * ey + ez * ez); turn_row(o, 7, a, b, ex / n, ey / n, ez / n, lean - high, -1e18, 0, phase); } else J[o + LI + 7] = 0;
    } else {
        num turned = atan2(x * (uy * V_[17] - uz * V_[16]) + y * (uz * V_[15] - ux * V_[17]) + z * (ux * V_[16] - uy * V_[15]), ux * V_[15] + uy * V_[16] + uz * V_[17]);
        /* The axis of one stays the axis of the other. */
        turn_row(o, 3, a, b, ux, uy, uz, ex * ux + ey * uy + ez * uz, -1e18, 1e18, phase);
        turn_row(o, 4, a, b, wx, wy, wz, ex * wx + ey * wy + ez * wz, -1e18, 1e18, phase);
        if (kind == HINGE) {
            /* Angles go on past half a turn. */
            num was = J[o + LANGLE], jump = turned - was;
            jump -= 6.283185307 * FLOOR(jump / 6.283185307 + 0.5);
            turned = was + jump;
            J[o + LANGLE] = turned;
            if (most > 0) { num goal = J[o + LMOTOR]; B[b + WX] -= x * goal; B[b + WY] -= y * goal; B[b + WZ] -= z * goal; turn_row(o, 5, a, b, x, y, z, 0, -most, most, phase == 1 ? 2 : phase); B[b + WX] += x * goal; B[b + WY] += y * goal; B[b + WZ] += z * goal; }
            if (turned < low) turn_row(o, 7, a, b, x, y, z, turned - low, 0, 1e18, phase);
            else if (turned > high) turn_row(o, 7, a, b, x, y, z, turned - high, -1e18, 0, phase);
            else J[o + LI + 7] = 0;
        } else turn_row(o, 5, a, b, x, y, z, turned, -1e18, 1e18, phase);
    }
    if (kind == SLIDE) {
        V_[0] += dx; V_[1] += dy; V_[2] += dz; /* both push at the same place */
        num along = dx * x + dy * y + dz * z;
        J[o + LANGLE] = along;
        way_row(o, 0, a, b, ux, uy, uz, dx * ux + dy * uy + dz * uz, -1e18, 1e18, 0, phase);
        way_row(o, 1, a, b, wx, wy, wz, dx * wx + dy * wy + dz * wz, -1e18, 1e18, 0, phase);
        if (most > 0) { num goal = J[o + LMOTOR]; B[b + VX] -= x * goal; B[b + VY] -= y * goal; B[b + VZ] -= z * goal; way_row(o, 2, a, b, x, y, z, 0, -most, most, 0, phase == 1 ? 2 : phase); B[b + VX] += x * goal; B[b + VY] += y * goal; B[b + VZ] += z * goal; }
        if (along < low) way_row(o, 6, a, b, x, y, z, along - low, 0, 1e18, 0, phase);
        else if (along > high) way_row(o, 6, a, b, x, y, z, along - high, -1e18, 0, 0, phase);
        else J[o + LI + 6] = 0;
    } else hold_place(o, a, b, phase);
    if (phase == 2) {
        num f = sqrt(J[o + LI] * J[o + LI] + J[o + LI + 1] * J[o + LI + 1] + J[o + LI + 2] * J[o + LI + 2]) / small;
        if (kind == FIXED) f += sqrt(J[o + LI + 3] * J[o + LI + 3] + J[o + LI + 4] * J[o + LI + 4] + J[o + LI + 5] * J[o + LI + 5]) / small * 2;
        J[o + LFORCE] = f;
        if (f > J[o + LBREAK]) rp_unjoin(j);
    }
}
/* Those joined fall asleep together, and a motor keeps them awake. */
static void joints_rest(void) {
    for (int j = 0; j < nj; j++) {
        int o = j * NJ, a = (int)J[o + L1], b = (int)J[o + L2];
        if (J[o + LK] == GONE) continue;
        if (J[o + LMOTOR] != 0 && J[o + LPOWER] > 0) {
            int stuck = J[o + LANGLE] >= J[o + LHIGH] - 0.01 && J[o + LMOTOR] > 0 ? 1 : J[o + LANGLE] <= J[o + LLOW] + 0.01 && J[o + LMOTOR] < 0 ? 1 : 0;
            if (!stuck) { wake(a); wake(b); continue; }
        }
        if (B[a + LIGHT] == 0 || B[b + LIGHT] == 0) continue;
        if (B[a + ASLEEP] != B[b + ASLEEP]) { B[a + ASLEEP] = 0; B[b + ASLEEP] = 0; }
    }
}

/* ---- What's in the way ---- */
/*c*/static num Y_[8]; /*js const Y_ = new Float64Array(8);*/
/* how far, which way the surface faces, and which body (0 the world, -1 nothing) */
static void ray_box(num x, num y, num z, num dx, num dy, num dz, int who) { /* against the box in F */
    num in_ = -1e9, out = 1e9;
    int side = 0;
    num sign = 1;
    for (int k = 0; k < 3; k++) {
        num o = (x - F[0]) * F[3 + k * 3] + (y - F[1]) * F[4 + k * 3] + (z - F[2]) * F[5 + k * 3], d = dx * F[3 + k * 3] + dy * F[4 + k * 3] + dz * F[5 + k * 3], h = F[12 + k];
        if (fabs(d) < 1e-9) { if (fabs(o) > h) return; continue; }
        num p = (-h - o) / d, q = (h - o) / d, s = -1;
        if (p > q) { num swap = p; p = q; q = swap; s = 1; }
        if (p > in_) { in_ = p; side = k; sign = s; }
        if (q < out) out = q;
    }
    if (in_ > out || in_ < 0 || in_ >= Y_[0]) return;
    Y_[0] = in_; Y_[1] = F[3 + side * 3] * sign; Y_[2] = F[4 + side * 3] * sign; Y_[3] = F[5 + side * 3] * sign; Y_[4] = who;
}
static void rp_ray(num x, num y, num z, num dx, num dy, num dz, num far, int skip) { /* dx, dy, dz: length 1 */
    Y_[0] = far; Y_[1] = 0; Y_[2] = 1; Y_[3] = 0; Y_[4] = -1;
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        if (i == skip || B[b + KIND] == NOTHING || (skip > 0 && B[b + GROUP] > 0 && B[b + GROUP] == B[skip * NB + GROUP])) continue;
        num ox = B[b] - x, oy = B[b + 1] - y, oz = B[b + 2] - z, r = B[b + REACH];
        if (B[b + KIND] == WALKER) { oy += B[b + HH] / 2; r = B[b + HH]; }
        num along = ox * dx + oy * dy + oz * dz, off = ox * ox + oy * oy + oz * oz - along * along;
        if (off > r * r || along < -r || along - r > Y_[0]) continue;
        if (B[b + BALL] > 0 && B[b + KIND] == SOLID) {
            num t = along - sqrt(r * r - off);
            if (t < 0 || t >= Y_[0]) continue;
            Y_[0] = t; Y_[1] = (dx * t - ox) / r; Y_[2] = (dy * t - oy) / r; Y_[3] = (dz * t - oz) / r; Y_[4] = i;
            continue;
        }
        first_box(b);
        if (B[b + KIND] == WALKER) { F[1] += B[b + HH] / 2; F[12] = F[14] = B[b + BALL] * 0.8; F[13] = B[b + HH] / 2; }
        ray_box(x, y, z, dx, dy, dz, i);
    }
    /* Walls, square by square. Each is kept in all the squares it's near, so steps of 4 metres miss none. */
    int last = -1;
    num flat = sqrt(dx * dx + dz * dz), step = flat > 0.001 ? 4 / flat : 1e9;
    if (nw > 0) for (num t = 0; t < Y_[0] + step; t += step) {
        int q = square(x + dx * t, z + dz * t);
        if (q != last) for (int g = (int)G[q]; g >= 0; g = (int)H[g * 2 + 1]) { wall_box((int)H[g * 2] * NW); ray_box(x, y, z, dx, dy, dz, 0); }
        last = q;
    }
    if (bhigh > 0) {
        if (rb_ray(x, y, z, dx, dy, dz, Y_[0]) != 0 && hit_[6] < Y_[0]) { Y_[0] = hit_[6]; for (int c = 0; c < 3; c++) Y_[1 + c] = hit_[3 + c] - hit_[c]; Y_[4] = 0; }
        return;
    }
    /* The ground: on in steps until under it, then closer in. */
    if (cells == 0 && dy >= 0) return;
    num low = 0, t = 0, pace = clamp_(land_gap / 2, 0.25, 2);
    if (y < ground(x, z)) return;
    while (t < Y_[0]) {
        low = t; t += pace;
        if (t > Y_[0]) t = Y_[0];
        num px = x + dx * t, pz = z + dz * t;
        if (y + dy * t < ground(px, pz)) {
            for (int k = 0; k < 14; k++) { num mid = (low + t) / 2; if (y + dy * mid < ground(x + dx * mid, z + dz * mid)) t = mid; else low = mid; }
            px = x + dx * t; pz = z + dz * t;
            num nx = (ground(px - 0.3, pz) - ground(px + 0.3, pz)) / 0.6, nz = (ground(px, pz - 0.3) - ground(px, pz + 0.3)) / 0.6, n = sqrt(1 + nx * nx + nz * nz);
            Y_[0] = t; Y_[1] = nx / n; Y_[2] = 1 / n; Y_[3] = nz / n; Y_[4] = 0;
            return;
        }
        if (dy > 0 && y + dy * t > 1000) return;
        pace *= 1.03;
    }
}
static num rp_ray_hit(int k) { return Y_[k]; }

/* ---- Cars: a body on four springs, with tyres that grip ---- */
static int rp_car(int i, num across, num low, num front, num back) {
    int c = 0;
    while (c < nk && K[c * NC + BODY] >= 0) c++;
    if (c == nk) { if (nk == room_k) { K = more_room(K, (room_k + 32) * NC); room_k += 32; } nk++; }
    int o = c * NC;
    for (int k = 0; k < NC; k++) K[o + k] = 0;
    K[o + BODY] = i; K[o + DRIVEN] = 10; K[o + TOP] = 26; K[o + POWER] = 11; K[o + HOLD] = 1.5; K[o + BETWEEN] = front - back;
    for (int k = 0; k < 4; k++) { K[o + SPOTS + k * 3] = k % 2 == 0 ? -across : across; K[o + SPOTS + k * 3 + 1] = low; K[o + SPOTS + k * 3 + 2] = k < 2 ? front : back; }
    B[i * NB + CAR] = c;
    return c;
}
static void rp_drive(int c, num gas, num wheel, int braking, num top, num power, num hold) {
    int o = c * NC;
    K[o + GAS] = gas; K[o + WHEEL] = wheel; K[o + BRAKING] = braking; K[o + DRIVEN] = 0; K[o + TOP] = top; K[o + POWER] = power; K[o + HOLD] = hold;
    if (gas != 0 || B[(int)K[o + BODY] * NB + ASLEEP] == 0) wake((int)K[o + BODY] * NB);
}
static num rp_car_at(int c, int k) { return K[c * NC + k]; }
static int turn_about = 0;
static void drive_car(int b, int c, num small) {
    num fx = B[b + R02], fy = B[b + R12], fz = B[b + R22], sx = B[b + R00], sy = B[b + R10], sz = B[b + R20], ux = B[b + R01], uy = B[b + R11], uz = B[b + R21];
    num ahead = B[b + VX] * fx + B[b + VY] * fy + B[b + VZ] * fz, aside = B[b + VX] * sx + B[b + VY] * sy + B[b + VZ] * sz, quick = fabs(ahead);
    K[c + AHEAD] = ahead; K[c + ASIDE] = aside; K[c + DOWN] = 0;
    if (uy < 0.3) return;
    /* How sharp it turns at this speed. */
    num bend = clamp_(quick / 5, 0, 1) * 2.1 / (1 + quick * 0.045), braking = K[c + BRAKING];
    num turn = -K[c + WHEEL] * clamp_(atan2(K[c + BETWEEN] * bend, clamp_(quick, 1.5, 100)) * (braking ? 1.25 : 1), 0.05, 0.62);
    num st = sin(turn), ct = cos(turn), share = B[b + WEIGHT] / 4, gas = K[c + GAS];
    turn_about = 3 - turn_about; /* left wheels first, then right ones, so it runs straight */
    for (int n = 0; n < 4; n++) {
        int i = turn_about == 0 ? n : n % 2 == 0 ? n + 1 : n - 1;
        num u = K[c + SPOTS + i * 3], v = K[c + SPOTS + i * 3 + 1], w = K[c + SPOTS + i * 3 + 2];
        num rx = sx * u + ux * v + fx * w, ry = sy * u + uy * v + fy * w, rz = sz * u + uz * v + fz * w, px = B[b] + rx, py = B[b + 1] + ry, pz = B[b + 2] + rz;
        num in_ = (built(px, py + 0.45, pz) - py) * uy;
        K[c + DIPS + i] = clamp_(in_, -SAG, 0.2);
        if (in_ < -SAG) continue;
        K[c + DOWN] += 1;
        num vx = B[b + VX] + B[b + WY] * rz - B[b + WZ] * ry, vy = B[b + VY] + B[b + WZ] * rx - B[b + WX] * rz, vz = B[b + VZ] + B[b + WX] * ry - B[b + WY] * rx;
        /* The spring, and what stops it bouncing on. */
        num sink = -(vx * ux + vy * uy + vz * uz), press_ = PULL * (1 + clamp_(in_, -1, 0.22) / SAG) + sink * 9;
        if (in_ > 0.22) press_ += (in_ - 0.22) * 500 + clamp_(sink, 0, 30) * 40;
        num load = clamp_(press_, 0, PULL * 14) * share * small;
        /* Along and across the wheel: the front ones are steered. */
        num s = i < 2 ? st : 0, k = i < 2 ? ct : 1;
        num wx = fx * k + sx * s, wy = fy * k + sy * s, wz = fz * k + sz * s, ax = sx * k - fx * s, ay = sy * k - fy * s, az = sz * k - fz * s;
        num along = vx * wx + vy * wy + vz * wz, across = vx * ax + vy * ay + vz * az, go = 0;
        if (K[c + DRIVEN] > 0.3) go = clamp_(-along * 4, -6, 6);
        else if (gas * ahead < -0.3) go = gas * K[c + POWER] * 2.4;
        else if (gas != 0) go = gas * K[c + POWER] * clamp_(1 - quick / (gas > 0 ? K[c + TOP] : K[c + TOP] * 0.35), 0, 1);
        else go = -along * 0.35;
        if (braking) go = i > 1 ? -clamp_(along * 3, -11, 11) : go * 0.4;
        num fore = go * share * small, side = -across * share * clamp_(small * 42, 0, 0.55), most = load * K[c + HOLD] * (braking && i > 1 ? 0.42 : 1), asked = sqrt(fore * fore + side * side);
        if (asked > most) { fore *= most / asked; side *= most / asked; }
        hit(b, px, py, pz, ux * load, uy * load, uz * load);
        /* The tyres push nearer its middle than real ones, so it leans but rarely rolls. */
        num lift = -v * 0.7;
        hit(b, px + ux * lift, py + uy * lift, pz + uz * lift, wx * fore + ax * side, wy * fore + ay * side, wz * fore + az * side);
    }
    num slow = (quick * 0.0012 + K[c + FLOOD]) * small;
    B[b + VX] -= B[b + VX] * slow; B[b + VZ] -= B[b + VZ] * slow;
}
static void mind_car(int b, int c, num dt) {
    K[c + DRIVEN] += dt;
    num sea = bhigh > 0 ? rb_wet(B[b], B[b + 1], B[b + 2]) : sea_y;
    K[c + FLOOD] = clamp_((sea - (B[b + 1] + K[c + SPOTS + 1]) - 0.12) * 4, 0, 5);
    if (K[c + DOWN] > 0) { K[c + OVER] = 0; B[b + WY] -= B[b + WY] * 1.1 * dt; return; }
    /* In the air it levels out a bit, and on its roof or side it gets back up. */
    B[b + WX] -= B[b + WX] * 1.2 * dt; B[b + WZ] -= B[b + WZ] * 1.2 * dt;
    if (B[b + R11] > 0.55 || fabs(B[b + VX]) + fabs(B[b + VY]) + fabs(B[b + VZ]) > 2.5) { K[c + OVER] = 0; return; }
    K[c + OVER] += dt;
    if (K[c + OVER] < 1.4) return;
    num turn = atan2(B[b + R02], B[b + R22]);
    rp_place(FLOOR(b / NB), B[b], B[b + 1] + 0.9, B[b + 2], turn, 0, 0);
    B[b + WX] = B[b + WY] = B[b + WZ] = 0; K[c + OVER] = 0;
}

/* ---- One picture's worth ---- */
static void settle(int b, num dt) {
    num slow = 1 - (B[b + BALL] > 0 ? 0.85 : 0.35) * dt;
    for (int k = 0; k < 3; k++) B[b + WX + k] *= slow;
    if (fabs(B[b]) > edge_) { B[b] = clamp_(B[b], -edge_, edge_); B[b + VX] = 0; }
    if (fabs(B[b + 2]) > edge_) { B[b + 2] = clamp_(B[b + 2], -edge_, edge_); B[b + VZ] = 0; }
    num low = bhigh > 0 ? 0 : ground(B[b], B[b + 2]);
    if (B[b + 1] < low - 0.2) { B[b + 1] = low + B[b + HH]; B[b + VY] = 0; } /* it got under the ground somehow */
    face(b);
    num calm = 0;
    for (int k = 0; k < 3; k++) calm += B[b + VX + k] * B[b + VX + k] + B[b + WX + k] * B[b + WX + k] * 0.3;
    if (calm > 0.02 || (B[b + CAR] >= 0 && K[(int)B[b + CAR] * NC + DRIVEN] < 1)) { B[b + STILL] = 0; return; }
    B[b + STILL] += dt;
    if (B[b + STILL] < 0.6) return;
    B[b + ASLEEP] = 1;
    for (int k = 0; k < 6; k++) B[b + VX + k] = 0;
}
static void rp_step(num dt) {
    if (nb < 2) return;
    num small = dt / STEPS;
    /* As stiff as these small steps allow, and far from swinging. */
    num omega = 6.2832 * clamp_(0.25 / small, 5, 60), a1 = 20 + small * omega, a2 = small * omega * a1;
    back_rate = omega / a1; back_share = a2 / (1 + a2); back_less = 1 / (1 + a2);
    int awake = 0;
    for (int i = 1; i < nb; i++) {
        int b = i * NB;
        B[b + BUMP] = 0; B[b + HITV] = 0;
        if (B[b + KIND] != SOLID || B[b + ASLEEP] == 1) continue;
        if (bhigh > 0 && there(FLOOR(B[b]) >> 4, FLOOR(B[b + 2]) >> 4) == 0) { B[b + ASLEEP] = 1; continue; } /* far off, it waits */
        awake++;
        for (int k = 0; k < 6; k++) B[b + GX + k] = 0;
        if (B[b + CAR] >= 0) mind_car(b, (int)B[b + CAR] * NC, dt);
        if (sea_y > -999 || bhigh > 0) swim(b, dt);
    }
    if (awake == 0) { nt = 0; return; }
    find_touches(dt);
    for (int s = 0; s < STEPS; s++) {
        for (int i = 1; i < nb; i++) {
            int b = i * NB;
            if (B[b + KIND] != SOLID || B[b + ASLEEP] == 1) continue;
            B[b + VY] -= PULL * small;
            if (B[b + CAR] >= 0) drive_car(b, (int)B[b + CAR] * NC, small);
        }
        for (int r = 0; r < nr; r++) pull_rope(r, small);
        for (int k = 0; k < nt; k++) { int t = k * NT; shove(t, (int)T[t + TA], (int)T[t + TB], T[t + JN], T[t + JS], T[t + JU]); }
        for (int j = 0; j < nj; j++) do_joint(j, small, 0);
        for (int j = 0; j < nj; j++) do_joint(j, small, 1);
        for (int k = 0; k < nt; k++) { int t = k * NT; press(t, (int)T[t + TA], (int)T[t + TB], small, 1); }
        for (int i = 1; i < nb; i++) {
            int b = i * NB;
            if (B[b + KIND] != SOLID) continue;
            if (B[b + ASLEEP] == 0) move(b, small);
            else if (B[b + HELD] == 0) for (int k = 0; k < 6; k++) B[b + VX + k] = 0; /* asleep, it's as good as a wall */
        }
        for (int j = 0; j < nj; j++) do_joint(j, small, 2);
        for (int k = 0; k < nt; k++) { int t = k * NT; press(t, (int)T[t + TA], (int)T[t + TB], small, 0); }
    }
    for (int k = 0; k < nt; k++) {
        int t = k * NT, a = (int)T[t + TA], b = (int)T[t + TB];
        num speed = -T[t + CLOSING];
        if (T[t + JN] <= 0 || speed <= 0) continue;
        if (B[a + KIND] == WALKER) {
            num v = -(B[b + VX] * T[t + NX] + B[b + VZ] * T[t + NZ]);
            if (v > B[a + HITV]) { B[a + HITV] = v; B[a + HITX] = -T[t + NX]; B[a + HITZ] = -T[t + NZ]; }
            continue;
        }
        if (speed > 1 && T[t + SPRINGY] > 0) { /* it comes back as fast as it bounces */
            num now = 0;
            for (int c = 0; c < 3; c++) now += T[t + NX + c] * (B[b + VX + c] - B[a + VX + c]) + B[b + WX + c] * T[t + B1 + c] - B[a + WX + c] * T[t + A1 + c];
            if (now < T[t + SPRINGY] * speed) shove(t, a, b, T[t + NM] * (T[t + SPRINGY] * speed - now), 0, 0);
        }
        if (speed > B[a + BUMP]) B[a + BUMP] = speed;
        if (speed > B[b + BUMP]) B[b + BUMP] = speed;
    }
    for (int i = 1; i < nb; i++) if (B[i * NB + KIND] == SOLID && B[i * NB + ASLEEP] == 0) settle(i * NB, dt);
    joints_rest();
}
static int rp_count(int what) { /* 0 touches, 1 bodies that are awake */
    if (what == 0) return nt;
    int n = 0;
    for (int i = 1; i < nb; i++) if (B[i * NB + KIND] == SOLID && B[i * NB + ASLEEP] == 0) n++;
    return n;
}
static void rb_put(int x, int y, int z, int k) { rb_write(x, y, z, k); rb_relight(x, z); wake_near(x + 0.5, y + 0.5, z + 0.5, 1.2); }
static void rp_clear(void) { nb = 1; nt = 0; nl = 0; nk = 0; nr = 0; nj = 0; nw = 0; ng = 0; cells = 0; bhigh = 0; sea_y = -1000; edge_ = 1e9; if (G) for (int i = 0; i < HASH; i++) G[i] = -1; }
#endif
