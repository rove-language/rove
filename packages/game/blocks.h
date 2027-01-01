/* A world of blocks, a metre each: hills, caves, trees and water that go on
 * as far as anyone walks.
 *
 * physics.h takes this in, and so physics.js is made from it too: it keeps
 * to what C and JavaScript share, like physics.h itself.
 *
 * The world is kept in towers of 16 by 16 blocks. Only those near the
 * camera are there: 16 by 16 towers, and a new one takes the place of one
 * that's far behind. A block is one byte, its light another: the sky's in
 * the high half, torches' in the low half. */
#ifndef ROVE_BLOCKS_H
#define ROVE_BLOCKS_H
#include <math.h>
#include <stdlib.h>
#include <string.h>
typedef double num;
#define FLOOR(x) ((int)floor(x))
#define MOD(x, n) ((int)fmod(x, n))
static num *more_room(num *old, int n) { return (num *)realloc(old, sizeof(num) * (size_t)n); }
static unsigned char *more_bytes(int n) { return (unsigned char *)calloc((size_t)n, 1); }
static int *more_whole(int *old, int n) { return (int *)realloc(old, sizeof(int) * (size_t)n); }
static int mul(int a, int b) { return (int)((unsigned)a * (unsigned)b); }
/*js const sqrt = Math.sqrt, fabs = Math.abs, sin = Math.sin, cos = Math.cos, exp = Math.exp, atan2 = Math.atan2, FLOOR = Math.floor, MOD = (x, n) => x % n, mul = Math.imul;
const more_room = (array, n) => { const big = new Float64Array(n); if (array) big.set(array); return big; };
const more_bytes = (n) => new Uint8Array(n);
const more_whole = (array, n) => { const big = new Int32Array(n); if (array) big.set(array); return big; };*/

enum { BWIDE = 256, BMASK = 255, BSLOTS = 256, BFAR = 1000000 };
enum { /* the kinds the hills are made of, in the order of BLOCKS in blocks.rv */
    AIR, STONE, DIRT, GRASS, SAND, WATER, LOG, LEAVES, PLANKS, COBBLE, GLASS, BRICK, SNOW, COAL, IRON, GOLD, DIAMOND, CRYSTAL, TORCH,
    TALL_GRASS, POPPY, DANDELION, BIRCH, BIRCH_LEAVES, NEEDLES, BEDROCK
};
enum { CUBE = 0, PLANT = 1, POST = 2, LIQUID = 3 }; /* a kind's form */
enum { KFORM, KCLEAR, KLIGHT, KDIM, KSIDE, KSR, KSG, KSB, KTOP, KTR, KTG, KTB, KUNDER, KUR, KUG, KUB, NK };

/*c*/static unsigned char *BW = 0, *BL = 0; /*js let BW = null, BL = null;*/
/*c*/static int *Q = 0; /*js let Q = null;*/
/*c*/static num BT[512], BK[256 * 16], BX_[24], BN_[325], BO_[325], hit_[8], FC[8], BS[18]; /*js const BT = new Float64Array(512), BK = new Float64Array(4096), BX_ = new Float64Array(24), BN_ = new Float64Array(325), BO_ = new Float64Array(325), hit_ = new Float64Array(8), FC = new Float64Array(8), BS = new Float64Array(18);*/
static num *BV = 0, *BI = 0;
static int bhigh = 0, bseed = 1, bsea = 0, bcaves = 1, btrees = 1, room_q = 0, room_v = 0, room_i = 0, nv = 0, ni = 0, bsize = 0, blit = 0;
static num bhills = 14;

static int slot_of(int cx, int cz) { return (cz & 15) * 16 + (cx & 15); }
static int there(int cx, int cz) { return BT[slot_of(cx, cz) * 2] == cx && BT[slot_of(cx, cz) * 2 + 1] == cz ? 1 : 0; }
static int place_of(int x, int y, int z) { return (y * BWIDE + (z & BMASK)) * BWIDE + (x & BMASK); }
/* What's at a place, by whole numbers. Where no tower is yet, it's stone. */
static int rb_at(int x, int y, int z) {
    if (y < 0) return BEDROCK;
    if (y >= bhigh) return AIR;
    if (there(x >> 4, z >> 4) == 0) return STONE;
    return BW[place_of(x, y, z)];
}
static int solid_kind(int k) { return k != AIR && BK[k * NK + KFORM] == CUBE ? 1 : 0; }
static int rb_solid(int x, int y, int z) { return solid_kind(rb_at(x, y, z)); }
static int rb_ready(int cx, int cz) { return there(cx, cz); }
static int rb_light(int x, int y, int z, int torch) {
    if (y >= bhigh) return torch == 1 ? 0 : 15;
    if (y < 0) return 0;
    if (there(x >> 4, z >> 4) == 0) return torch == 1 ? 0 : 15;
    int l = BL[place_of(x, y, z)];
    return torch == 1 ? l & 15 : l >> 4;
}

static void rb_kind(int k, int what, num v) { BK[k * NK + what] = v; }
static void rb_start(int high, int seed, int sea, num hills, int caves, int trees, int size) {
    if (bhigh != high) { BW = more_bytes(BWIDE * BWIDE * high); BL = more_bytes(BWIDE * BWIDE * high); }
    bhigh = high; bseed = seed; bsea = sea; bhills = hills; bcaves = caves; btrees = trees; bsize = size;
    for (int i = 0; i < 512; i++) BT[i] = BFAR;
}

/* ---- Hills, caves and trees, from nothing but a place and the seed ---- */
static num chance(int x, int y, int z) {
    int h = mul(x, 374761393) ^ mul(y, 668265263) ^ mul(z, 1274126177) ^ mul(bseed, 1103515245);
    h = mul(h ^ ((h >> 15) & 131071), 2246822519);
    h = mul(h ^ ((h >> 13) & 524287), 3266489917);
    return ((h ^ ((h >> 16) & 65535)) & 16777215) / 16777216.0;
}
static num soft(num t) { return t * t * (3 - 2 * t); }
static num hilly(num x, num z, int k) {
    int ix = FLOOR(x), iz = FLOOR(z);
    num u = soft(x - ix), v = soft(z - iz), a = chance(ix, k, iz), b = chance(ix + 1, k, iz), c = chance(ix, k, iz + 1), d = chance(ix + 1, k, iz + 1);
    return (a + (b - a) * u) * (1 - v) + (c + (d - c) * u) * v;
}
static num hollow(num x, num y, num z, int k) {
    int iy = FLOOR(y);
    num v = soft(y - iy);
    return hilly(x, z, k + iy) * (1 - v) + hilly(x, z, k + iy + 1) * v;
}
/* How high the hills are in this column. */
static int hill(int x, int z) {
    num h = hilly(x / 71.0, z / 71.0, 1) * 0.55 + hilly(x / 31.0, z / 31.0, 2) * 0.28 + hilly(x / 13.0, z / 13.0, 3) * 0.12 + hilly(x / 5.0, z / 5.0, 4) * 0.05;
    num m = (hilly(x / 150.0 + 7.3, z / 150.0 + 2.1, 5) - 0.5) * 4, r = 1 - fabs(hilly(x / 46.0, z / 46.0, 6) * 2 - 1);
    m = m < 0 ? 0 : m > 1 ? 1 : soft(m);
    /* Where the game begins it's dry and gentle. */
    num from = sqrt(x * 1.0 * x + z * 1.0 * z) / 40, near_ = from > 1 ? 0 : 1 - soft(from);
    num up = (h - 0.4) * 2.4 * bhills * (1 - m * 0.3) + m * r * r * bhills * 1.9 + 2.5;
    up = up * (1 - near_) + (3.2 + (h - 0.4) * 6) * near_;
    int y = FLOOR(bsea + up);
    return y < 3 ? 3 : y > bhigh - 12 ? bhigh - 12 : y;
}
static num tunnel_a(num x, num y, num z) { return hollow(x / 21.0, y / 15.0, z / 21.0, 100); }
static num tunnel_b(num x, num y, num z) { return hollow(x / 25.0 + 40.5, y / 17.0, z / 25.0 + 11.5, 200); }
static int is_hollow(num a, num b, int y, int top) {
    if (y < 2 || (top < bsea + 4 && y > top - 6)) return 0;
    num deep = (top - y) / 30.0, wide = 0.05 + (deep > 1 ? 1 : deep) * 0.035;
    if (fabs(a - 0.5) < wide && fabs(b - 0.5) < wide * 1.25) return 1;
    return top - y > 14 && a > 0.72 ? 1 : 0; /* a hall, deep down */
}
static void put_in(int cx, int cz, int x, int y, int z, int k, int over) {
    if (x >> 4 != cx || z >> 4 != cz || y < 1 || y >= bhigh) return;
    int at = place_of(x, y, z), was = BW[at];
    if (was == AIR || (was >= TALL_GRASS && was <= DANDELION) || (over == 1 && was != BEDROCK)) BW[at] = k;
}
static int snow_line(int x, int z) { return FLOOR(bsea + bhills * 1.55 + chance(x, 9, z) * 3); }
static void plant_tree(int cx, int cz, int x, int z) {
    int y = hill(x, z);
    if (y <= bsea + 1 || y >= snow_line(x, z) + 3) return;
    if (bcaves == 1 && is_hollow(tunnel_a(x, y, z), tunnel_b(x, y, z), y, y) == 1) return;
    num pick = chance(x, 21, z);
    int pine = y > bsea + bhills * 0.9 ? 1 : hilly(x / 60.0, z / 60.0, 11) > 0.62 ? 1 : 0, tall = 4 + FLOOR(pick * 3), trunk = LOG, leaf = LEAVES;
    if (pine == 1) {
        tall += 3; leaf = NEEDLES;
        for (int k = 2; k <= tall + 1; k++) {
            int r = k > tall ? 0 : (tall - k) % 2 == 0 ? 1 : 2;
            if (k > tall - 2 && r > 1) r = 1;
            for (int a = -r; a <= r; a++) for (int b = -r; b <= r; b++) if (r == 0 || (a < 0 ? -a : a) + (b < 0 ? -b : b) < r * 2) put_in(cx, cz, x + a, y + k, z + b, leaf, 0);
        }
    } else {
        if (pick > 0.62) { trunk = BIRCH; leaf = BIRCH_LEAVES; }
        for (int k = tall - 2; k <= tall + 1; k++) {
            int r = k >= tall ? 1 : 2;
            for (int a = -r; a <= r; a++) for (int b = -r; b <= r; b++) {
                if ((a == r || a == -r) && (b == r || b == -r) && (k == tall + 1 || chance(x + a, k, z + b) < 0.5)) continue;
                put_in(cx, cz, x + a, y + k, z + b, leaf, 0);
            }
        }
    }
    for (int k = 1; k < tall; k++) put_in(cx, cz, x, y + k, z, trunk, 1);
    for (int k = 1; k < tall; k++) if (x >> 4 == cx && z >> 4 == cz && y + k < bhigh) BW[place_of(x, y + k, z)] = trunk;
    put_in(cx, cz, x, y, z, DIRT, 1);
}
/* Clears the place for a tower, and with `wild` grows the hills in it. */
static void rb_grow(int cx, int cz, int wild) {
    int s = slot_of(cx, cz), x0 = cx * 16, z0 = cz * 16, rows = FLOOR((bhigh + 3) / 4) + 1;
    BT[s * 2] = cx; BT[s * 2 + 1] = cz;
    for (int y = 0; y < bhigh; y++) for (int z = z0; z < z0 + 16; z++) {
        int at = place_of(x0, y, z);
        for (int i = 0; i < 16; i++) { BW[at + i] = y == 0 && wild == 1 ? BEDROCK : AIR; BL[at + i] = 0; }
    }
    if (wild == 0) return;
    if (bsize > 0 && (x0 + 16 <= -bsize / 2 || x0 >= bsize / 2 || z0 + 16 <= -bsize / 2 || z0 >= bsize / 2)) {
        for (int z = z0; z < z0 + 16; z++) for (int x = x0; x < x0 + 16; x++) BW[place_of(x, 0, z)] = AIR;
        return;
    }
    /* Caves are worked out at every fourth place, and between those smoothly. */
    if (rows > 13) rows = 13;
    num up = (bhigh + 3.0) / (rows - 1);
    if (up < 4) up = 4;
    if (bcaves == 1) for (int j = 0; j < rows; j++) for (int b = 0; b < 5; b++) for (int a = 0; a < 5; a++) {
        BN_[(j * 5 + b) * 5 + a] = tunnel_a(x0 + a * 4, j * up, z0 + b * 4);
        BO_[(j * 5 + b) * 5 + a] = tunnel_b(x0 + a * 4, j * up, z0 + b * 4);
    }
    for (int z = z0; z < z0 + 16; z++) for (int x = x0; x < x0 + 16; x++) {
        int top = hill(x, z), snowy = top >= snow_line(x, z) ? 1 : 0, beach = top <= bsea + 1 ? 1 : 0, deep_dirt = 2 + FLOOR(chance(x, 12, z) * 2), bare = top > bsea + bhills * 1.25 ? 1 : 0;
        int ga = (x - x0) >> 2, gb = (z - z0) >> 2;
        num fa = ((x - x0) & 3) / 4.0, fb = ((z - z0) & 3) / 4.0;
        for (int y = 1; y <= top || y <= bsea; y++) {
            int at = place_of(x, y, z);
            if (y > top) { BW[at] = WATER; continue; }
            if (bcaves == 1) {
                int gj = FLOOR(y / up), o = (gj * 5 + gb) * 5 + ga;
                num fj = y / up - gj, a = 0, b = 0;
                for (int c = 0; c < 8; c++) {
                    num w = ((c & 1) == 1 ? fa : 1 - fa) * ((c & 2) == 2 ? fb : 1 - fb) * ((c & 4) == 4 ? fj : 1 - fj);
                    int q = o + (c & 1) + ((c & 2) == 2 ? 5 : 0) + ((c & 4) == 4 ? 25 : 0);
                    a += BN_[q] * w; b += BO_[q] * w;
                }
                if (is_hollow(a, b, y, top) == 1) {
                    /* Crystals grow on the floor of deep caves. */
                    if (y < bsea && y > 2 && top - y > 9 && BW[at - BWIDE * BWIDE] != AIR && BW[at - BWIDE * BWIDE] != CRYSTAL && chance(x, y + 300, z) < 0.02) BW[at] = CRYSTAL;
                    continue;
                }
            }
            int k = STONE;
            if (y == top) k = beach == 1 ? SAND : snowy == 1 ? SNOW : bare == 1 && chance(x, 15, z) < 0.5 ? STONE : GRASS;
            else if (y > top - deep_dirt) k = beach == 1 ? SAND : bare == 1 ? STONE : DIRT;
            else {
                num seam = chance(x >> 1, (y >> 1) + 500, z >> 1);
                if (seam < 0.034 && chance(x, y + 700, z) > 0.25) k = seam < 0.003 && y < bsea * 0.6 ? DIAMOND : seam < 0.009 && y < bsea ? GOLD : seam < 0.019 ? IRON : COAL;
            }
            BW[at] = k;
        }
        if (top > bsea && top + 1 < bhigh && BW[place_of(x, top, z)] == GRASS) {
            num c = chance(x, 31, z), lush = hilly(x / 17.0, z / 17.0, 12);
            if (c < lush * lush * 0.26) BW[place_of(x, top + 1, z)] = c < 0.004 ? POPPY : c < 0.009 ? DANDELION : TALL_GRASS;
        }
    }
    if (btrees == 0) return;
    /* At most one tree in each square of five. Those next door reach in. */
    for (int b = FLOOR((z0 - 3) / 5.0); b * 5 <= z0 + 18; b++) for (int a = FLOOR((x0 - 3) / 5.0); a * 5 <= x0 + 18; a++) {
        int x = a * 5 + FLOOR(chance(a, 41, b) * 4), z = b * 5 + FLOOR(chance(a, 42, b) * 4);
        if (x * x + z * z < 30) continue;
        num wood = hilly(x / 48.0, z / 48.0, 13);
        if (chance(a, 43, b) < (wood > 0.5 ? 0.62 : 0.07)) plant_tree(cx, cz, x, z);
    }
}

/* ---- Light: it loses one of its fifteen steps with each block ---- */
static void queue(int x, int y, int z) {
    if (blit * 3 + 3 > room_q) { room_q = room_q * 2 + 30000; Q = more_whole(Q, room_q); }
    Q[blit * 3] = x; Q[blit * 3 + 1] = y; Q[blit * 3 + 2] = z;
    blit++;
}
/* Lets light go on from every place in the queue. */
static void spread(int torch) {
    for (int i = 0; i < blit; i++) {
        int x = Q[i * 3], y = Q[i * 3 + 1], z = Q[i * 3 + 2], l = BL[place_of(x, y, z)];
        int mine = torch == 1 ? l & 15 : l >> 4;
        if (mine < 2) continue;
        for (int f = 0; f < 6; f++) {
            int nx = f == 0 ? x + 1 : f == 1 ? x - 1 : x, ny = f == 2 ? y + 1 : f == 3 ? y - 1 : y, nz = f == 4 ? z + 1 : f == 5 ? z - 1 : z;
            if (ny < 0 || ny >= bhigh) continue;
            if ((nx >> 4 != x >> 4 || nz >> 4 != z >> 4) && there(nx >> 4, nz >> 4) == 0) continue;
            int at = place_of(nx, ny, nz), less = (int)BK[BW[at] * NK + KDIM];
            if (less >= 15) continue;
            int next_ = mine - less, old = BL[at], has = torch == 1 ? old & 15 : old >> 4;
            if (next_ <= has) continue;
            BL[at] = torch == 1 ? (old & 240) | next_ : (old & 15) | (next_ << 4);
            queue(nx, ny, nz);
        }
    }
}
/* Works out the light in these columns anew. What's round them stays. */
static void relight(int x0, int z0, int x1, int z1) {
    for (int torch = 0; torch < 2; torch++) {
        blit = 0;
        for (int z = z0; z <= z1; z++) for (int x = x0; x <= x1; x++) {
            if (there(x >> 4, z >> 4) == 0) continue;
            int l = 15;
            for (int y = bhigh - 1; y >= 0; y--) {
                int at = place_of(x, y, z), k = BW[at];
                if (torch == 1) {
                    int own = (int)BK[k * NK + KLIGHT];
                    BL[at] = (BL[at] & 240) | own;
                    if (own > 1) queue(x, y, z);
                    continue;
                }
                int less = (int)BK[k * NK + KDIM];
                if (less >= 15) l = 0; else if (less > 1) l = l > less ? l - less : 0;
                BL[at] = (BL[at] & 15) | (l << 4);
            }
        }
        /* Light goes sideways only from where a column beside it is darker. */
        if (torch == 0) for (int z = z0; z <= z1; z++) for (int x = x0; x <= x1; x++) {
            if (there(x >> 4, z >> 4) == 0) continue;
            for (int y = bhigh - 1; y >= 0; y--) {
                int l = BL[place_of(x, y, z)] >> 4;
                if (l < 2) { if (l == 0 && BK[BW[place_of(x, y, z)] * NK + KDIM] >= 15) break; continue; }
                if ((x < x1 && BL[place_of(x + 1, y, z)] >> 4 < l - 1) || (x > x0 && BL[place_of(x - 1, y, z)] >> 4 < l - 1) || (z < z1 && BL[place_of(x, y, z + 1)] >> 4 < l - 1) || (z > z0 && BL[place_of(x, y, z - 1)] >> 4 < l - 1)
                    || x == x0 || x == x1 || z == z0 || z == z1 || (y > 0 && BL[place_of(x, y - 1, z)] >> 4 < l - 1)) queue(x, y, z);
            }
        }
        /* And in from the edge. */
        for (int z = z0 - 1; z <= z1 + 1; z++) for (int x = x0 - 1; x <= x1 + 1; x++) {
            if (x >= x0 && x <= x1 && z >= z0 && z <= z1) { x = x1; continue; }
            if (there(x >> 4, z >> 4) == 0) continue;
            for (int y = 0; y < bhigh; y++) { int l = BL[place_of(x, y, z)]; if ((torch == 1 ? l & 15 : l >> 4) > 1) queue(x, y, z); }
        }
        spread(torch);
    }
}
static void rb_lit(int cx, int cz) { relight(cx * 16, cz * 16, cx * 16 + 15, cz * 16 + 15); }

/* ---- Digging and placing ---- */
static void rb_write(int x, int y, int z, int k) { if (y >= 0 && y < bhigh && there(x >> 4, z >> 4) == 1) BW[place_of(x, y, z)] = k; }
/* A number for the light in each of the nine towers round a place, which is another one once any of it changes. */
static void light_sums(int x, int z, int from) {
    for (int k = 0; k < 9; k++) BS[from + k] = 0;
    for (int c = z - 15; c <= z + 15; c++) for (int a = x - 15; a <= x + 15; a++) {
        if (there(a >> 4, c >> 4) == 0) continue;
        int k = from + ((c >> 4) - (z >> 4) + 1) * 3 + (a >> 4) - (x >> 4) + 1;
        num sum = 0;
        for (int y = 0; y < bhigh; y++) sum += BL[place_of(a, y, c)] * (y + 1.0);
        BS[k] += sum * (1 + (a & 15) * 0.37 + (c & 15) * 7.1);
    }
}
/* Works out the light round a changed block. rb_changed then says for each
 * of the nine towers round it whether it looks different now. */
static void rb_relight(int x, int z) {
    light_sums(x, z, 0);
    relight(x - 15, z - 15, x + 15, z + 15);
    light_sums(x, z, 9);
    for (int k = 0; k < 9; k++) BS[k] = BS[k] != BS[k + 9] ? 1 : 0;
    /* A block at the side of its tower is next to sides of the next one. */
    for (int c = (z - 1) >> 4; c <= (z + 1) >> 4; c++) for (int a = (x - 1) >> 4; a <= (x + 1) >> 4; a++) BS[(c - (z >> 4) + 1) * 3 + a - (x >> 4) + 1] = 1;
}
static int rb_changed(int k) { return (int)BS[k]; }

/* ---- What to draw: the sides of blocks that face something clear ---- */
static int hides(int k) { return k != AIR && BK[k * NK + KFORM] == CUBE && BK[k * NK + KCLEAR] == 0 ? 1 : 0; }
static int seen_at(int x, int y, int z) { return y < 0 ? BEDROCK : y >= bhigh ? AIR : BW[place_of(x, y, z)]; }
static int light_at(int x, int y, int z) { return y >= bhigh ? 240 : y < 0 ? 0 : BL[place_of(x, y, z)]; }
static void point(num x, num y, num z, num nx, num ny, num nz, num r, num g, num b, num glow, num look) {
    if (nv * 11 + 11 > room_v) { room_v = room_v * 2 + 44000; BV = more_room(BV, room_v); }
    int o = nv * 11;
    BV[o] = x; BV[o + 1] = y; BV[o + 2] = z; BV[o + 3] = nx; BV[o + 4] = ny; BV[o + 5] = nz; BV[o + 6] = r; BV[o + 7] = g; BV[o + 8] = b; BV[o + 9] = glow; BV[o + 10] = look;
    nv++;
}
static void four_of(int a, int b, int c, int d) {
    if (ni + 6 > room_i) { room_i = room_i * 2 + 12000; BI = more_room(BI, room_i); }
    BI[ni] = a; BI[ni + 1] = b; BI[ni + 2] = c; BI[ni + 3] = a; BI[ni + 4] = c; BI[ni + 5] = d;
    ni += 6;
}
/* One side of a block. Each corner is darker the more it's closed in. */
static void side(int x, int y, int z, int f, int k, num high, int x0, int z0) {
    int dx = f == 0 ? 1 : f == 1 ? -1 : 0, dy = f == 2 ? 1 : f == 3 ? -1 : 0, dz = f == 4 ? 1 : f == 5 ? -1 : 0;
    int ax = dx != 0 ? 0 : 1, ay = dx != 0 ? 1 : 0, by = dz != 0 ? 1 : 0, bz = dz != 0 ? 0 : 1; /* the two ways along it */
    int face_ = k * NK + (dy > 0 ? KTOP : dy < 0 ? KUNDER : KSIDE), from = nv;
    num look = BK[face_], r = BK[face_ + 1], g = BK[face_ + 2], b = BK[face_ + 3], own = BK[k * NK + KLIGHT] / 15.0;
    int nx = x + dx, ny = y + dy, nz = z + dz, mine = light_at(nx, ny, nz);
    for (int c = 0; c < 4; c++) {
        int u = c == 0 || c == 3 ? -1 : 1, v = c < 2 ? -1 : 1;
        int k1 = hides(seen_at(nx + ax * u, ny + ay * u, nz)), k2 = hides(seen_at(nx, ny + by * v, nz + bz * v)), k3 = k1 == 1 && k2 == 1 ? 1 : hides(seen_at(nx + ax * u, ny + ay * u + by * v, nz + bz * v));
        num sky = mine >> 4, torch = mine & 15, parts = 1;
        if (k1 == 0) { int l = light_at(nx + ax * u, ny + ay * u, nz); sky += l >> 4; torch += l & 15; parts++; }
        if (k2 == 0) { int l = light_at(nx, ny + by * v, nz + bz * v); sky += l >> 4; torch += l & 15; parts++; }
        if (k3 == 0) { int l = light_at(nx + ax * u, ny + ay * u + by * v, nz + bz * v); sky += l >> 4; torch += l & 15; parts++; }
        num open = 1 - (k1 + k2 + k3) * 0.19;
        FC[c] = open;
        num px = x + 0.5 + dx * 0.5 + ax * u * 0.5, py = y + 0.5 + dy * 0.5 + (ay * u + by * v) * 0.5, pz = z + 0.5 + dz * 0.5 + bz * v * 0.5;
        if (py > y + high) py = y + high;
        num t = torch / parts / 15 * (0.4 + 0.6 * open);
        point(px - x0 - 8, py, pz - z0 - 8, dx, dy, dz, r * open, g * open, b * open, own > t ? own : t, look + sky / parts / 15 * 0.9);
    }
    /* Cut the other way where that looks smoother. */
    if (FC[0] + FC[2] < FC[1] + FC[3]) four_of(from + 1, from + 2, from + 3, from); else four_of(from, from + 1, from + 2, from + 3);
}
/* Makes the corners of a tower, in BV and BI: 0 what's solid, 1 water, 2
 * what throws no shadow, 3 the walls of caves, which nobody sees from afar. Gives back how many points it has. */
static int rb_mesh(int cx, int cz, int which) {
    int x0 = cx * 16, z0 = cz * 16;
    nv = 0; ni = 0;
    for (int y = 0; y < bhigh; y++) for (int z = z0; z < z0 + 16; z++) for (int x = x0; x < x0 + 16; x++) {
        int k = BW[place_of(x, y, z)];
        if (k == AIR) continue;
        int o = k * NK, form = (int)BK[o + KFORM];
        if (form == LIQUID) {
            if (which == 1) {
                int over = seen_at(x, y + 1, z);
                if (over != k && hides(over) == 0) side(x, y, z, 2, k, 0.88, x0, z0);
            }
            continue;
        }
        if (which == 1 || (which != 2) != (form == CUBE && BK[o + KCLEAR] != 1)) continue;
        int l = light_at(x, y, z);
        num look = BK[o + KSIDE] + (l >> 4) / 15.0 * 0.9, r = BK[o + KSR], g = BK[o + KSG], b = BK[o + KSB], torch = (l & 15) / 15.0, ex = x - x0 - 8, ez = z - z0 - 8;
        if (form == PLANT) {
            num off = (chance(x, 51, z) - 0.5) * 0.3, tall = 0.75 + chance(x, 52, z) * 0.35, mx = ex + 0.5 + off, mz = ez + 0.5 - off;
            for (int s = 0; s < 2; s++) {
                num sz = s == 0 ? 0.45 : -0.45;
                int at = nv;
                point(mx - 0.45, y, mz - sz, 0, 1, 0, r, g, b, torch, look); point(mx + 0.45, y, mz + sz, 1, 1, 0, r, g, b, torch, look);
                point(mx + 0.45, y + tall, mz + sz, 1, 1, 1, r, g, b, torch, look); point(mx - 0.45, y + tall, mz - sz, 0, 1, 1, r, g, b, torch, look);
                four_of(at, at + 1, at + 2, at + 3);
            }
        } else if (form == POST) {
            /* A torch: thin, with its flame on top. */
            for (int f = 0; f < 5; f++) {
                num w = 0.065, h = 0.62;
                int at = nv;
                if (f == 4) { point(ex + 0.5 - w, y + h, ez + 0.5 - w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 + w, y + h, ez + 0.5 - w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 + w, y + h, ez + 0.5 + w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 - w, y + h, ez + 0.5 + w, 0, 1, 0, r, g, b, 1, look); }
                else {
                    num nx = f == 0 ? 1 : f == 1 ? -1 : 0, nz = f == 2 ? 1 : f == 3 ? -1 : 0;
                    point(ex + 0.5 + (nx - nz) * w, y, ez + 0.5 + (nz + nx) * w, nx, 0, nz, r, g, b, torch, look); point(ex + 0.5 + (nx + nz) * w, y, ez + 0.5 + (nz - nx) * w, nx, 0, nz, r, g, b, torch, look);
                    point(ex + 0.5 + (nx + nz) * w, y + h, ez + 0.5 + (nz - nx) * w, nx, 0, nz, r, g, b, torch, look); point(ex + 0.5 + (nx - nz) * w, y + h, ez + 0.5 + (nz + nx) * w, nx, 0, nz, r, g, b, torch, look);
                }
                four_of(at, at + 1, at + 2, at + 3);
            }
        } else for (int f = 0; f < 6; f++) {
            int nx = f == 0 ? x + 1 : f == 1 ? x - 1 : x, ny = f == 2 ? y + 1 : f == 3 ? y - 1 : y, nz = f == 4 ? z + 1 : f == 5 ? z - 1 : z, next_ = seen_at(nx, ny, nz);
            if (hides(next_) == 1 || (next_ == k && BK[o + KCLEAR] > 0) || (f == 3 && y == 0)) continue;
            if (which != 2 && (which == 3) != (light_at(nx, ny, nz) < 32)) continue;
            side(x, y, z, f, k, 1, x0, z0);
        }
    }
    /*js globalThis.rove_blocks = [BV, nv * 11, BI, ni];*/
    return nv;
}

/* ---- Bumping into them ---- */
/* The top of the column, and of what's in it no higher than y. */
static num rb_top(num x, num z) {
    int ix = FLOOR(x), iz = FLOOR(z);
    for (int y = bhigh - 1; y >= 0; y--) if (rb_solid(ix, y, iz) == 1) return y + 1;
    return 0;
}
static num rb_below(num x, num y, num z) {
    int ix = FLOOR(x), iz = FLOOR(z), iy = FLOOR(y + 0.0001) - 1;
    if (there(ix >> 4, iz >> 4) == 0) return y; /* nobody falls out of a world that isn't there yet */
    for (int k = iy < bhigh ? iy : bhigh - 1; k >= 0; k--) if (rb_solid(ix, k, iz) == 1) return k + 1;
    return -1e9;
}
/* How high the water stands that reaches this place, or -1000. */
static num rb_wet(num x, num y, num z) {
    int ix = FLOOR(x), iz = FLOOR(z), iy = FLOOR(y);
    if (there(ix >> 4, iz >> 4) == 0) return -1000;
    if (BK[rb_at(ix, iy, iz) * NK + KFORM] != LIQUID) return -1000;
    while (iy + 1 < bhigh && BK[rb_at(ix, iy + 1, iz) * NK + KFORM] == LIQUID) iy++;
    return iy + 0.88;
}
/* Is anything solid within r of this place? */
static int rb_near(num x, num y, num z, num r, num up) {
    for (int a = FLOOR(x - r); a <= FLOOR(x + r); a++) for (int b = FLOOR(y - up); b <= FLOOR(y + up); b++) for (int c = FLOOR(z - r); c <= FLOOR(z + r); c++) if (rb_solid(a, b, c) == 1) return 1;
    return 0;
}
/* The first block that's in the way from here: its place, and the place before it. */
static int rb_ray(num x, num y, num z, num dx, num dy, num dz, num far) {
    int ix = FLOOR(x), iy = FLOOR(y), iz = FLOOR(z), sx = dx > 0 ? 1 : -1, sy = dy > 0 ? 1 : -1, sz = dz > 0 ? 1 : -1;
    num gx = dx == 0 ? 1e9 : fabs(1 / dx), gy = dy == 0 ? 1e9 : fabs(1 / dy), gz = dz == 0 ? 1e9 : fabs(1 / dz), t = 0;
    num tx = dx == 0 ? 1e9 : (dx > 0 ? ix + 1 - x : x - ix) * gx, ty = dy == 0 ? 1e9 : (dy > 0 ? iy + 1 - y : y - iy) * gy, tz = dz == 0 ? 1e9 : (dz > 0 ? iz + 1 - z : z - iz) * gz;
    hit_[3] = ix; hit_[4] = iy; hit_[5] = iz;
    for (int i = 0; i < 400 && t <= far; i++) {
        int k = rb_at(ix, iy, iz);
        if (k != AIR && BK[k * NK + KFORM] != LIQUID) { hit_[0] = ix; hit_[1] = iy; hit_[2] = iz; hit_[6] = t; return k; }
        hit_[3] = ix; hit_[4] = iy; hit_[5] = iz;
        if (tx < ty && tx < tz) { ix += sx; t = tx; tx += gx; }
        else if (ty < tz) { iy += sy; t = ty; ty += gy; }
        else { iz += sz; t = tz; tz += gz; }
    }
    return 0;
}
/* The nearest block of a kind, no further than `far`. Its place is in rb_hit. */
static int rb_find(int k, int x, int y, int z, int far_) {
    int best = far_ * far_ + 1, found = 0;
    for (int c = -far_; c <= far_; c++) for (int a = -far_; a <= far_; a++) {
        int flat_ = a * a + c * c;
        if (flat_ >= best || there((x + a) >> 4, (z + c) >> 4) == 0) continue;
        for (int h = 0; h < bhigh; h++) {
            if (BW[place_of(x + a, h, z + c)] != k) continue;
            int gap = flat_ + (h - y) * (h - y);
            if (gap < best) { best = gap; found = 1; hit_[0] = x + a; hit_[1] = h; hit_[2] = z + c; }
        }
    }
    return found;
}
static int rb_hit(int k) { return (int)hit_[k]; }
#endif
