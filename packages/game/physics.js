// Made from physics.h by tools/physics.rv: change that one, not this.
const sqrt = Math.sqrt, fabs = Math.abs, sin = Math.sin, cos = Math.cos, exp = Math.exp, atan2 = Math.atan2, FLOOR = Math.floor, MOD = (x, n) => x % n, mul = Math.imul;
const more_room = (array, n) => { const big = new Float64Array(n); if (array) big.set(array); return big; };
const more_bytes = (n) => new Uint8Array(n);
const more_whole = (array, n) => { const big = new Int32Array(n); if (array) big.set(array); return big; };

const BWIDE = 256;
const BMASK = 255;
const BSLOTS = 256;
const BFAR = 1000000;
const AIR = 0;
const STONE = 1;
const DIRT = 2;
const GRASS = 3;
const SAND = 4;
const WATER = 5;
const LOG = 6;
const LEAVES = 7;
const PLANKS = 8;
const COBBLE = 9;
const GLASS = 10;
const BRICK = 11;
const SNOW = 12;
const COAL = 13;
const IRON = 14;
const GOLD = 15;
const DIAMOND = 16;
const CRYSTAL = 17;
const TORCH = 18;
const TALL_GRASS = 19;
const POPPY = 20;
const DANDELION = 21;
const BIRCH = 22;
const BIRCH_LEAVES = 23;
const NEEDLES = 24;
const BEDROCK = 25;
const CUBE = 0;
const PLANT = 1;
const POST = 2;
const LIQUID = 3;
const KFORM = 0;
const KCLEAR = 1;
const KLIGHT = 2;
const KDIM = 3;
const KSIDE = 4;
const KSR = 5;
const KSG = 6;
const KSB = 7;
const KTOP = 8;
const KTR = 9;
const KTG = 10;
const KTB = 11;
const KUNDER = 12;
const KUR = 13;
const KUG = 14;
const KUB = 15;
const NK = 16;

let BW = null, BL = null;
let Q = null;
const BT = new Float64Array(512), BK = new Float64Array(4096), BX_ = new Float64Array(24), BN_ = new Float64Array(325), BO_ = new Float64Array(325), hit_ = new Float64Array(8), FC = new Float64Array(8), BS = new Float64Array(18);
let BV = 0, BI = 0;
let bhigh = 0, bseed = 1, bsea = 0, bcaves = 1, btrees = 1, room_q = 0, room_v = 0, room_i = 0, nv = 0, ni = 0, bsize = 0, blit = 0;
let bhills = 14;

function slot_of(cx, cz) { return (cz & 15) * 16 + (cx & 15); }
function there(cx, cz) { return BT[slot_of(cx, cz) * 2] == cx && BT[slot_of(cx, cz) * 2 + 1] == cz ? 1 : 0; }
function place_of(x, y, z) { return (y * BWIDE + (z & BMASK)) * BWIDE + (x & BMASK); }
/* What's at a place, by whole numbers. Where no tower is yet, it's stone. */
function rb_at(x, y, z) {
    if (y < 0) return BEDROCK;
    if (y >= bhigh) return AIR;
    if (there(x >> 4, z >> 4) == 0) return STONE;
    return BW[place_of(x, y, z)];
}
function solid_kind(k) { return k != AIR && BK[k * NK + KFORM] == CUBE ? 1 : 0; }
function rb_solid(x, y, z) { return solid_kind(rb_at(x, y, z)); }
function rb_ready(cx, cz) { return there(cx, cz); }
function rb_light(x, y, z, torch) {
    if (y >= bhigh) return torch == 1 ? 0 : 15;
    if (y < 0) return 0;
    if (there(x >> 4, z >> 4) == 0) return torch == 1 ? 0 : 15;
    let l = BL[place_of(x, y, z)];
    return torch == 1 ? l & 15 : l >> 4;
}

function rb_kind(k, what, v) { BK[k * NK + what] = v; }
function rb_start(high, seed, sea, hills, caves, trees, size) {
    if (bhigh != high) { BW = more_bytes(BWIDE * BWIDE * high); BL = more_bytes(BWIDE * BWIDE * high); }
    bhigh = high; bseed = seed; bsea = sea; bhills = hills; bcaves = caves; btrees = trees; bsize = size;
    for (let i = 0; i < 512; i++) BT[i] = BFAR;
}

/* ---- Hills, caves and trees, from nothing but a place and the seed ---- */
function chance(x, y, z) {
    let h = mul(x, 374761393) ^ mul(y, 668265263) ^ mul(z, 1274126177) ^ mul(bseed, 1103515245);
    h = mul(h ^ ((h >> 15) & 131071), 2246822519);
    h = mul(h ^ ((h >> 13) & 524287), 3266489917);
    return ((h ^ ((h >> 16) & 65535)) & 16777215) / 16777216.0;
}
function soft(t) { return t * t * (3 - 2 * t); }
function hilly(x, z, k) {
    let ix = FLOOR(x), iz = FLOOR(z);
    let u = soft(x - ix), v = soft(z - iz), a = chance(ix, k, iz), b = chance(ix + 1, k, iz), c = chance(ix, k, iz + 1), d = chance(ix + 1, k, iz + 1);
    return (a + (b - a) * u) * (1 - v) + (c + (d - c) * u) * v;
}
function hollow(x, y, z, k) {
    let iy = FLOOR(y);
    let v = soft(y - iy);
    return hilly(x, z, k + iy) * (1 - v) + hilly(x, z, k + iy + 1) * v;
}
/* How high the hills are in this column. */
function hill(x, z) {
    let h = hilly(x / 71.0, z / 71.0, 1) * 0.55 + hilly(x / 31.0, z / 31.0, 2) * 0.28 + hilly(x / 13.0, z / 13.0, 3) * 0.12 + hilly(x / 5.0, z / 5.0, 4) * 0.05;
    let m = (hilly(x / 150.0 + 7.3, z / 150.0 + 2.1, 5) - 0.5) * 4, r = 1 - fabs(hilly(x / 46.0, z / 46.0, 6) * 2 - 1);
    m = m < 0 ? 0 : m > 1 ? 1 : soft(m);
    /* Where the game begins it's dry and gentle. */
    let from = sqrt(x * 1.0 * x + z * 1.0 * z) / 40, near_ = from > 1 ? 0 : 1 - soft(from);
    let up = (h - 0.4) * 2.4 * bhills * (1 - m * 0.3) + m * r * r * bhills * 1.9 + 2.5;
    up = up * (1 - near_) + (3.2 + (h - 0.4) * 6) * near_;
    let y = FLOOR(bsea + up);
    return y < 3 ? 3 : y > bhigh - 12 ? bhigh - 12 : y;
}
function tunnel_a(x, y, z) { return hollow(x / 21.0, y / 15.0, z / 21.0, 100); }
function tunnel_b(x, y, z) { return hollow(x / 25.0 + 40.5, y / 17.0, z / 25.0 + 11.5, 200); }
function is_hollow(a, b, y, top) {
    if (y < 2 || (top < bsea + 4 && y > top - 6)) return 0;
    let deep = (top - y) / 30.0, wide = 0.05 + (deep > 1 ? 1 : deep) * 0.035;
    if (fabs(a - 0.5) < wide && fabs(b - 0.5) < wide * 1.25) return 1;
    return top - y > 14 && a > 0.72 ? 1 : 0; /* a hall, deep down */
}
function put_in(cx, cz, x, y, z, k, over) {
    if (x >> 4 != cx || z >> 4 != cz || y < 1 || y >= bhigh) return;
    let at = place_of(x, y, z), was = BW[at];
    if (was == AIR || (was >= TALL_GRASS && was <= DANDELION) || (over == 1 && was != BEDROCK)) BW[at] = k;
}
function snow_line(x, z) { return FLOOR(bsea + bhills * 1.55 + chance(x, 9, z) * 3); }
function plant_tree(cx, cz, x, z) {
    let y = hill(x, z);
    if (y <= bsea + 1 || y >= snow_line(x, z) + 3) return;
    if (bcaves == 1 && is_hollow(tunnel_a(x, y, z), tunnel_b(x, y, z), y, y) == 1) return;
    let pick = chance(x, 21, z);
    let pine = y > bsea + bhills * 0.9 ? 1 : hilly(x / 60.0, z / 60.0, 11) > 0.62 ? 1 : 0, tall = 4 + FLOOR(pick * 3), trunk = LOG, leaf = LEAVES;
    if (pine == 1) {
        tall += 3; leaf = NEEDLES;
        for (let k = 2; k <= tall + 1; k++) {
            let r = k > tall ? 0 : (tall - k) % 2 == 0 ? 1 : 2;
            if (k > tall - 2 && r > 1) r = 1;
            for (let a = -r; a <= r; a++) for (let b = -r; b <= r; b++) if (r == 0 || (a < 0 ? -a : a) + (b < 0 ? -b : b) < r * 2) put_in(cx, cz, x + a, y + k, z + b, leaf, 0);
        }
    } else {
        if (pick > 0.62) { trunk = BIRCH; leaf = BIRCH_LEAVES; }
        for (let k = tall - 2; k <= tall + 1; k++) {
            let r = k >= tall ? 1 : 2;
            for (let a = -r; a <= r; a++) for (let b = -r; b <= r; b++) {
                if ((a == r || a == -r) && (b == r || b == -r) && (k == tall + 1 || chance(x + a, k, z + b) < 0.5)) continue;
                put_in(cx, cz, x + a, y + k, z + b, leaf, 0);
            }
        }
    }
    for (let k = 1; k < tall; k++) put_in(cx, cz, x, y + k, z, trunk, 1);
    for (let k = 1; k < tall; k++) if (x >> 4 == cx && z >> 4 == cz && y + k < bhigh) BW[place_of(x, y + k, z)] = trunk;
    put_in(cx, cz, x, y, z, DIRT, 1);
}
/* Clears the place for a tower, and with `wild` grows the hills in it. */
function rb_grow(cx, cz, wild) {
    let s = slot_of(cx, cz), x0 = cx * 16, z0 = cz * 16, rows = FLOOR((bhigh + 3) / 4) + 1;
    BT[s * 2] = cx; BT[s * 2 + 1] = cz;
    for (let y = 0; y < bhigh; y++) for (let z = z0; z < z0 + 16; z++) {
        let at = place_of(x0, y, z);
        for (let i = 0; i < 16; i++) { BW[at + i] = y == 0 && wild == 1 ? BEDROCK : AIR; BL[at + i] = 0; }
    }
    if (wild == 0) return;
    if (bsize > 0 && (x0 + 16 <= -bsize / 2 || x0 >= bsize / 2 || z0 + 16 <= -bsize / 2 || z0 >= bsize / 2)) {
        for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) BW[place_of(x, 0, z)] = AIR;
        return;
    }
    /* Caves are worked out at every fourth place, and between those smoothly. */
    if (rows > 13) rows = 13;
    let up = (bhigh + 3.0) / (rows - 1);
    if (up < 4) up = 4;
    if (bcaves == 1) for (let j = 0; j < rows; j++) for (let b = 0; b < 5; b++) for (let a = 0; a < 5; a++) {
        BN_[(j * 5 + b) * 5 + a] = tunnel_a(x0 + a * 4, j * up, z0 + b * 4);
        BO_[(j * 5 + b) * 5 + a] = tunnel_b(x0 + a * 4, j * up, z0 + b * 4);
    }
    for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) {
        let top = hill(x, z), snowy = top >= snow_line(x, z) ? 1 : 0, beach = top <= bsea + 1 ? 1 : 0, deep_dirt = 2 + FLOOR(chance(x, 12, z) * 2), bare = top > bsea + bhills * 1.25 ? 1 : 0;
        let ga = (x - x0) >> 2, gb = (z - z0) >> 2;
        let fa = ((x - x0) & 3) / 4.0, fb = ((z - z0) & 3) / 4.0;
        for (let y = 1; y <= top || y <= bsea; y++) {
            let at = place_of(x, y, z);
            if (y > top) { BW[at] = WATER; continue; }
            if (bcaves == 1) {
                let gj = FLOOR(y / up), o = (gj * 5 + gb) * 5 + ga;
                let fj = y / up - gj, a = 0, b = 0;
                for (let c = 0; c < 8; c++) {
                    let w = ((c & 1) == 1 ? fa : 1 - fa) * ((c & 2) == 2 ? fb : 1 - fb) * ((c & 4) == 4 ? fj : 1 - fj);
                    let q = o + (c & 1) + ((c & 2) == 2 ? 5 : 0) + ((c & 4) == 4 ? 25 : 0);
                    a += BN_[q] * w; b += BO_[q] * w;
                }
                if (is_hollow(a, b, y, top) == 1) {
                    /* Crystals grow on the floor of deep caves. */
                    if (y < bsea && y > 2 && top - y > 9 && BW[at - BWIDE * BWIDE] != AIR && BW[at - BWIDE * BWIDE] != CRYSTAL && chance(x, y + 300, z) < 0.02) BW[at] = CRYSTAL;
                    continue;
                }
            }
            let k = STONE;
            if (y == top) k = beach == 1 ? SAND : snowy == 1 ? SNOW : bare == 1 && chance(x, 15, z) < 0.5 ? STONE : GRASS;
            else if (y > top - deep_dirt) k = beach == 1 ? SAND : bare == 1 ? STONE : DIRT;
            else {
                let seam = chance(x >> 1, (y >> 1) + 500, z >> 1);
                if (seam < 0.034 && chance(x, y + 700, z) > 0.25) k = seam < 0.003 && y < bsea * 0.6 ? DIAMOND : seam < 0.009 && y < bsea ? GOLD : seam < 0.019 ? IRON : COAL;
            }
            BW[at] = k;
        }
        if (top > bsea && top + 1 < bhigh && BW[place_of(x, top, z)] == GRASS) {
            let c = chance(x, 31, z), lush = hilly(x / 17.0, z / 17.0, 12);
            if (c < lush * lush * 0.26) BW[place_of(x, top + 1, z)] = c < 0.004 ? POPPY : c < 0.009 ? DANDELION : TALL_GRASS;
        }
    }
    if (btrees == 0) return;
    /* At most one tree in each square of five. Those next door reach in. */
    for (let b = FLOOR((z0 - 3) / 5.0); b * 5 <= z0 + 18; b++) for (let a = FLOOR((x0 - 3) / 5.0); a * 5 <= x0 + 18; a++) {
        let x = a * 5 + FLOOR(chance(a, 41, b) * 4), z = b * 5 + FLOOR(chance(a, 42, b) * 4);
        if (x * x + z * z < 30) continue;
        let wood = hilly(x / 48.0, z / 48.0, 13);
        if (chance(a, 43, b) < (wood > 0.5 ? 0.62 : 0.07)) plant_tree(cx, cz, x, z);
    }
}

/* ---- Light: it loses one of its fifteen steps with each block ---- */
function queue(x, y, z) {
    if (blit * 3 + 3 > room_q) { room_q = room_q * 2 + 30000; Q = more_whole(Q, room_q); }
    Q[blit * 3] = x; Q[blit * 3 + 1] = y; Q[blit * 3 + 2] = z;
    blit++;
}
/* Lets light go on from every place in the queue. */
function spread(torch) {
    for (let i = 0; i < blit; i++) {
        let x = Q[i * 3], y = Q[i * 3 + 1], z = Q[i * 3 + 2], l = BL[place_of(x, y, z)];
        let mine = torch == 1 ? l & 15 : l >> 4;
        if (mine < 2) continue;
        for (let f = 0; f < 6; f++) {
            let nx = f == 0 ? x + 1 : f == 1 ? x - 1 : x, ny = f == 2 ? y + 1 : f == 3 ? y - 1 : y, nz = f == 4 ? z + 1 : f == 5 ? z - 1 : z;
            if (ny < 0 || ny >= bhigh) continue;
            if ((nx >> 4 != x >> 4 || nz >> 4 != z >> 4) && there(nx >> 4, nz >> 4) == 0) continue;
            let at = place_of(nx, ny, nz), less = BK[BW[at] * NK + KDIM];
            if (less >= 15) continue;
            let next_ = mine - less, old = BL[at], has = torch == 1 ? old & 15 : old >> 4;
            if (next_ <= has) continue;
            BL[at] = torch == 1 ? (old & 240) | next_ : (old & 15) | (next_ << 4);
            queue(nx, ny, nz);
        }
    }
}
/* Works out the light in these columns anew. What's round them stays. */
function relight(x0, z0, x1, z1) {
    for (let torch = 0; torch < 2; torch++) {
        blit = 0;
        for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) {
            if (there(x >> 4, z >> 4) == 0) continue;
            let l = 15;
            for (let y = bhigh - 1; y >= 0; y--) {
                let at = place_of(x, y, z), k = BW[at];
                if (torch == 1) {
                    let own = BK[k * NK + KLIGHT];
                    BL[at] = (BL[at] & 240) | own;
                    if (own > 1) queue(x, y, z);
                    continue;
                }
                let less = BK[k * NK + KDIM];
                if (less >= 15) l = 0; else if (less > 1) l = l > less ? l - less : 0;
                BL[at] = (BL[at] & 15) | (l << 4);
            }
        }
        /* Light goes sideways only from where a column beside it is darker. */
        if (torch == 0) for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) {
            if (there(x >> 4, z >> 4) == 0) continue;
            for (let y = bhigh - 1; y >= 0; y--) {
                let l = BL[place_of(x, y, z)] >> 4;
                if (l < 2) { if (l == 0 && BK[BW[place_of(x, y, z)] * NK + KDIM] >= 15) break; continue; }
                if ((x < x1 && BL[place_of(x + 1, y, z)] >> 4 < l - 1) || (x > x0 && BL[place_of(x - 1, y, z)] >> 4 < l - 1) || (z < z1 && BL[place_of(x, y, z + 1)] >> 4 < l - 1) || (z > z0 && BL[place_of(x, y, z - 1)] >> 4 < l - 1)
                    || x == x0 || x == x1 || z == z0 || z == z1 || (y > 0 && BL[place_of(x, y - 1, z)] >> 4 < l - 1)) queue(x, y, z);
            }
        }
        /* And in from the edge. */
        for (let z = z0 - 1; z <= z1 + 1; z++) for (let x = x0 - 1; x <= x1 + 1; x++) {
            if (x >= x0 && x <= x1 && z >= z0 && z <= z1) { x = x1; continue; }
            if (there(x >> 4, z >> 4) == 0) continue;
            for (let y = 0; y < bhigh; y++) { let l = BL[place_of(x, y, z)]; if ((torch == 1 ? l & 15 : l >> 4) > 1) queue(x, y, z); }
        }
        spread(torch);
    }
}
function rb_lit(cx, cz) { relight(cx * 16, cz * 16, cx * 16 + 15, cz * 16 + 15); }

/* ---- Digging and placing ---- */
function rb_write(x, y, z, k) { if (y >= 0 && y < bhigh && there(x >> 4, z >> 4) == 1) BW[place_of(x, y, z)] = k; }
/* A number for the light in each of the nine towers round a place, which is another one once any of it changes. */
function light_sums(x, z, from) {
    for (let k = 0; k < 9; k++) BS[from + k] = 0;
    for (let c = z - 15; c <= z + 15; c++) for (let a = x - 15; a <= x + 15; a++) {
        if (there(a >> 4, c >> 4) == 0) continue;
        let k = from + ((c >> 4) - (z >> 4) + 1) * 3 + (a >> 4) - (x >> 4) + 1;
        let sum = 0;
        for (let y = 0; y < bhigh; y++) sum += BL[place_of(a, y, c)] * (y + 1.0);
        BS[k] += sum * (1 + (a & 15) * 0.37 + (c & 15) * 7.1);
    }
}
/* Works out the light round a changed block. rb_changed then says for each
 * of the nine towers round it whether it looks different now. */
function rb_relight(x, z) {
    light_sums(x, z, 0);
    relight(x - 15, z - 15, x + 15, z + 15);
    light_sums(x, z, 9);
    for (let k = 0; k < 9; k++) BS[k] = BS[k] != BS[k + 9] ? 1 : 0;
    /* A block at the side of its tower is next to sides of the next one. */
    for (let c = (z - 1) >> 4; c <= (z + 1) >> 4; c++) for (let a = (x - 1) >> 4; a <= (x + 1) >> 4; a++) BS[(c - (z >> 4) + 1) * 3 + a - (x >> 4) + 1] = 1;
}
function rb_changed(k) { return BS[k]; }

/* ---- What to draw: the sides of blocks that face something clear ---- */
function hides(k) { return k != AIR && BK[k * NK + KFORM] == CUBE && BK[k * NK + KCLEAR] == 0 ? 1 : 0; }
function seen_at(x, y, z) { return y < 0 ? BEDROCK : y >= bhigh ? AIR : BW[place_of(x, y, z)]; }
function light_at(x, y, z) { return y >= bhigh ? 240 : y < 0 ? 0 : BL[place_of(x, y, z)]; }
function point(x, y, z, nx, ny, nz, r, g, b, glow, look) {
    if (nv * 11 + 11 > room_v) { room_v = room_v * 2 + 44000; BV = more_room(BV, room_v); }
    let o = nv * 11;
    BV[o] = x; BV[o + 1] = y; BV[o + 2] = z; BV[o + 3] = nx; BV[o + 4] = ny; BV[o + 5] = nz; BV[o + 6] = r; BV[o + 7] = g; BV[o + 8] = b; BV[o + 9] = glow; BV[o + 10] = look;
    nv++;
}
function four_of(a, b, c, d) {
    if (ni + 6 > room_i) { room_i = room_i * 2 + 12000; BI = more_room(BI, room_i); }
    BI[ni] = a; BI[ni + 1] = b; BI[ni + 2] = c; BI[ni + 3] = a; BI[ni + 4] = c; BI[ni + 5] = d;
    ni += 6;
}
/* One side of a block. Each corner is darker the more it's closed in. */
function side(x, y, z, f, k, high, x0, z0) {
    let dx = f == 0 ? 1 : f == 1 ? -1 : 0, dy = f == 2 ? 1 : f == 3 ? -1 : 0, dz = f == 4 ? 1 : f == 5 ? -1 : 0;
    let ax = dx != 0 ? 0 : 1, ay = dx != 0 ? 1 : 0, by = dz != 0 ? 1 : 0, bz = dz != 0 ? 0 : 1; /* the two ways along it */
    let face_ = k * NK + (dy > 0 ? KTOP : dy < 0 ? KUNDER : KSIDE), from = nv;
    let look = BK[face_], r = BK[face_ + 1], g = BK[face_ + 2], b = BK[face_ + 3], own = BK[k * NK + KLIGHT] / 15.0;
    let nx = x + dx, ny = y + dy, nz = z + dz, mine = light_at(nx, ny, nz);
    for (let c = 0; c < 4; c++) {
        let u = c == 0 || c == 3 ? -1 : 1, v = c < 2 ? -1 : 1;
        let k1 = hides(seen_at(nx + ax * u, ny + ay * u, nz)), k2 = hides(seen_at(nx, ny + by * v, nz + bz * v)), k3 = k1 == 1 && k2 == 1 ? 1 : hides(seen_at(nx + ax * u, ny + ay * u + by * v, nz + bz * v));
        let sky = mine >> 4, torch = mine & 15, parts = 1;
        if (k1 == 0) { let l = light_at(nx + ax * u, ny + ay * u, nz); sky += l >> 4; torch += l & 15; parts++; }
        if (k2 == 0) { let l = light_at(nx, ny + by * v, nz + bz * v); sky += l >> 4; torch += l & 15; parts++; }
        if (k3 == 0) { let l = light_at(nx + ax * u, ny + ay * u + by * v, nz + bz * v); sky += l >> 4; torch += l & 15; parts++; }
        let open = 1 - (k1 + k2 + k3) * 0.19;
        FC[c] = open;
        let px = x + 0.5 + dx * 0.5 + ax * u * 0.5, py = y + 0.5 + dy * 0.5 + (ay * u + by * v) * 0.5, pz = z + 0.5 + dz * 0.5 + bz * v * 0.5;
        if (py > y + high) py = y + high;
        let t = torch / parts / 15 * (0.4 + 0.6 * open);
        point(px - x0 - 8, py, pz - z0 - 8, dx, dy, dz, r * open, g * open, b * open, own > t ? own : t, look + sky / parts / 15 * 0.9);
    }
    /* Cut the other way where that looks smoother. */
    if (FC[0] + FC[2] < FC[1] + FC[3]) four_of(from + 1, from + 2, from + 3, from); else four_of(from, from + 1, from + 2, from + 3);
}
/* Makes the corners of a tower, in BV and BI: 0 what's solid, 1 water, 2
 * what throws no shadow, 3 the walls of caves, which nobody sees from afar. Gives back how many points it has. */
function rb_mesh(cx, cz, which) {
    let x0 = cx * 16, z0 = cz * 16;
    nv = 0; ni = 0;
    for (let y = 0; y < bhigh; y++) for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) {
        let k = BW[place_of(x, y, z)];
        if (k == AIR) continue;
        let o = k * NK, form = BK[o + KFORM];
        if (form == LIQUID) {
            if (which == 1) {
                let over = seen_at(x, y + 1, z);
                if (over != k && hides(over) == 0) side(x, y, z, 2, k, 0.88, x0, z0);
            }
            continue;
        }
        if (which == 1 || (which != 2) != (form == CUBE && BK[o + KCLEAR] != 1)) continue;
        let l = light_at(x, y, z);
        let look = BK[o + KSIDE] + (l >> 4) / 15.0 * 0.9, r = BK[o + KSR], g = BK[o + KSG], b = BK[o + KSB], torch = (l & 15) / 15.0, ex = x - x0 - 8, ez = z - z0 - 8;
        if (form == PLANT) {
            let off = (chance(x, 51, z) - 0.5) * 0.3, tall = 0.75 + chance(x, 52, z) * 0.35, mx = ex + 0.5 + off, mz = ez + 0.5 - off;
            for (let s = 0; s < 2; s++) {
                let sz = s == 0 ? 0.45 : -0.45;
                let at = nv;
                point(mx - 0.45, y, mz - sz, 0, 1, 0, r, g, b, torch, look); point(mx + 0.45, y, mz + sz, 1, 1, 0, r, g, b, torch, look);
                point(mx + 0.45, y + tall, mz + sz, 1, 1, 1, r, g, b, torch, look); point(mx - 0.45, y + tall, mz - sz, 0, 1, 1, r, g, b, torch, look);
                four_of(at, at + 1, at + 2, at + 3);
            }
        } else if (form == POST) {
            /* A torch: thin, with its flame on top. */
            for (let f = 0; f < 5; f++) {
                let w = 0.065, h = 0.62;
                let at = nv;
                if (f == 4) { point(ex + 0.5 - w, y + h, ez + 0.5 - w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 + w, y + h, ez + 0.5 - w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 + w, y + h, ez + 0.5 + w, 0, 1, 0, r, g, b, 1, look); point(ex + 0.5 - w, y + h, ez + 0.5 + w, 0, 1, 0, r, g, b, 1, look); }
                else {
                    let nx = f == 0 ? 1 : f == 1 ? -1 : 0, nz = f == 2 ? 1 : f == 3 ? -1 : 0;
                    point(ex + 0.5 + (nx - nz) * w, y, ez + 0.5 + (nz + nx) * w, nx, 0, nz, r, g, b, torch, look); point(ex + 0.5 + (nx + nz) * w, y, ez + 0.5 + (nz - nx) * w, nx, 0, nz, r, g, b, torch, look);
                    point(ex + 0.5 + (nx + nz) * w, y + h, ez + 0.5 + (nz - nx) * w, nx, 0, nz, r, g, b, torch, look); point(ex + 0.5 + (nx - nz) * w, y + h, ez + 0.5 + (nz + nx) * w, nx, 0, nz, r, g, b, torch, look);
                }
                four_of(at, at + 1, at + 2, at + 3);
            }
        } else for (let f = 0; f < 6; f++) {
            let nx = f == 0 ? x + 1 : f == 1 ? x - 1 : x, ny = f == 2 ? y + 1 : f == 3 ? y - 1 : y, nz = f == 4 ? z + 1 : f == 5 ? z - 1 : z, next_ = seen_at(nx, ny, nz);
            if (hides(next_) == 1 || (next_ == k && BK[o + KCLEAR] > 0) || (f == 3 && y == 0)) continue;
            if (which != 2 && (which == 3) != (light_at(nx, ny, nz) < 32)) continue;
            side(x, y, z, f, k, 1, x0, z0);
        }
    }
globalThis.rove_blocks = [BV, nv * 11, BI, ni];
    return nv;
}

/* ---- Bumping into them ---- */
/* The top of the column, and of what's in it no higher than y. */
function rb_top(x, z) {
    let ix = FLOOR(x), iz = FLOOR(z);
    for (let y = bhigh - 1; y >= 0; y--) if (rb_solid(ix, y, iz) == 1) return y + 1;
    return 0;
}
function rb_below(x, y, z) {
    let ix = FLOOR(x), iz = FLOOR(z), iy = FLOOR(y + 0.0001) - 1;
    if (there(ix >> 4, iz >> 4) == 0) return y; /* nobody falls out of a world that isn't there yet */
    for (let k = iy < bhigh ? iy : bhigh - 1; k >= 0; k--) if (rb_solid(ix, k, iz) == 1) return k + 1;
    return -1e9;
}
/* How high the water stands that reaches this place, or -1000. */
function rb_wet(x, y, z) {
    let ix = FLOOR(x), iz = FLOOR(z), iy = FLOOR(y);
    if (there(ix >> 4, iz >> 4) == 0) return -1000;
    if (BK[rb_at(ix, iy, iz) * NK + KFORM] != LIQUID) return -1000;
    while (iy + 1 < bhigh && BK[rb_at(ix, iy + 1, iz) * NK + KFORM] == LIQUID) iy++;
    return iy + 0.88;
}
/* Is anything solid within r of this place? */
function rb_near(x, y, z, r, up) {
    for (let a = FLOOR(x - r); a <= FLOOR(x + r); a++) for (let b = FLOOR(y - up); b <= FLOOR(y + up); b++) for (let c = FLOOR(z - r); c <= FLOOR(z + r); c++) if (rb_solid(a, b, c) == 1) return 1;
    return 0;
}
/* The first block that's in the way from here: its place, and the place before it. */
function rb_ray(x, y, z, dx, dy, dz, far) {
    let ix = FLOOR(x), iy = FLOOR(y), iz = FLOOR(z), sx = dx > 0 ? 1 : -1, sy = dy > 0 ? 1 : -1, sz = dz > 0 ? 1 : -1;
    let gx = dx == 0 ? 1e9 : fabs(1 / dx), gy = dy == 0 ? 1e9 : fabs(1 / dy), gz = dz == 0 ? 1e9 : fabs(1 / dz), t = 0;
    let tx = dx == 0 ? 1e9 : (dx > 0 ? ix + 1 - x : x - ix) * gx, ty = dy == 0 ? 1e9 : (dy > 0 ? iy + 1 - y : y - iy) * gy, tz = dz == 0 ? 1e9 : (dz > 0 ? iz + 1 - z : z - iz) * gz;
    hit_[3] = ix; hit_[4] = iy; hit_[5] = iz;
    for (let i = 0; i < 400 && t <= far; i++) {
        let k = rb_at(ix, iy, iz);
        if (k != AIR && BK[k * NK + KFORM] != LIQUID) { hit_[0] = ix; hit_[1] = iy; hit_[2] = iz; hit_[6] = t; return k; }
        hit_[3] = ix; hit_[4] = iy; hit_[5] = iz;
        if (tx < ty && tx < tz) { ix += sx; t = tx; tx += gx; }
        else if (ty < tz) { iy += sy; t = ty; ty += gy; }
        else { iz += sz; t = tz; tz += gz; }
    }
    return 0;
}
/* The nearest block of a kind, no further than `far`. Its place is in rb_hit. */
function rb_find(k, x, y, z, far_) {
    let best = far_ * far_ + 1, found = 0;
    for (let c = -far_; c <= far_; c++) for (let a = -far_; a <= far_; a++) {
        let flat_ = a * a + c * c;
        if (flat_ >= best || there((x + a) >> 4, (z + c) >> 4) == 0) continue;
        for (let h = 0; h < bhigh; h++) {
            if (BW[place_of(x + a, h, z + c)] != k) continue;
            let gap = flat_ + (h - y) * (h - y);
            if (gap < best) { best = gap; found = 1; hit_[0] = x + a; hit_[1] = h; hit_[2] = z + c; }
        }
    }
    return found;
}
function rb_hit(k) { return hit_[k]; }


/* ---- What's kept for each body, touch, car and rope ---- */
const PX = 0;
const PY = 1;
const PZ = 2;
const QX = 3;
const QY = 4;
const QZ = 5;
const QW = 6;
const VX = 7;
const VY = 8;
const VZ = 9;
const WX = 10;
const WY = 11;
const WZ = 12;
const LIGHT = 13;
const LA = 14;
const LB = 15;
const LC = 16;
const HW = 17;
const HH = 18;
const HD = 19;
const BALL = 20;
const REACH = 21;
const BOUNCE = 22;
const RUB = 23;
const WEIGHT = 24;
const STILL = 25;
const ASLEEP = 26;
const BUMP = 27;
const WET = 28;
const PUSH = 29;
const R00 = 30;
const R01 = 31;
const R02 = 32;
const R10 = 33;
const R11 = 34;
const R12 = 35;
const R20 = 36;
const R21 = 37;
const R22 = 38;
const I00 = 39;
const I01 = 40;
const I02 = 41;
const I11 = 42;
const I12 = 43;
const I22 = 44;
const GX = 45;
const GY = 46;
const GZ = 47;
const TX = 48;
const TY = 49;
const TZ = 50;
const KIND = 51;
const CAR = 52;
const HITX = 53;
const HITZ = 54;
const HITV = 55;
const HELD = 56;
const JOINED = 57;
const GROUP = 58;
const NB = 59;
const NOTHING = 0;
const SOLID = 1;
const WALKER = 2;
const KEY = 0;
const TA = 1;
const TB = 2;
const NX = 3;
const NY = 4;
const NZ = 5;
const GAP = 6;
const AX = 7;
const AY = 8;
const AZ = 9;
const BX = 10;
const BY = 11;
const BZ = 12;
const SX = 13;
const SY = 14;
const SZ = 15;
const UX = 16;
const UY = 17;
const UZ = 18;
const A1 = 19;
const A2 = 20;
const A3 = 21;
const A4 = 22;
const A5 = 23;
const A6 = 24;
const A7 = 25;
const A8 = 26;
const A9 = 27;
const B1 = 28;
const B2 = 29;
const B3 = 30;
const B4 = 31;
const B5 = 32;
const B6 = 33;
const B7 = 34;
const B8 = 35;
const B9 = 36;
const C1 = 37;
const C2 = 38;
const C3 = 39;
const C4 = 40;
const C5 = 41;
const C6 = 42;
const C7 = 43;
const C8 = 44;
const C9 = 45;
const D1 = 46;
const D2 = 47;
const D3 = 48;
const D4 = 49;
const D5 = 50;
const D6 = 51;
const D7 = 52;
const D8 = 53;
const D9 = 54;
const NM = 55;
const SM = 56;
const UM = 57;
const JN = 58;
const JS = 59;
const JU = 60;
const CLOSING = 61;
const GRIP = 62;
const SPRINGY = 63;
const MOST = 64;
const NT = 65;
const BODY = 0;
const GAS = 1;
const WHEEL = 2;
const BRAKING = 3;
const DRIVEN = 4;
const TOP = 5;
const POWER = 6;
const HOLD = 7;
const BETWEEN = 8;
const AHEAD = 9;
const ASIDE = 10;
const DOWN = 11;
const OVER = 12;
const FLOOD = 13;
const SPOTS = 14;
const DIPS = 26;
const NC = 30;
const LK = 0;
const L1 = 1;
const L2 = 2;
const LP = 3;
const LQ = 6;
const LX = 9;
const LY = 12;
const LU = 15;
const LV = 18;
const LLOW = 21;
const LHIGH = 22;
const LMOTOR = 23;
const LPOWER = 24;
const LBREAK = 25;
const LSTIFF = 26;
const LDAMP = 27;
const LLONG = 28;
const LI = 29;
const LFORCE = 38;
const LANGLE = 39;
const NJ = 40;
const GONE = 0;
const BALL_JOINT = 1;
const HINGE = 2;
const FIXED = 3;
const SLIDE = 4;
const SPRING = 5;
const RA = 0;
const RB = 1;
const OX = 2;
const OY = 3;
const OZ = 4;
const EX = 5;
const EY = 6;
const EZ = 7;
const LONG = 8;
const NR = 9;
const HASH = 16384;
const STEPS = 4;

let B = 0, T = 0, LAST = 0, K = 0, R = 0, W = 0, G = 0, H = 0, LH = 0, Z = 0;
let nb = 1, room_b = 0, nt = 0, nl = 0, room_t = 0, nk = 0, room_k = 0, nr = 0, room_r = 0, nw = 0, room_w = 0, ng = 0, room_g = 0;
let J = 0;
let nj = 0, room_j = 0;
let cells = 0;
let land_size = 0, land_gap = 1, sea_y = -1000, edge_ = 1e9, PULL = 14, SAG = 0.13;
let back_rate = 0, back_share = 1, back_less = 0;
const V_ = new Float64Array(48);
const F = new Float64Array(15), E = new Float64Array(15), M = new Float64Array(9), MA = new Float64Array(9), P2 = new Float64Array(64), Q2 = new Float64Array(64), P3 = new Float64Array(3), Q3 = new Float64Array(3); 

function clamp_(v, low, high) { return v < low ? low : v > high ? high : v; }

/* ---- The world: ground, walls, sea ---- */
function rp_land(n, size, gap, half) {
    LH = more_room(LH, n * n);
    cells = n; land_size = size; land_gap = gap; edge_ = half;
}
function rp_height(i, y) { LH[i] = y; }
function rp_sea(y) { sea_y = y; }
function ground(x, z) {
    if (bhigh > 0) return rb_top(x, z);
    if (cells == 0) return 0;
    let fx = clamp_((x + land_size / 2) / land_gap, 0, cells - 1.001), fz = clamp_((z + land_size / 2) / land_gap, 0, cells - 1.001);
    let ix = FLOOR(fx), iz = FLOOR(fz);
    fx -= ix; fz -= iz;
    let a = LH[iz * cells + ix], b = LH[iz * cells + ix + 1], c = LH[(iz + 1) * cells + ix], d = LH[(iz + 1) * cells + ix + 1];
    /* The two triangles the ground is drawn with. */
    if (fx > fz) return a + (b - a) * fx + (d - b) * fz;
    return a + (c - a) * fz + (d - c) * fx;
}

/* A wall: middle x and z, half its width and depth, sine and cosine of its
 * turn, its bottom and top, and how much it rises per metre along its own z
 * (a ramp). Kept by the 8 metre squares it's near. */
const NW = 24;
function square(x, z) { return ((FLOOR(x / 8) * 31 + FLOOR(z / 8) * 1009) % HASH + HASH) % HASH; }
function rp_wall(x, z, hw, hd, turn, low, high, tilt) {
    if (nw == room_w) { W = more_room(W, (room_w + 256) * NW); room_w += 256; }
    if (!G) { G = more_room(G, HASH); for (let i = 0; i < HASH; i++) G[i] = -1; }
    let w = nw * NW;
    let s = sin(turn), c = cos(turn), st = sin(tilt), ct = cos(tilt), hh = (high - low) / 2;
    W[w] = x; W[w + 1] = z; W[w + 2] = hw; W[w + 3] = hd; W[w + 4] = s; W[w + 5] = c; W[w + 6] = low; W[w + 7] = high; W[w + 8] = tilt;
    /* As a box: its middle, three ways and half sizes. */
    W[w + 9] = x; W[w + 10] = (low + high) / 2; W[w + 11] = z;
    W[w + 12] = c; W[w + 13] = 0; W[w + 14] = -s;
    W[w + 15] = s * st; W[w + 16] = ct; W[w + 17] = c * st;
    W[w + 18] = s * ct; W[w + 19] = -st; W[w + 20] = c * ct;
    W[w + 21] = hw; W[w + 22] = hh; W[w + 23] = hd;
    let r = sqrt(hw * hw + hd * hd) + 4;
    for (let iz = FLOOR((z - r) / 8); iz <= FLOOR((z + r) / 8); iz++) for (let ix = FLOOR((x - r) / 8); ix <= FLOOR((x + r) / 8); ix++) {
        if (ng == room_g) { H = more_room(H, (room_g + 1024) * 2); room_g += 1024; }
        let q = square(ix * 8 + 4, iz * 8 + 4);
        H[ng * 2] = nw; H[ng * 2 + 1] = G[q]; G[q] = ng; ng++;
    }
    nw++;
}
/* The top of a wall at a place, or -1e9 when it isn't there. */
function wall_top(w, x, z) {
    let dx = x - W[w], dz = z - W[w + 1], u = dx * W[w + 5] - dz * W[w + 4], v = dx * W[w + 4] + dz * W[w + 5];
    if (W[w + 8] == 0) return fabs(u) < W[w + 2] && fabs(v) < W[w + 3] ? W[w + 7] : -1e9;
    let ct = W[w + 16], st = -W[w + 19], t = W[w + 22];
    let along = (v - t * st) / ct; /* on its upper side */
    if (fabs(u) >= W[w + 2] || fabs(along) >= W[w + 3]) return -1e9;
    return W[w + 10] + t * ct - along * st;
}
/* The ground, or what's built on it if that's no higher than y. */
function built(x, y, z) {
    let best = bhigh > 0 ? rb_below(x, y, z) : ground(x, z);
    if (nw == 0) return best;
    for (let g = G[square(x, z)]; g >= 0; g = H[g * 2 + 1]) {
        let top = wall_top(H[g * 2] * NW, x, z);
        if (top > best && top <= y) best = top;
    }
    return best;
}
/* The same with the tops of bodies. */
function rp_floor(x, y, z) {
    let best = built(x, y, z);
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        if (B[b + KIND] != SOLID) continue;
        let far = B[b + REACH], dx = x - B[b], dz = z - B[b + 2];
        if (dx * dx + dz * dz > far * far || B[b + 1] + far < best || B[b + 1] - far > y) continue;
        let top = -1e9;
        if (B[b + BALL] > 0) top = B[b + 1] + sqrt(far * far - dx * dx - dz * dz);
        else {
            /* Straight down through the box: where it goes in. */
            let in_ = -1e9, out = 1e9;
            for (let k = 0; k < 3; k++) {
                let o = dx * B[b + R00 + k] + dz * B[b + R20 + k], d = -B[b + R10 + k], h = B[b + HW + k];
                o += (y + 20 - B[b + 1]) * B[b + R10 + k];
                if (fabs(d) < 1e-6) { if (fabs(o) > h) in_ = 1e9; continue; }
                let p = (-h - o) / d, q = (h - o) / d;
                if (p > q) { let s = p; p = q; q = s; }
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
function face(b) { /* the turn as nine numbers, and how hard it is to turn in the world */
    let x = B[b + QX], y = B[b + QY], z = B[b + QZ], w = B[b + QW];
    let a = 1 - 2 * (y * y + z * z), c = 2 * (x * y - w * z), d = 2 * (x * z + w * y);
    let e = 2 * (x * y + w * z), f = 1 - 2 * (x * x + z * z), g = 2 * (y * z - w * x);
    let h = 2 * (x * z - w * y), i = 2 * (y * z + w * x), j = 1 - 2 * (x * x + y * y);
    B[b + R00] = a; B[b + R01] = c; B[b + R02] = d; B[b + R10] = e; B[b + R11] = f; B[b + R12] = g; B[b + R20] = h; B[b + R21] = i; B[b + R22] = j;
    let p = B[b + LA], q = B[b + LB], r = B[b + LC];
    B[b + I00] = a * a * p + c * c * q + d * d * r; B[b + I01] = a * e * p + c * f * q + d * g * r; B[b + I02] = a * h * p + c * i * q + d * j * r;
    B[b + I11] = e * e * p + f * f * q + g * g * r; B[b + I12] = e * h * p + f * i * q + g * j * r; B[b + I22] = h * h * p + i * i * q + j * j * r;
}
function wake(b) { if (B[b + HELD] == 1) return; B[b + ASLEEP] = 0; B[b + STILL] = 0; }
function wake_near(x, y, z, far) {
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        let r = far + B[b + REACH];
        if (B[b + ASLEEP] == 1 && fabs(B[b] - x) < r && fabs(B[b + 1] - y) < r && fabs(B[b + 2] - z) < r) wake(b);
    }
}
function first_body() { /* number 0 is the world, which nothing moves */
    if (room_b) return;
    B = more_room(B, 64 * NB); room_b = 64;
    for (let k = 0; k < NB; k++) B[k] = 0;
    B[QW] = 1; B[R00] = B[R11] = B[R22] = 1; B[RUB] = 0.7; B[PUSH] = 1e9; B[CAR] = -1;
}
/* weight 0: someone who walks, `hh` tall and `ball` wide, who pushes but isn't pushed here. */
function rp_add(weight, hw, hh, hd, ball, bounce, rub) {
    first_body();
    let i = 1;
    while (i < nb && B[i * NB + KIND] != NOTHING) i++;
    if (i == nb) {
        if (nb == room_b) { B = more_room(B, room_b * 2 * NB); room_b *= 2; }
        nb++;
    }
    let b = i * NB;
    for (let k = 0; k < NB; k++) B[b + k] = 0;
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
function rp_upright(i) { let b = i * NB; B[b + LA] = B[b + LB] = B[b + LC] = 0; face(b); } /* it slides and falls, but never turns */
function rp_hold(i) { let b = i * NB; B[b + HELD] = 1; B[b + ASLEEP] = 1; B[b + LIGHT] = B[b + LA] = B[b + LB] = B[b + LC] = 0; B[b + WEIGHT] = 0; face(b); }
function rp_drop(i) {
    let b = i * NB;
    wake_near(B[b], B[b + 1], B[b + 2], B[b + REACH] + 0.5);
    B[b + KIND] = NOTHING;
    for (let r = 0; r < nr; r++) if (R[r * NR + RA] == i || R[r * NR + RB] == i) R[r * NR + LONG] = -1;
    for (let j = 0; j < nj; j++) if (J[j * NJ + L1] == b || J[j * NJ + L2] == b) rp_unjoin(j);
    if (B[b + CAR] >= 0) K[B[b + CAR] * NC + BODY] = -1;
}
function rp_get(i, k) { return B[i * NB + k]; }
/* 0 to 2: turned, tilted, rolled. 3: how hard it was hit. 4: asleep. 5 to 7: thrown at someone this fast, and which way. 8: how wet. */
function rp_about(i, k) {
    let b = i * NB;
    if (k == 0) return atan2(B[b + R02], B[b + R22]);
    if (k == 1) return -atan2(B[b + R12], sqrt(B[b + R10] * B[b + R10] + B[b + R11] * B[b + R11]));
    if (k == 2) return atan2(B[b + R10], B[b + R11]);
    return B[b + (k == 3 ? BUMP : k == 4 ? ASLEEP : k == 5 ? HITV : k == 6 ? HITX : k == 7 ? HITZ : WET)];
}
function rp_set(i, k, v) { B[i * NB + k] = v; }
function rp_wake(i) { wake(i * NB); }
/* Puts a body somewhere, turned round up, then tilted, then rolled. */
function rp_place(i, x, y, z, turn, tilt, roll) {
    let b = i * NB;
    let sa = sin(turn / 2), ca = cos(turn / 2), sb = sin(tilt / 2), cb = cos(tilt / 2), sc = sin(roll / 2), cc = cos(roll / 2);
    B[b] = x; B[b + 1] = y; B[b + 2] = z;
    B[b + QX] = ca * sb * cc + sa * cb * sc; B[b + QY] = sa * cb * cc - ca * sb * sc; B[b + QZ] = ca * cb * sc - sa * sb * cc; B[b + QW] = ca * cb * cc + sa * sb * sc;
    face(b); wake(b);
}
function hit(b, px, py, pz, ix, iy, iz) { /* a push at a place: weight times speed */
    let rx = px - B[b], ry = py - B[b + 1], rz = pz - B[b + 2], mx = ry * iz - rz * iy, my = rz * ix - rx * iz, mz = rx * iy - ry * ix, l = B[b + LIGHT];
    B[b + VX] += ix * l; B[b + VY] += iy * l; B[b + VZ] += iz * l;
    B[b + WX] += B[b + I00] * mx + B[b + I01] * my + B[b + I02] * mz; B[b + WY] += B[b + I01] * mx + B[b + I11] * my + B[b + I12] * mz; B[b + WZ] += B[b + I02] * mx + B[b + I12] * my + B[b + I22] * mz;
}
function rp_hit(i, px, py, pz, ix, iy, iz) { wake(i * NB); hit(i * NB, px, py, pz, ix, iy, iz); }
/* Everything near is thrown outwards. */
function rp_blast(x, y, z, power, far) {
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        if (B[b + KIND] != SOLID) continue;
        let dx = B[b] - x, dy = B[b + 1] - y, dz = B[b + 2] - z, d = sqrt(dx * dx + dy * dy + dz * dz) + 0.01;
        if (d > far) continue;
        let p = power * (1 - d / far) * B[b + WEIGHT] / (1 + B[b + WEIGHT] / 300);
        wake(b);
        /* A bit low, so things are thrown up and tumble. */
        hit(b, B[b] - dx / d * B[b + REACH] * 0.3, B[b + 1] - B[b + REACH] * 0.25, B[b + 2] - dz / d * B[b + REACH] * 0.3, dx / d * p, (dy / d * 0.6 + 0.6) * p, dz / d * p);
    }
}

/* ---- What touches what ---- */
function old_at(key) { /* where last picture's touches of this pair start, or -1 */
    let h = MOD(key * 7, HASH);
    for (let n = 0; n < HASH; n++) {
        let at = Z[h];
        if (at < 0) return -1;
        if (LAST[at * NT + KEY] == key) return at;
        h = (h + 1) % HASH;
    }
    return -1;
}
function arm(t, b, arms, raw, turned, way) { /* how a push along `way` at the end of an arm turns a body */
    let x = T[t + arms], y = T[t + arms + 1], z = T[t + arms + 2], nx = T[t + way], ny = T[t + way + 1], nz = T[t + way + 2];
    let mx = y * nz - z * ny, my = z * nx - x * nz, mz = x * ny - y * nx;
    T[t + raw] = mx; T[t + raw + 1] = my; T[t + raw + 2] = mz;
    T[t + turned] = B[b + I00] * mx + B[b + I01] * my + B[b + I02] * mz; T[t + turned + 1] = B[b + I01] * mx + B[b + I11] * my + B[b + I12] * mz; T[t + turned + 2] = B[b + I02] * mx + B[b + I12] * my + B[b + I22] * mz;
}
function ease(t, a, b, p, q, r, s) {
    let sum = B[a + LIGHT] + B[b + LIGHT];
    for (let k = 0; k < 3; k++) sum += T[t + p + k] * T[t + q + k] + T[t + r + k] * T[t + s + k];
    return sum > 0 ? 1 / sum : 0;
}
function touch(a, b, key, nx, ny, nz, gap, px, py, pz) {
    if (nt == room_t) { T = more_room(T, (room_t + 512) * NT); LAST = more_room(LAST, (room_t + 512) * NT); room_t += 512; }
    let t = nt * NT;
    nt++;
    T[t + KEY] = key; T[t + TA] = a; T[t + TB] = b; T[t + NX] = nx; T[t + NY] = ny; T[t + NZ] = nz; T[t + GAP] = gap;
    T[t + AX] = px - B[a]; T[t + AY] = py - B[a + 1]; T[t + AZ] = pz - B[a + 2]; T[t + BX] = px - B[b]; T[t + BY] = py - B[b + 1]; T[t + BZ] = pz - B[b + 2];
    T[t + GRIP] = sqrt(B[a + RUB] * B[b + RUB]); T[t + SPRINGY] = B[a + BOUNCE] > B[b + BOUNCE] ? B[a + BOUNCE] : B[b + BOUNCE];
    T[t + MOST] = B[a + PUSH] < B[b + PUSH] ? B[a + PUSH] : B[b + PUSH];
    if (fabs(ny) > 0.7) { let n = sqrt(ny * ny + nz * nz); T[t + SX] = 0; T[t + SY] = -nz / n; T[t + SZ] = ny / n; }
    else { let n = sqrt(nx * nx + nz * nz); T[t + SX] = nz / n; T[t + SY] = 0; T[t + SZ] = -nx / n; }
    let sx = T[t + SX], sy = T[t + SY], sz = T[t + SZ];
    T[t + UX] = ny * sz - nz * sy; T[t + UY] = nz * sx - nx * sz; T[t + UZ] = nx * sy - ny * sx;
    arm(t, a, AX, A1, C1, NX); arm(t, a, AX, A4, C4, SX); arm(t, a, AX, A7, C7, UX);
    arm(t, b, BX, B1, D1, NX); arm(t, b, BX, B4, D4, SX); arm(t, b, BX, B7, D7, UX);
    T[t + NM] = ease(t, a, b, A1, C1, B1, D1); T[t + SM] = ease(t, a, b, A4, C4, B4, D4); T[t + UM] = ease(t, a, b, A7, C7, B7, D7);
    T[t + JN] = 0; T[t + JS] = 0; T[t + JU] = 0; T[t + CLOSING] = 0;
    for (let k = 0; k < 3; k++) T[t + CLOSING] += T[t + NX + k] * (B[b + VX + k] - B[a + VX + k]) + B[b + WX + k] * T[t + B1 + k] - B[a + WX + k] * T[t + A1 + k];
    for (let o = old_at(key); o >= 0 && o < nl && LAST[o * NT + KEY] == key; o++) {
        let q = o * NT;
        let dx = LAST[q + BX] - T[t + BX], dy = LAST[q + BY] - T[t + BY], dz = LAST[q + BZ] - T[t + BZ];
        if (dx * dx + dy * dy + dz * dz < 0.02) {
            T[t + JN] = LAST[q + JN];
            /* The two ways along the surface are only the same while it faces the same way. */
            if (LAST[q + NX] * nx + LAST[q + NY] * ny + LAST[q + NZ] * nz > 0.99) { T[t + JS] = LAST[q + JS]; T[t + JU] = LAST[q + JU]; }
            break;
        }
    }
}

function on_ground(b, room) {
    let x = B[b], y = B[b + 1], z = B[b + 2], r = B[b + REACH], low = ground(x, z);
    if (y - r > low + room + r * 0.7) return;
    let gap = clamp_(r, 0.3, 1.2), nx = (ground(x - gap, z) - ground(x + gap, z)) / (gap * 2), nz = (ground(x, z - gap) - ground(x, z + gap)) / (gap * 2), ny = 1 / sqrt(1 + nx * nx + nz * nz);
    nx *= ny; nz *= ny;
    let key = b / NB;
    if (B[b + BALL] > 0) {
        let px = x - nx * r, py = y - ny * r, pz = z - nz * r, over = (py - ground(px, pz)) * ny;
        if (over < room) touch(0, b, key, nx, ny, nz, over, px, py, pz);
        return;
    }
    for (let k = 0; k < 8; k++) {
        let u = k % 2 == 0 ? B[b + HW] : -B[b + HW], v = k % 4 < 2 ? B[b + HH] : -B[b + HH], w = k < 4 ? B[b + HD] : -B[b + HD];
        let px = x + B[b + R00] * u + B[b + R01] * v + B[b + R02] * w, py = y + B[b + R10] * u + B[b + R11] * v + B[b + R12] * w, pz = z + B[b + R20] * u + B[b + R21] * v + B[b + R22] * w;
        if (py > low + r) continue;
        let over = (py - ground(px, pz)) * ny;
        if (over < room) touch(0, b, key, nx, ny, nz, over, px, py, pz);
    }
}

/* A box as 15 numbers in F (the first) or E (the second): middle, three ways, half sizes. */
function first_box(b) {
    for (let k = 0; k < 3; k++) { F[k] = B[b + k]; F[3 + k] = B[b + R00 + k * 3]; F[6 + k] = B[b + R01 + k * 3]; F[9 + k] = B[b + R02 + k * 3]; F[12 + k] = B[b + HW + k]; }
}
function second_box(b) {
    for (let k = 0; k < 3; k++) { E[k] = B[b + k]; E[3 + k] = B[b + R00 + k * 3]; E[6 + k] = B[b + R01 + k * 3]; E[9 + k] = B[b + R02 + k * 3]; E[12 + k] = B[b + HW + k]; }
}
function wall_box(w) { for (let k = 0; k < 15; k++) F[k] = W[w + 9 + k]; }

/* Cuts off what's outside -far to far. Corners are in P2, three numbers each. */
function cut(n, i, far) {
    for (let side = 0; side < 2; side++) {
        let way = side == 0 ? 1 : -1;
        let m = 0;
        for (let k = 0; k < n; k++) {
            let p = k * 3, q = ((k + 1) % n) * 3;
            let pd = far - P2[p + i] * way, qd = far - P2[q + i] * way;
            if (pd >= 0) { for (let c = 0; c < 3; c++) Q2[m * 3 + c] = P2[p + c]; m++; }
            if ((pd < 0) != (qd < 0)) { let t = pd / (pd - qd); for (let c = 0; c < 3; c++) Q2[m * 3 + c] = P2[p + c] + (P2[q + c] - P2[p + c]) * t; m++; }
        }
        n = m;
        for (let k = 0; k < n * 3; k++) P2[k] = Q2[k];
        if (n == 0) return 0;
    }
    return n;
}
/* Side `which` of box F (or of E when `turned`) against the nearest side of the other. */
function f_(turned, k) { return turned ? E[k] : F[k]; }
function sides(a, b, key, which, dx, dy, dz, turned, room) {
    let o = turned ? 0 : 1, t = turned;
    let ax = f_(t, 3 + which * 3), ay = f_(t, 4 + which * 3), az = f_(t, 5 + which * 3);
    if (ax * dx + ay * dy + az * dz < 0) { ax = -ax; ay = -ay; az = -az; }
    let most = -1, way = 1;
    let other = 0;
    for (let j = 0; j < 3; j++) {
        let d = ax * f_(o, 3 + j * 3) + ay * f_(o, 4 + j * 3) + az * f_(o, 5 + j * 3);
        if (fabs(d) > most) { most = fabs(d); other = j; way = d > 0 ? -1 : 1; }
    }
    let j1 = (other + 1) % 3, j2 = (other + 2) % 3, i1 = (which + 1) % 3, i2 = (which + 2) % 3;
    let e = way * f_(o, 12 + other), h1 = f_(o, 12 + j1), h2 = f_(o, 12 + j2), out = f_(t, 12 + which);
    for (let k = 0; k < 4; k++) {
        let s = k == 0 || k == 3 ? h1 : -h1, u = k < 2 ? h2 : -h2, x = 0, y = 0, z = 0;
        for (let c = 0; c < 3; c++) {
            let v = f_(o, c) + f_(o, 3 + other * 3 + c) * e + f_(o, 3 + j1 * 3 + c) * s + f_(o, 3 + j2 * 3 + c) * u - f_(t, c);
            x += v * f_(t, 3 + i1 * 3 + c); y += v * f_(t, 3 + i2 * 3 + c); z += v * (c == 0 ? ax : c == 1 ? ay : az);
        }
        P2[k * 3] = x; P2[k * 3 + 1] = y; P2[k * 3 + 2] = z;
    }
    let n = cut(4, 0, f_(t, 12 + i1));
    if (n > 0) n = cut(n, 1, f_(t, 12 + i2));
    let m = 0;
    for (let k = 0; k < n; k++) if (P2[k * 3 + 2] - out < room) { for (let c = 0; c < 3; c++) P2[m * 3 + c] = P2[k * 3 + c]; m++; }
    n = m;
    if (n > 4) { /* four are enough to stand on: the deepest, and the ones furthest apart */
        let deep = 0, far = 0, left = 0, right = 0;
        let best = -1e9, l = -1e9, r = -1e9;
        for (let k = 1; k < n; k++) if (P2[k * 3 + 2] < P2[deep * 3 + 2] - 0.001) deep = k;
        for (let k = 0; k < n; k++) { let x = P2[k * 3] - P2[deep * 3], y = P2[k * 3 + 1] - P2[deep * 3 + 1]; if (x * x + y * y > best) { best = x * x + y * y; far = k; } }
        let ux = P2[far * 3] - P2[deep * 3], uy = P2[far * 3 + 1] - P2[deep * 3 + 1];
        for (let k = 0; k < n; k++) { let c = ux * (P2[k * 3 + 1] - P2[deep * 3 + 1]) - uy * (P2[k * 3] - P2[deep * 3]); if (c > l) { l = c; left = k; } if (-c > r) { r = -c; right = k; } }
        for (let c = 0; c < 3; c++) { Q2[c] = P2[deep * 3 + c]; Q2[3 + c] = P2[far * 3 + c]; Q2[6 + c] = P2[left * 3 + c]; Q2[9 + c] = P2[right * 3 + c]; }
        for (let k = 0; k < 12; k++) P2[k] = Q2[k];
        n = 4;
    }
    let sign = turned ? -1 : 1;
    for (let k = 0; k < n; k++) {
        let gap = P2[k * 3 + 2] - out, up = P2[k * 3 + 2] - gap / 2, s = P2[k * 3], u = P2[k * 3 + 1];
        touch(a, b, key, ax * sign, ay * sign, az * sign, gap,
            f_(t, 0) + f_(t, 3 + i1 * 3) * s + f_(t, 3 + i2 * 3) * u + ax * up, f_(t, 1) + f_(t, 4 + i1 * 3) * s + f_(t, 4 + i2 * 3) * u + ay * up, f_(t, 2) + f_(t, 5 + i1 * 3) * s + f_(t, 5 + i2 * 3) * u + az * up);
    }
}
/* Where two edges cross. */
function edges(a, b, key, i, j, gap, nx, ny, nz) {
    for (let k = 0; k < 3; k++) { P3[k] = F[k]; Q3[k] = E[k]; }
    for (let k = 0; k < 3; k++) {
        if (k != i) { let s = F[3 + k * 3] * nx + F[4 + k * 3] * ny + F[5 + k * 3] * nz > 0 ? F[12 + k] : -F[12 + k]; for (let c = 0; c < 3; c++) P3[c] += F[3 + k * 3 + c] * s; }
        if (k != j) { let s = E[3 + k * 3] * nx + E[4 + k * 3] * ny + E[5 + k * 3] * nz > 0 ? -E[12 + k] : E[12 + k]; for (let c = 0; c < 3; c++) Q3[c] += E[3 + k * 3 + c] * s; }
    }
    let uv = 0, uw = 0, vw = 0;
    for (let c = 0; c < 3; c++) { let u = F[3 + i * 3 + c], v = E[3 + j * 3 + c], w = P3[c] - Q3[c]; uv += u * v; uw += u * w; vw += v * w; }
    let under = 1 - uv * uv;
    if (under < 0.0001) return;
    let s = (uv * vw - uw) / under, t = (vw - uv * uw) / under;
    for (let c = 0; c < 3; c++) P3[c] = (P3[c] + F[3 + i * 3 + c] * s + Q3[c] + E[3 + j * 3 + c] * t) / 2;
    touch(a, b, key, nx, ny, nz, gap, P3[0], P3[1], P3[2]);
}
/* The boxes in F and E: along which way do they overlap least? */
function boxes(a, b, key, room) {
    let dx = E[0] - F[0], dy = E[1] - F[1], dz = E[2] - F[2], best = -1e9;
    let which = -1;
    for (let i = 0; i < 3; i++) {
        let x = F[3 + i * 3], y = F[4 + i * 3], z = F[5 + i * 3], s = fabs(x * dx + y * dy + z * dz) - F[12 + i];
        for (let j = 0; j < 3; j++) { let m = x * E[3 + j * 3] + y * E[4 + j * 3] + z * E[5 + j * 3]; M[i * 3 + j] = m; MA[i * 3 + j] = fabs(m) + 0.00001; s -= MA[i * 3 + j] * E[12 + j]; }
        if (s > room) return;
        if (s > best) { best = s; which = i; }
    }
    for (let j = 0; j < 3; j++) {
        let s = fabs(E[3 + j * 3] * dx + E[4 + j * 3] * dy + E[5 + j * 3] * dz) - E[12 + j] - MA[j] * F[12] - MA[3 + j] * F[13] - MA[6 + j] * F[14];
        if (s > room) return;
        if (s > best + 0.005) { best = s; which = 3 + j; }
    }
    let edge_best = -1e9, ex = 0, ey = 0, ez = 0;
    let ei = -1, ej = 0;
    for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) {
        let ax = F[3 + i * 3], ay = F[4 + i * 3], az = F[5 + i * 3], bx = E[3 + j * 3], by = E[4 + j * 3], bz = E[5 + j * 3];
        let kx = ay * bz - az * by, ky = az * bx - ax * bz, kz = ax * by - ay * bx, n = sqrt(kx * kx + ky * ky + kz * kz);
        if (n < 0.05) continue;
        let i1 = (i + 1) % 3, i2 = (i + 2) % 3, j1 = (j + 1) % 3, j2 = (j + 2) % 3;
        let along = kx * dx + ky * dy + kz * dz;
        let s = (fabs(along) - F[12 + i1] * MA[i2 * 3 + j] - F[12 + i2] * MA[i1 * 3 + j] - E[12 + j1] * MA[i * 3 + j2] - E[12 + j2] * MA[i * 3 + j1]) / n;
        if (s > room) return;
        if (s > edge_best) { edge_best = s; ei = i; ej = j; if (along < 0) n = -n; ex = kx / n; ey = ky / n; ez = kz / n; }
    }
    if (ei >= 0 && edge_best > best + 0.02) edges(a, b, key, ei, ej, edge_best, ex, ey, ez);
    else if (which < 3) sides(a, b, key, which, dx, dy, dz, 0, room);
    else sides(a, b, key, which - 3, -dx, -dy, -dz, 1, room);
}
/* A ball against the box in F. `first`: the ball is the first body. */
function ball_box(a, b, key, x, y, z, r, first, room) {
    let far = 0;
    for (let k = 0; k < 3; k++) {
        let v = (x - F[0]) * F[3 + k * 3] + (y - F[1]) * F[4 + k * 3] + (z - F[2]) * F[5 + k * 3];
        P3[k] = v; Q3[k] = v - clamp_(v, -F[12 + k], F[12 + k]); far += Q3[k] * Q3[k];
    }
    far = sqrt(far);
    if (far > r + room) return;
    if (far < 0.0001) { /* its middle is inside: out by the nearest side */
        let k = 0;
        for (let j = 1; j < 3; j++) if (F[12 + j] - fabs(P3[j]) < F[12 + k] - fabs(P3[k])) k = j;
        for (let j = 0; j < 3; j++) Q3[j] = j == k ? (P3[j] < 0 ? -1 : 1) : 0;
        far = fabs(P3[k]) - F[12 + k];
    } else for (let j = 0; j < 3; j++) Q3[j] /= far;
    let nx = F[3] * Q3[0] + F[6] * Q3[1] + F[9] * Q3[2], ny = F[4] * Q3[0] + F[7] * Q3[1] + F[10] * Q3[2], nz = F[5] * Q3[0] + F[8] * Q3[1] + F[11] * Q3[2];
    let s = first ? -1 : 1;
    touch(a, b, key, nx * s, ny * s, nz * s, far - r, x - nx * far, y - ny * far, z - nz * far);
}
function balls(a, b, key, ay, ra, room) {
    let dx = B[b] - B[a], dy = B[b + 1] - ay, dz = B[b + 2] - B[a + 2], far = sqrt(dx * dx + dy * dy + dz * dz);
    if (far > ra + B[b + BALL] + room || far < 0.0001) return;
    touch(a, b, key, dx / far, dy / far, dz / far, far - ra - B[b + BALL], B[a] + dx / far * ra, ay + dy / far * ra, B[a + 2] + dz / far * ra);
}
function pair(a, b, room) {
    let key = a / NB * 65536 + b / NB;
    if (B[a + BALL] > 0 && B[b + BALL] > 0) balls(a, b, key, B[a + 1], B[a + BALL], room);
    else if (B[a + BALL] > 0) { first_box(b); ball_box(a, b, key, B[a], B[a + 1], B[a + 2], B[a + BALL], 1, room); }
    else if (B[b + BALL] > 0) { first_box(a); ball_box(a, b, key, B[b], B[b + 1], B[b + 2], B[b + BALL], 0, room); }
    else { first_box(a); second_box(b); boxes(a, b, key, room); }
}
function linked(a, b) { /* held together by a joint, or parts of one body */
    if (B[a + GROUP] > 0 && B[a + GROUP] == B[b + GROUP]) return 1;
    for (let j = 0; j < nj; j++) { let o = j * NJ; if (J[o + LK] != GONE && J[o + LK] != SPRING && ((J[o + L1] == a && J[o + L2] == b) || (J[o + L1] == b && J[o + L2] == a))) return 1; }
    return 0;
}
/* The blocks round a body, as few boxes as they make: a level floor is one,
 * so nothing catches on the seams between its blocks. */
const BB = new Float64Array(240);
function on_blocks(a, i, room) {
    let x = B[a], y = B[a + 1], z = B[a + 2], r = B[a + REACH] + room;
    let x0 = FLOOR(x - r), x1 = FLOOR(x + r), y0 = FLOOR(y - r), y1 = FLOOR(y + r), z0 = FLOOR(z - r), z1 = FLOOR(z + r), n = 0;
    if ((x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 4000) return;
    for (let v = y0; v <= y1; v++) for (let w = z0; w <= z1; w++) for (let u = x0; u <= x1; u++) {
        if (rb_solid(u, v, w) == 0) continue;
        let from = u, joined = 0;
        while (u < x1 && rb_solid(u + 1, v, w) == 1) u++;
        for (let k = 0; k < n && joined == 0; k++) { /* goes on from the row before */
            let q = k * 6;
            if (BB[q] == from && BB[q + 1] == u && BB[q + 2] == v && BB[q + 5] == w - 1) { BB[q + 5] = w; joined = 1; }
        }
        if (joined == 1 || n == 40) continue;
        let q = n * 6;
        BB[q] = from; BB[q + 1] = u; BB[q + 2] = v; BB[q + 3] = v; BB[q + 4] = w; BB[q + 5] = w;
        n++;
    }
    for (let k = 0; k < n; k++) for (let o = k + 1; o < n; o++) { /* and from the layer below */
        let q = k * 6, p = o * 6;
        if (BB[p + 2] == BB[q + 3] + 1 && BB[p] == BB[q] && BB[p + 1] == BB[q + 1] && BB[p + 4] == BB[q + 4] && BB[p + 5] == BB[q + 5]) { BB[q + 3] = BB[p + 3]; BB[p + 2] = -99; }
    }
    for (let k = 0; k < n; k++) {
        let q = k * 6;
        if (BB[q + 2] == -99) continue;
        for (let c = 0; c < 3; c++) {
            F[c] = (BB[q + c * 2] + BB[q + c * 2 + 1] + 1) / 2; F[12 + c] = (BB[q + c * 2 + 1] + 1 - BB[q + c * 2]) / 2;
            for (let d = 0; d < 3; d++) F[3 + c * 3 + d] = c == d ? 1 : 0;
        }
        let key = 3e10 + i * 65536.0 + k;
        if (B[a + BALL] > 0) ball_box(0, a, key, x, y, z, B[a + BALL], 0, room);
        else { second_box(a); boxes(0, a, key, room); }
    }
}
function find_touches(dt) {
    /* The last ones are kept to start from. */
    let swap = LAST; LAST = T; T = swap;
    nl = nt; nt = 0;
    if (!Z) Z = more_room(Z, HASH);
    for (let i = 0; i < HASH; i++) Z[i] = -1;
    for (let o = 0; o < nl; o++) {
        let key = LAST[o * NT + KEY];
        if (o > 0 && LAST[(o - 1) * NT + KEY] == key) continue;
        let h = MOD(key * 7, HASH);
        while (Z[h] >= 0) h = (h + 1) % HASH;
        Z[h] = o;
    }
    for (let i = 1; i < nb; i++) {
        let a = i * NB;
        if (B[a + KIND] != SOLID || B[a + ASLEEP] == 1) continue;
        let x = B[a], y = B[a + 1], z = B[a + 2], r = B[a + REACH];
        let fast = sqrt(B[a + VX] * B[a + VX] + B[a + VY] * B[a + VY] + B[a + VZ] * B[a + VZ]), room = 0.03 + fast * dt;
        if (bhigh > 0) on_blocks(a, i, room); else on_ground(a, room);
        if (nw > 0) for (let g = G[square(x, z)]; g >= 0; g = H[g * 2 + 1]) {
            let w = H[g * 2] * NW;
            let dx = x - W[w], dz = z - W[w + 1], far = r + room + sqrt(W[w + 2] * W[w + 2] + W[w + 3] * W[w + 3]) + (W[w + 8] != 0 ? W[w + 22] : 0);
            if (dx * dx + dz * dz > far * far) continue;
            if (W[w + 8] == 0 && (y - r - room > W[w + 7] || y + r + room < W[w + 6])) continue;
            wall_box(w);
            /* Its own key for each wall, so the touches stay in order. */
            let key = 1e10 + i * 65536.0 + H[g * 2];
            if (B[a + BALL] > 0) ball_box(0, a, key, x, y, z, r, 0, room);
            else { second_box(a); boxes(0, a, key, room); }
        }
        for (let j = 1; j < nb; j++) {
            let b = j * NB;
            if (j == i || B[b + KIND] == NOTHING) continue;
            if (B[b + KIND] == WALKER) {
                let far = r + B[b + BALL] + room;
                if (fabs(x - B[b]) > far || fabs(z - B[b + 2]) > far) continue;
                /* As tall as someone standing: the part of them that's level with it. */
                let wy = clamp_(y, B[b + 1] + B[b + BALL] + 0.12, B[b + 1] + B[b + HH] - B[b + BALL]), key = 2e10 + i * 65536.0 + j;
                if (B[a + BALL] > 0) balls(b, a, key, wy, B[b + BALL], room);
                else { first_box(a); ball_box(b, a, key, B[b], wy, B[b + 2], B[b + BALL], 1, room); }
                continue;
            }
            if (j < i && B[b + ASLEEP] == 0) continue;
            let far = r + B[b + REACH] + room, dx = x - B[b], dy = y - B[b + 1], dz = z - B[b + 2];
            if (dx > far || dx < -far || dz > far || dz < -far || dx * dx + dy * dy + dz * dz > far * far) continue;
            let before = nt;
            if (B[a + JOINED] > 0 && B[b + JOINED] > 0 && linked(a, b)) continue;
            if (i < j) pair(a, b, room); else pair(b, a, room);
            if (nt > before && B[b + ASLEEP] == 1 && (fast > 0.3 || B[a + CAR] >= 0)) wake(b);
        }
    }
}

/* ---- Pushing ---- */
function shove(t, a, b, dn, ds, du) {
    let ix = T[t + NX] * dn + T[t + SX] * ds + T[t + UX] * du, iy = T[t + NY] * dn + T[t + SY] * ds + T[t + UY] * du, iz = T[t + NZ] * dn + T[t + SZ] * ds + T[t + UZ] * du, l = B[a + LIGHT];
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
function press(t, a, b, small, soft) {
    let vx = B[b + VX] - B[a + VX], vy = B[b + VY] - B[a + VY], vz = B[b + VZ] - B[a + VZ];
    let ax = B[a + WX], ay = B[a + WY], az = B[a + WZ], bx = B[b + WX], by = B[b + WY], bz = B[b + WZ];
    let speed = vx * T[t + NX] + vy * T[t + NY] + vz * T[t + NZ] + bx * T[t + B1] + by * T[t + B2] + bz * T[t + B3] - ax * T[t + A1] - ay * T[t + A2] - az * T[t + A3];
    let gone = T[t + GAP] + (B[b + GX] - B[a + GX]) * T[t + NX] + (B[b + GY] - B[a + GY]) * T[t + NY] + (B[b + GZ] - B[a + GZ]) * T[t + NZ]
        + B[b + TX] * T[t + B1] + B[b + TY] * T[t + B2] + B[b + TZ] * T[t + B3] - B[a + TX] * T[t + A1] - B[a + TY] * T[t + A2] - B[a + TZ] * T[t + A3];
    let was = T[t + JN], more = 0;
    if (gone > 0) more = -T[t + NM] * (speed + gone / small);
    else if (soft) more = -T[t + NM] * back_share * (speed + clamp_(gone * back_rate, -4, 0)) - back_less * was;
    else more = -T[t + NM] * speed;
    let now = clamp_(was + more, 0, T[t + MOST] * small);
    T[t + JN] = now;
    /* Along the surface it rubs as hard as they're pressed together. */
    let rs = vx * T[t + SX] + vy * T[t + SY] + vz * T[t + SZ] + bx * T[t + B4] + by * T[t + B5] + bz * T[t + B6] - ax * T[t + A4] - ay * T[t + A5] - az * T[t + A6];
    let ru = vx * T[t + UX] + vy * T[t + UY] + vz * T[t + UZ] + bx * T[t + B7] + by * T[t + B8] + bz * T[t + B9] - ax * T[t + A7] - ay * T[t + A8] - az * T[t + A9];
    let js = T[t + JS] - rs * T[t + SM], ju = T[t + JU] - ru * T[t + UM], most = T[t + GRIP] * now, size = sqrt(js * js + ju * ju);
    if (size > most) { js *= most / size; ju *= most / size; }
    shove(t, a, b, now - was, js - T[t + JS], ju - T[t + JU]);
    T[t + JS] = js; T[t + JU] = ju;
}
function move(b, h) {
    for (let k = 0; k < 3; k++) { B[b + k] += B[b + VX + k] * h; B[b + GX + k] += B[b + VX + k] * h; B[b + TX + k] += B[b + WX + k] * h; }
    let wx = B[b + WX] * h / 2, wy = B[b + WY] * h / 2, wz = B[b + WZ] * h / 2, x = B[b + QX], y = B[b + QY], z = B[b + QZ], w = B[b + QW];
    let i = x + wx * w + wy * z - wz * y, j = y + wy * w + wz * x - wx * z, k_ = z + wz * w + wx * y - wy * x, r = w - wx * x - wy * y - wz * z, n = 1 / sqrt(i * i + j * j + k_ * k_ + r * r);
    B[b + QX] = i * n; B[b + QY] = j * n; B[b + QZ] = k_ * n; B[b + QW] = r * n;
}
/* Water lifts what's under it, and holds it back. */
function swim(b, dt) {
    let x = B[b], y = B[b + 1], z = B[b + 2], r = B[b + BALL], sea = sea_y;
    B[b + WET] = 0;
    if (bhigh > 0) { /* water may reach its underside, or only its middle */
        sea = rb_wet(x, y - B[b + REACH] * 0.5, z);
        if (sea < -999) sea = rb_wet(x, y, z);
        if (sea < -999) return;
    } else if (y - B[b + REACH] > sea || ground(x, z) > sea) return;
    let size = r > 0 ? 4.19 * r * r * r : 8 * B[b + HW] * B[b + HH] * B[b + HD];
    /* A car is mostly air, but it isn't tight. */
    if (B[b + CAR] >= 0) size *= 0.17;
    let tall = r > 0 ? r * 2 : 2 * (fabs(B[b + R10]) * B[b + HW] + fabs(B[b + R11]) * B[b + HH] + fabs(B[b + R12]) * B[b + HD]), wet = 0;
    for (let k = 0; k < 4; k++) {
        let u = (k % 2 == 0 ? 0.6 : -0.6) * (r > 0 ? r * 0.2 : B[b + HW]), w = (k < 2 ? 0.6 : -0.6) * (r > 0 ? r * 0.2 : B[b + HD]);
        let py = y + B[b + R10] * u + B[b + R12] * w, under = clamp_((sea - py) / tall + 0.5, 0, 1);
        wet += under / 4;
        hit(b, x + B[b + R00] * u + B[b + R02] * w, py, z + B[b + R20] * u + B[b + R22] * w, 0, under * size * 1000 * PULL * dt / 4, 0);
    }
    let hold = exp(-1.6 * wet * dt), spin = exp(-2.5 * wet * dt);
    B[b + VX] *= hold; B[b + VZ] *= hold; B[b + VY] *= exp(-3 * wet * dt); B[b + WX] *= spin; B[b + WY] *= spin; B[b + WZ] *= spin;
    B[b + WET] = wet; B[b + STILL] = 0;
}

/* ---- For those who walk ---- */
const way_out = new Float64Array(5);
/* x, z, the way out, and whether a wall (1) or a body (2) was in the way */
/* A post as round as r, standing `step` above y, against the box in F. */
function stand_off(y, r, tall, step, keep) {
    let low = y + step + r, high = y + tall - r, cy = clamp_(F[1], low, high > low ? high : low), far = 0;
    for (let k = 0; k < 3; k++) {
        let v = (way_out[0] - F[0]) * F[3 + k * 3] + (cy - F[1]) * F[4 + k * 3] + (way_out[1] - F[2]) * F[5 + k * 3];
        P3[k] = v; Q3[k] = v - clamp_(v, -F[12 + k], F[12 + k]); far += Q3[k] * Q3[k];
    }
    if (far >= r * r) return;
    if (far < 0.000001) { /* right inside: out by the nearest upright side */
        let best = -1;
        for (let j = 0; j < 3; j++) if (fabs(F[4 + j * 3]) < 0.7 && (best < 0 || F[12 + j] - fabs(P3[j]) < F[12 + best] - fabs(P3[best]))) best = j;
        if (best < 0) return;
        for (let j = 0; j < 3; j++) Q3[j] = j == best ? (P3[j] < 0 ? -1 : 1) : 0;
        far = -(F[12 + best] - fabs(P3[best]));
    } else far = sqrt(far);
    let nx = F[3] * Q3[0] + F[6] * Q3[1] + F[9] * Q3[2], ny = F[4] * Q3[0] + F[7] * Q3[1] + F[10] * Q3[2], nz = F[5] * Q3[0] + F[8] * Q3[1] + F[11] * Q3[2], flat = sqrt(nx * nx + nz * nz), gap = 0;
    if (flat < 0.01) return;
    if (far < 0) gap = r - far; else gap = sqrt(r * r - ny * ny) - flat;
    gap -= keep;
    if (gap <= 0) return;
    way_out[0] += nx / flat * gap; way_out[1] += nz / flat * gap; way_out[2] = nx / flat; way_out[3] = nz / flat; way_out[4] = 1;
}
/* Moves someone out of walls and bodies. `me` is their own body. */
function rp_out(me, x, y, z, r, tall, step) {
    way_out[0] = x; way_out[1] = z; way_out[2] = way_out[3] = way_out[4] = 0;
    /* First the blocks straight beside them, then those at the corners, so a flat wall feels flat. */
    if (bhigh > 0 && there(FLOOR(x) >> 4, FLOOR(z) >> 4) == 1) for (let pass = 0; pass < 2; pass++)
        for (let a = FLOOR(x - r); a <= FLOOR(x + r); a++) for (let c = FLOOR(z - r); c <= FLOOR(z + r); c++) {
            if ((a == FLOOR(x) || c == FLOOR(z)) != (pass == 0)) continue;
            for (let v = FLOOR(y + step); v <= FLOOR(y + tall); v++) {
                if (rb_solid(a, v, c) == 0 || v + 1 <= y + step) continue;
                F[0] = a + 0.5; F[1] = v + 0.5; F[2] = c + 0.5; F[12] = F[13] = F[14] = 0.5;
                for (let k = 0; k < 9; k++) F[3 + k] = k % 4 == 0 ? 1 : 0;
                stand_off(y, r, tall, v + 1 < y + step + r ? v + 1 - y - r : step, 0);
            }
        }
    if (nw > 0) for (let g = G[square(x, z)]; g >= 0; g = H[g * 2 + 1]) {
        let w = H[g * 2] * NW;
        if (W[w + 8] == 0 && (y + tall < W[w + 6] || y + step > W[w + 7])) continue;
        wall_box(w);
        stand_off(y, r, tall, W[w + 8] == 0 && W[w + 7] < y + step + r ? W[w + 7] - y - r : step, 0);
    }
    if (me < 0) return;
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        if (i == me || B[b + KIND] != SOLID) continue;
        let far = B[b + REACH] + r;
        if (fabs(B[b] - way_out[0]) > far || fabs(B[b + 2] - way_out[1]) > far || B[b + 1] - far > y + tall || B[b + 1] + far < y) continue;
        let was = way_out[4];
        way_out[4] = 0;
        first_box(b);
        if (B[b + BALL] > 0) { F[12] = F[13] = F[14] = B[b + BALL] * 0.7; }
        stand_off(y, r, tall, step, 0.04); /* stays close enough to push */
        if (way_out[4] == 1) { wake(b); way_out[4] = was == 1 ? 1 : 2; } else way_out[4] = was;
    }
}
function rp_way_out(k) { return way_out[k]; }
/* Is this place inside a wall? */
function rp_inside(x, y, z) {
    if (bhigh > 0 && rb_near(x, y, z, 0.12, 0.12) == 1) return 1;
    if (nw > 0) for (let g = G[square(x, z)]; g >= 0; g = H[g * 2 + 1]) {
        let w = H[g * 2] * NW;
        let dx = x - W[w + 9], dy = y - W[w + 10], dz = z - W[w + 11];
        if (fabs(dx * W[w + 12] + dy * W[w + 13] + dz * W[w + 14]) < W[w + 21] && fabs(dx * W[w + 15] + dy * W[w + 16] + dz * W[w + 17]) < W[w + 22] && fabs(dx * W[w + 18] + dy * W[w + 19] + dz * W[w + 20]) < W[w + 23]) return 1;
    }
    return 0;
}

/* ---- Ropes ---- */
function rope_end(b, u, v, w, second) {
    for (let c = 0; c < 3; c++) {
        let at = B[b + c] + B[b + R00 + c * 3] * u + B[b + R01 + c * 3] * v + B[b + R02 + c * 3] * w;
        if (second) Q3[c] = at; else P3[c] = at;
    }
}
function rp_rope(i, j, ax, ay, az, bx, by, bz, far) {
    first_body();
    let r = 0;
    while (r < nr && R[r * NR + LONG] >= 0) r++;
    if (r == nr) { if (nr == room_r) { R = more_room(R, (room_r + 64) * NR); room_r += 64; } nr++; }
    let o = r * NR, a = i * NB, b = j * NB;
    R[o + RA] = i; R[o + RB] = j; R[o + LONG] = far;
    let dx = ax - B[a], dy = ay - B[a + 1], dz = az - B[a + 2], ex = bx - B[b], ey = by - B[b + 1], ez = bz - B[b + 2];
    for (let c = 0; c < 3; c++) { R[o + OX + c] = B[a + R00 + c] * dx + B[a + R10 + c] * dy + B[a + R20 + c] * dz; R[o + EX + c] = B[b + R00 + c] * ex + B[b + R10 + c] * ey + B[b + R20 + c] * ez; }
    wake(a); wake(b);
    return r;
}
function rp_untie(r) { R[r * NR + LONG] = -1; wake(R[r * NR + RA] * NB); wake(R[r * NR + RB] * NB); }
function rope_ends(r) { let o = r * NR; rope_end(R[o + RA] * NB, R[o + OX], R[o + OY], R[o + OZ], 0); rope_end(R[o + RB] * NB, R[o + EX], R[o + EY], R[o + EZ], 1); }
/* 0 to 2: one end, 3 to 5: the other, 6: how long, or -1 when it's gone. Ask for 0 first. */
function rp_rope_at(r, k) { if (k == 6) return R[r * NR + LONG]; if (k == 0) rope_ends(r); return k < 3 ? P3[k] : Q3[k - 3]; }
function hard_to_pull(b, rx, ry, rz, nx, ny, nz) {
    let x = ry * nz - rz * ny, y = rz * nx - rx * nz, z = rx * ny - ry * nx;
    return B[b + LIGHT] + x * (B[b + I00] * x + B[b + I01] * y + B[b + I02] * z) + y * (B[b + I01] * x + B[b + I11] * y + B[b + I12] * z) + z * (B[b + I02] * x + B[b + I12] * y + B[b + I22] * z);
}
function pull_rope(r, small) {
    let o = r * NR, a = R[o + RA] * NB, b = R[o + RB] * NB;
    let far = R[o + LONG];
    if (far < 0 || ((B[a + ASLEEP] == 1 || B[a + LIGHT] == 0) && (B[b + ASLEEP] == 1 || B[b + LIGHT] == 0))) return;
    rope_ends(r);
    let nx = Q3[0] - P3[0], ny = Q3[1] - P3[1], nz = Q3[2] - P3[2], d = sqrt(nx * nx + ny * ny + nz * nz);
    if (d < far - 0.02 || d < 0.0001) return;
    nx /= d; ny /= d; nz /= d;
    let ax = P3[0] - B[a], ay = P3[1] - B[a + 1], az = P3[2] - B[a + 2], bx = Q3[0] - B[b], by = Q3[1] - B[b + 1], bz = Q3[2] - B[b + 2];
    let vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
    let under = hard_to_pull(a, ax, ay, az, nx, ny, nz) + hard_to_pull(b, bx, by, bz, nx, ny, nz);
    if (under <= 0) return;
    let pull = (vx * nx + vy * ny + vz * nz + clamp_((d - far) * 0.25 / small, -2, 6)) / under;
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
function rp_unjoin(j) {
    let o = j * NJ;
    if (J[o + LK] == GONE) return;
    J[o + LK] = GONE;
    B[J[o + L1] + JOINED] -= 1; B[J[o + L2] + JOINED] -= 1;
    wake(J[o + L1]); wake(J[o + L2]);
}
/* V_[to] on: a way kept in the body's own ways, as it is in the world now. */
function now_(b, from, to) { for (let c = 0; c < 3; c++) V_[to + c] = B[b + R00 + c * 3] * J[from] + B[b + R01 + c * 3] * J[from + 1] + B[b + R02 + c * 3] * J[from + 2]; }
function own_(b, x, y, z, to) { for (let c = 0; c < 3; c++) J[to + c] = B[b + R00 + c] * x + B[b + R10 + c] * y + B[b + R20 + c] * z; }
/* kind, the two bodies (0 is the world), a place and an axis in the world now. */
function rp_join(kind, i, k, x, y, z, ax, ay, az) {
    first_body();
    let j = 0;
    while (j < nj && J[j * NJ + LK] != GONE) j++;
    if (j == nj) { if (nj == room_j) { J = more_room(J, (room_j + 64) * NJ); room_j += 64; } nj++; }
    let o = j * NJ, a = i * NB, b = k * NB;
    for (let c = 0; c < NJ; c++) J[o + c] = 0;
    J[o + LK] = kind; J[o + L1] = a; J[o + L2] = b; J[o + LLOW] = -1e9; J[o + LHIGH] = 1e9; J[o + LBREAK] = 1e18;
    face(a); face(b);
    let n = sqrt(ax * ax + ay * ay + az * az);
    ax /= n; ay /= n; az /= n;
    own_(a, x - B[a], y - B[a + 1], z - B[a + 2], o + LP); own_(b, x - B[b], y - B[b + 1], z - B[b + 2], o + LQ);
    own_(a, ax, ay, az, o + LX); own_(b, ax, ay, az, o + LY);
    let ux = 0, uy = 0, uz = 0;
    if (fabs(ay) > 0.7) { let m = sqrt(ay * ay + az * az); uy = -az / m; uz = ay / m; } else { let m = sqrt(ax * ax + az * az); ux = az / m; uz = -ax / m; }
    own_(a, ux, uy, uz, o + LU); own_(b, ux, uy, uz, o + LV);
    B[a + JOINED] += 1; B[b + JOINED] += 1;
    wake(a); wake(b);
    return j;
}
function rp_spring_end(j, x, y, z) { let b = J[j * NJ + L2]; own_(b, x - B[b], y - B[b + 1], z - B[b + 2], j * NJ + LQ); }
/* 0 lowest and 1 highest angle or way, 2 speed it's driven at, 3 how hard, 4 what it takes before it breaks, 5 stiffness, 6 damping, 7 length. */
function rp_joint_set(j, k, v) { let o = j * NJ; if (J[o + LLOW + k] != v) { J[o + LLOW + k] = v; if (J[o + LK] != GONE) { wake(J[o + L1]); wake(J[o + L2]); } } }
/* 0 kind (0 when it's gone), 1 the angle or how far along, 2 the force it takes now, 3 to 5 and 6 to 8: its place on each body. */
function rp_joint_at(j, k) {
    let o = j * NJ;
    if (k == 0) return J[o + LK];
    if (k == 1) return J[o + LANGLE];
    if (k == 2) return J[o + LFORCE];
    let b = J[o + (k < 6 ? L1 : L2)];
    now_(b, o + (k < 6 ? LP : LQ), 0);
    return B[b + k % 3] + V_[k % 3];
}
function rp_group(i, g) { B[i * NB + GROUP] = g; B[i * NB + JOINED] += 1; }
function spin_(b, x, y, z) {
    B[b + WX] += B[b + I00] * x + B[b + I01] * y + B[b + I02] * z; B[b + WY] += B[b + I01] * x + B[b + I11] * y + B[b + I12] * z; B[b + WZ] += B[b + I02] * x + B[b + I12] * y + B[b + I22] * z;
}
function hard_to_spin(b, x, y, z) {
    return x * (B[b + I00] * x + B[b + I01] * y + B[b + I02] * z) + y * (B[b + I01] * x + B[b + I11] * y + B[b + I12] * z) + z * (B[b + I02] * x + B[b + I12] * y + B[b + I22] * z);
}
/* phase 0: give what it took last time. 1: also take back what's wrong, a bit at a time. 2: only stop it getting worse. */
function more_(speed, off, under, was, phase) {
    if (phase == 1) return -back_share / under * (speed + clamp_(off * back_rate, -8, 8)) - back_less * was;
    return -speed / under;
}
/* Turning about n: kept between low and high, as pushes. */
function turn_row(o, slot, a, b, x, y, z, off, low, high, phase) {
    let was = J[o + LI + slot], add = was;
    if (phase > 0) {
        let under = hard_to_spin(a, x, y, z) + hard_to_spin(b, x, y, z);
        if (under <= 0) return;
        let speed = (B[b + WX] - B[a + WX]) * x + (B[b + WY] - B[a + WY]) * y + (B[b + WZ] - B[a + WZ]) * z;
        let now = clamp_(was + more_(speed, off, under, was, phase), low, high);
        J[o + LI + slot] = now; add = now - was;
    }
    spin_(a, -x * add, -y * add, -z * add); spin_(b, x * add, y * add, z * add);
}
/* Moving along n, at the places V_[0] on (from a) and V_[3] on (from b). `soft` above 0 is a spring's give. */
function way_row(o, slot, a, b, x, y, z, off, low, high, soft, phase) {
    let was = J[o + LI + slot], add = was, ax = V_[0], ay = V_[1], az = V_[2], bx = V_[3], by = V_[4], bz = V_[5];
    if (phase > 0) {
        let under = hard_to_pull(a, ax, ay, az, x, y, z) + hard_to_pull(b, bx, by, bz, x, y, z);
        if (under <= 0) return;
        let vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
        let speed = vx * x + vy * y + vz * z, go = 0;
        if (soft > 0) go = -(speed + off + soft * was) / (under + soft); else go = more_(speed, off, under, was, phase);
        let now = clamp_(was + go, low, high);
        J[o + LI + slot] = now; add = now - was;
    }
    hit(a, B[a] + ax, B[a + 1] + ay, B[a + 2] + az, -x * add, -y * add, -z * add); hit(b, B[b] + bx, B[b + 1] + by, B[b + 2] + bz, x * add, y * add, z * add);
}
/* Holds the two places together, all three ways at once. */
function hold_place(o, a, b, phase) {
    let ax = V_[0], ay = V_[1], az = V_[2], bx = V_[3], by = V_[4], bz = V_[5], x = J[o + LI], y = J[o + LI + 1], z = J[o + LI + 2];
    if (phase > 0) {
        let vx = B[b + VX] + B[b + WY] * bz - B[b + WZ] * by - B[a + VX] - B[a + WY] * az + B[a + WZ] * ay, vy = B[b + VY] + B[b + WZ] * bx - B[b + WX] * bz - B[a + VY] - B[a + WZ] * ax + B[a + WX] * az, vz = B[b + VZ] + B[b + WX] * by - B[b + WY] * bx - B[a + VZ] - B[a + WX] * ay + B[a + WY] * ax;
        let l = B[a + LIGHT] + B[b + LIGHT];
        /* How much each way gives when pushed: a table of three by three, the same across its middle. */
        let p = l, q = 0, r = 0, s = l, t = 0, u = l;
        for (let n = 0; n < 2; n++) {
            let c = n == 0 ? a : b;
            let i = n == 0 ? ax : bx, j = n == 0 ? ay : by, k = n == 0 ? az : bz;
            let A = B[c + I00], D = B[c + I01], E_ = B[c + I02], F_ = B[c + I11], G_ = B[c + I12], H_ = B[c + I22];
            p += k * k * F_ - 2 * j * k * G_ + j * j * H_; q += -k * k * D + i * k * G_ + j * k * E_ - i * j * H_; r += j * k * D - j * j * E_ - i * k * F_ + i * j * G_;
            s += k * k * A - 2 * i * k * E_ + i * i * H_; t += -j * k * A + i * k * D + i * j * E_ - i * i * G_; u += j * j * A - 2 * i * j * D + i * i * F_;
        }
        let share = 1, less = 0;
        if (phase == 1) {
            share = back_share; less = back_less;
            vx += clamp_((B[b] + bx - B[a] - ax) * back_rate, -12, 12); vy += clamp_((B[b + 1] + by - B[a + 1] - ay) * back_rate, -12, 12); vz += clamp_((B[b + 2] + bz - B[a + 2] - az) * back_rate, -12, 12);
        }
        let c1 = s * u - t * t, c2 = r * t - q * u, c3 = q * t - r * s, all = p * c1 + q * c2 + r * c3;
        if (all <= 0) return;
        let gx = -(c1 * vx + c2 * vy + c3 * vz) / all * share - less * x, gy = -(c2 * vx + (p * u - r * r) * vy + (q * r - p * t) * vz) / all * share - less * y, gz = -(c3 * vx + (q * r - p * t) * vy + (p * s - q * q) * vz) / all * share - less * z;
        J[o + LI] = x + gx; J[o + LI + 1] = y + gy; J[o + LI + 2] = z + gz;
        x = gx; y = gy; z = gz;
    }
    hit(a, B[a] + ax, B[a + 1] + ay, B[a + 2] + az, -x, -y, -z); hit(b, B[b] + bx, B[b + 1] + by, B[b + 2] + bz, x, y, z);
}
function do_joint(j, small, phase) {
    let o = j * NJ, kind = J[o + LK], a = J[o + L1], b = J[o + L2];
    if (kind == GONE || (B[a + ASLEEP] == 1 && (B[b + ASLEEP] == 1 || B[b + LIGHT] == 0)) || (B[a + LIGHT] == 0 && B[b + ASLEEP] == 1)) return;
    let most = J[o + LPOWER] * small, low = J[o + LLOW], high = J[o + LHIGH];
    if (phase != 2) { if (B[a + LIGHT] > 0) face(a); if (B[b + LIGHT] > 0) face(b); }
    now_(a, o + LP, 0); now_(b, o + LQ, 3);
    let dx = B[b] + V_[3] - B[a] - V_[0], dy = B[b + 1] + V_[4] - B[a + 1] - V_[1], dz = B[b + 2] + V_[5] - B[a + 2] - V_[2];
    if (kind == SPRING) {
        let d = sqrt(dx * dx + dy * dy + dz * dz);
        if (d < 0.001) return;
        let give = small * (J[o + LDAMP] + small * J[o + LSTIFF]), soft = give > 0 ? 1 / give : 0;
        J[o + LANGLE] = d;
        if (phase != 2 && soft > 0) way_row(o, 0, a, b, dx / d, dy / d, dz / d, (d - J[o + LLONG]) * small * J[o + LSTIFF] * soft, -1e18, 1e18, soft, phase);
        J[o + LFORCE] = fabs(J[o + LI]) / small;
        return;
    }
    now_(a, o + LX, 6); now_(b, o + LY, 9); now_(a, o + LU, 12); now_(b, o + LV, 15);
    let x = V_[6], y = V_[7], z = V_[8], ux = V_[12], uy = V_[13], uz = V_[14], wx = y * uz - z * uy, wy = z * ux - x * uz, wz = x * uy - y * ux;
    /* How b's axis leans away from a's. */
    let ex = y * V_[11] - z * V_[10], ey = z * V_[9] - x * V_[11], ez = x * V_[10] - y * V_[9];
    if (kind == BALL_JOINT) {
        let lean = atan2(sqrt(ex * ex + ey * ey + ez * ez), x * V_[9] + y * V_[10] + z * V_[11]);
        J[o + LANGLE] = lean;
        if (most > 0) { turn_row(o, 3, a, b, 1, 0, 0, 0, -most, most, phase == 1 ? 2 : phase); turn_row(o, 4, a, b, 0, 1, 0, 0, -most, most, phase == 1 ? 2 : phase); turn_row(o, 5, a, b, 0, 0, 1, 0, -most, most, phase == 1 ? 2 : phase); }
        if (lean > high && lean < 3.1) { let n = sqrt(ex * ex + ey * ey + ez * ez); turn_row(o, 7, a, b, ex / n, ey / n, ez / n, lean - high, -1e18, 0, phase); } else J[o + LI + 7] = 0;
    } else {
        let turned = atan2(x * (uy * V_[17] - uz * V_[16]) + y * (uz * V_[15] - ux * V_[17]) + z * (ux * V_[16] - uy * V_[15]), ux * V_[15] + uy * V_[16] + uz * V_[17]);
        /* The axis of one stays the axis of the other. */
        turn_row(o, 3, a, b, ux, uy, uz, ex * ux + ey * uy + ez * uz, -1e18, 1e18, phase);
        turn_row(o, 4, a, b, wx, wy, wz, ex * wx + ey * wy + ez * wz, -1e18, 1e18, phase);
        if (kind == HINGE) {
            /* Angles go on past half a turn. */
            let was = J[o + LANGLE], jump = turned - was;
            jump -= 6.283185307 * FLOOR(jump / 6.283185307 + 0.5);
            turned = was + jump;
            J[o + LANGLE] = turned;
            if (most > 0) { let goal = J[o + LMOTOR]; B[b + WX] -= x * goal; B[b + WY] -= y * goal; B[b + WZ] -= z * goal; turn_row(o, 5, a, b, x, y, z, 0, -most, most, phase == 1 ? 2 : phase); B[b + WX] += x * goal; B[b + WY] += y * goal; B[b + WZ] += z * goal; }
            if (turned < low) turn_row(o, 7, a, b, x, y, z, turned - low, 0, 1e18, phase);
            else if (turned > high) turn_row(o, 7, a, b, x, y, z, turned - high, -1e18, 0, phase);
            else J[o + LI + 7] = 0;
        } else turn_row(o, 5, a, b, x, y, z, turned, -1e18, 1e18, phase);
    }
    if (kind == SLIDE) {
        V_[0] += dx; V_[1] += dy; V_[2] += dz; /* both push at the same place */
        let along = dx * x + dy * y + dz * z;
        J[o + LANGLE] = along;
        way_row(o, 0, a, b, ux, uy, uz, dx * ux + dy * uy + dz * uz, -1e18, 1e18, 0, phase);
        way_row(o, 1, a, b, wx, wy, wz, dx * wx + dy * wy + dz * wz, -1e18, 1e18, 0, phase);
        if (most > 0) { let goal = J[o + LMOTOR]; B[b + VX] -= x * goal; B[b + VY] -= y * goal; B[b + VZ] -= z * goal; way_row(o, 2, a, b, x, y, z, 0, -most, most, 0, phase == 1 ? 2 : phase); B[b + VX] += x * goal; B[b + VY] += y * goal; B[b + VZ] += z * goal; }
        if (along < low) way_row(o, 6, a, b, x, y, z, along - low, 0, 1e18, 0, phase);
        else if (along > high) way_row(o, 6, a, b, x, y, z, along - high, -1e18, 0, 0, phase);
        else J[o + LI + 6] = 0;
    } else hold_place(o, a, b, phase);
    if (phase == 2) {
        let f = sqrt(J[o + LI] * J[o + LI] + J[o + LI + 1] * J[o + LI + 1] + J[o + LI + 2] * J[o + LI + 2]) / small;
        if (kind == FIXED) f += sqrt(J[o + LI + 3] * J[o + LI + 3] + J[o + LI + 4] * J[o + LI + 4] + J[o + LI + 5] * J[o + LI + 5]) / small * 2;
        J[o + LFORCE] = f;
        if (f > J[o + LBREAK]) rp_unjoin(j);
    }
}
/* Those joined fall asleep together, and a motor keeps them awake. */
function joints_rest() {
    for (let j = 0; j < nj; j++) {
        let o = j * NJ, a = J[o + L1], b = J[o + L2];
        if (J[o + LK] == GONE) continue;
        if (J[o + LMOTOR] != 0 && J[o + LPOWER] > 0) {
            let stuck = J[o + LANGLE] >= J[o + LHIGH] - 0.01 && J[o + LMOTOR] > 0 ? 1 : J[o + LANGLE] <= J[o + LLOW] + 0.01 && J[o + LMOTOR] < 0 ? 1 : 0;
            if (!stuck) { wake(a); wake(b); continue; }
        }
        if (B[a + LIGHT] == 0 || B[b + LIGHT] == 0) continue;
        if (B[a + ASLEEP] != B[b + ASLEEP]) { B[a + ASLEEP] = 0; B[b + ASLEEP] = 0; }
    }
}

/* ---- What's in the way ---- */
const Y_ = new Float64Array(8);
/* how far, which way the surface faces, and which body (0 the world, -1 nothing) */
function ray_box(x, y, z, dx, dy, dz, who) { /* against the box in F */
    let in_ = -1e9, out = 1e9;
    let side = 0;
    let sign = 1;
    for (let k = 0; k < 3; k++) {
        let o = (x - F[0]) * F[3 + k * 3] + (y - F[1]) * F[4 + k * 3] + (z - F[2]) * F[5 + k * 3], d = dx * F[3 + k * 3] + dy * F[4 + k * 3] + dz * F[5 + k * 3], h = F[12 + k];
        if (fabs(d) < 1e-9) { if (fabs(o) > h) return; continue; }
        let p = (-h - o) / d, q = (h - o) / d, s = -1;
        if (p > q) { let swap = p; p = q; q = swap; s = 1; }
        if (p > in_) { in_ = p; side = k; sign = s; }
        if (q < out) out = q;
    }
    if (in_ > out || in_ < 0 || in_ >= Y_[0]) return;
    Y_[0] = in_; Y_[1] = F[3 + side * 3] * sign; Y_[2] = F[4 + side * 3] * sign; Y_[3] = F[5 + side * 3] * sign; Y_[4] = who;
}
function rp_ray(x, y, z, dx, dy, dz, far, skip) { /* dx, dy, dz: length 1 */
    Y_[0] = far; Y_[1] = 0; Y_[2] = 1; Y_[3] = 0; Y_[4] = -1;
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        if (i == skip || B[b + KIND] == NOTHING || (skip > 0 && B[b + GROUP] > 0 && B[b + GROUP] == B[skip * NB + GROUP])) continue;
        let ox = B[b] - x, oy = B[b + 1] - y, oz = B[b + 2] - z, r = B[b + REACH];
        if (B[b + KIND] == WALKER) { oy += B[b + HH] / 2; r = B[b + HH]; }
        let along = ox * dx + oy * dy + oz * dz, off = ox * ox + oy * oy + oz * oz - along * along;
        if (off > r * r || along < -r || along - r > Y_[0]) continue;
        if (B[b + BALL] > 0 && B[b + KIND] == SOLID) {
            let t = along - sqrt(r * r - off);
            if (t < 0 || t >= Y_[0]) continue;
            Y_[0] = t; Y_[1] = (dx * t - ox) / r; Y_[2] = (dy * t - oy) / r; Y_[3] = (dz * t - oz) / r; Y_[4] = i;
            continue;
        }
        first_box(b);
        if (B[b + KIND] == WALKER) { F[1] += B[b + HH] / 2; F[12] = F[14] = B[b + BALL] * 0.8; F[13] = B[b + HH] / 2; }
        ray_box(x, y, z, dx, dy, dz, i);
    }
    /* Walls, square by square. Each is kept in all the squares it's near, so steps of 4 metres miss none. */
    let last = -1;
    let flat = sqrt(dx * dx + dz * dz), step = flat > 0.001 ? 4 / flat : 1e9;
    if (nw > 0) for (let t = 0; t < Y_[0] + step; t += step) {
        let q = square(x + dx * t, z + dz * t);
        if (q != last) for (let g = G[q]; g >= 0; g = H[g * 2 + 1]) { wall_box(H[g * 2] * NW); ray_box(x, y, z, dx, dy, dz, 0); }
        last = q;
    }
    if (bhigh > 0) {
        if (rb_ray(x, y, z, dx, dy, dz, Y_[0]) != 0 && hit_[6] < Y_[0]) { Y_[0] = hit_[6]; for (let c = 0; c < 3; c++) Y_[1 + c] = hit_[3 + c] - hit_[c]; Y_[4] = 0; }
        return;
    }
    /* The ground: on in steps until under it, then closer in. */
    if (cells == 0 && dy >= 0) return;
    let low = 0, t = 0, pace = clamp_(land_gap / 2, 0.25, 2);
    if (y < ground(x, z)) return;
    while (t < Y_[0]) {
        low = t; t += pace;
        if (t > Y_[0]) t = Y_[0];
        let px = x + dx * t, pz = z + dz * t;
        if (y + dy * t < ground(px, pz)) {
            for (let k = 0; k < 14; k++) { let mid = (low + t) / 2; if (y + dy * mid < ground(x + dx * mid, z + dz * mid)) t = mid; else low = mid; }
            px = x + dx * t; pz = z + dz * t;
            let nx = (ground(px - 0.3, pz) - ground(px + 0.3, pz)) / 0.6, nz = (ground(px, pz - 0.3) - ground(px, pz + 0.3)) / 0.6, n = sqrt(1 + nx * nx + nz * nz);
            Y_[0] = t; Y_[1] = nx / n; Y_[2] = 1 / n; Y_[3] = nz / n; Y_[4] = 0;
            return;
        }
        if (dy > 0 && y + dy * t > 1000) return;
        pace *= 1.03;
    }
}
function rp_ray_hit(k) { return Y_[k]; }

/* ---- Cars: a body on four springs, with tyres that grip ---- */
function rp_car(i, across, low, front, back) {
    let c = 0;
    while (c < nk && K[c * NC + BODY] >= 0) c++;
    if (c == nk) { if (nk == room_k) { K = more_room(K, (room_k + 32) * NC); room_k += 32; } nk++; }
    let o = c * NC;
    for (let k = 0; k < NC; k++) K[o + k] = 0;
    K[o + BODY] = i; K[o + DRIVEN] = 10; K[o + TOP] = 26; K[o + POWER] = 11; K[o + HOLD] = 1.5; K[o + BETWEEN] = front - back;
    for (let k = 0; k < 4; k++) { K[o + SPOTS + k * 3] = k % 2 == 0 ? -across : across; K[o + SPOTS + k * 3 + 1] = low; K[o + SPOTS + k * 3 + 2] = k < 2 ? front : back; }
    B[i * NB + CAR] = c;
    return c;
}
function rp_drive(c, gas, wheel, braking, top, power, hold) {
    let o = c * NC;
    K[o + GAS] = gas; K[o + WHEEL] = wheel; K[o + BRAKING] = braking; K[o + DRIVEN] = 0; K[o + TOP] = top; K[o + POWER] = power; K[o + HOLD] = hold;
    if (gas != 0 || B[K[o + BODY] * NB + ASLEEP] == 0) wake(K[o + BODY] * NB);
}
function rp_car_at(c, k) { return K[c * NC + k]; }
let turn_about = 0;
function drive_car(b, c, small) {
    let fx = B[b + R02], fy = B[b + R12], fz = B[b + R22], sx = B[b + R00], sy = B[b + R10], sz = B[b + R20], ux = B[b + R01], uy = B[b + R11], uz = B[b + R21];
    let ahead = B[b + VX] * fx + B[b + VY] * fy + B[b + VZ] * fz, aside = B[b + VX] * sx + B[b + VY] * sy + B[b + VZ] * sz, quick = fabs(ahead);
    K[c + AHEAD] = ahead; K[c + ASIDE] = aside; K[c + DOWN] = 0;
    if (uy < 0.3) return;
    /* How sharp it turns at this speed. */
    let bend = clamp_(quick / 5, 0, 1) * 2.1 / (1 + quick * 0.045), braking = K[c + BRAKING];
    let turn = -K[c + WHEEL] * clamp_(atan2(K[c + BETWEEN] * bend, clamp_(quick, 1.5, 100)) * (braking ? 1.25 : 1), 0.05, 0.62);
    let st = sin(turn), ct = cos(turn), share = B[b + WEIGHT] / 4, gas = K[c + GAS];
    turn_about = 3 - turn_about; /* left wheels first, then right ones, so it runs straight */
    for (let n = 0; n < 4; n++) {
        let i = turn_about == 0 ? n : n % 2 == 0 ? n + 1 : n - 1;
        let u = K[c + SPOTS + i * 3], v = K[c + SPOTS + i * 3 + 1], w = K[c + SPOTS + i * 3 + 2];
        let rx = sx * u + ux * v + fx * w, ry = sy * u + uy * v + fy * w, rz = sz * u + uz * v + fz * w, px = B[b] + rx, py = B[b + 1] + ry, pz = B[b + 2] + rz;
        let in_ = (built(px, py + 0.45, pz) - py) * uy;
        K[c + DIPS + i] = clamp_(in_, -SAG, 0.2);
        if (in_ < -SAG) continue;
        K[c + DOWN] += 1;
        let vx = B[b + VX] + B[b + WY] * rz - B[b + WZ] * ry, vy = B[b + VY] + B[b + WZ] * rx - B[b + WX] * rz, vz = B[b + VZ] + B[b + WX] * ry - B[b + WY] * rx;
        /* The spring, and what stops it bouncing on. */
        let sink = -(vx * ux + vy * uy + vz * uz), press_ = PULL * (1 + clamp_(in_, -1, 0.22) / SAG) + sink * 9;
        if (in_ > 0.22) press_ += (in_ - 0.22) * 500 + clamp_(sink, 0, 30) * 40;
        let load = clamp_(press_, 0, PULL * 14) * share * small;
        /* Along and across the wheel: the front ones are steered. */
        let s = i < 2 ? st : 0, k = i < 2 ? ct : 1;
        let wx = fx * k + sx * s, wy = fy * k + sy * s, wz = fz * k + sz * s, ax = sx * k - fx * s, ay = sy * k - fy * s, az = sz * k - fz * s;
        let along = vx * wx + vy * wy + vz * wz, across = vx * ax + vy * ay + vz * az, go = 0;
        if (K[c + DRIVEN] > 0.3) go = clamp_(-along * 4, -6, 6);
        else if (gas * ahead < -0.3) go = gas * K[c + POWER] * 2.4;
        else if (gas != 0) go = gas * K[c + POWER] * clamp_(1 - quick / (gas > 0 ? K[c + TOP] : K[c + TOP] * 0.35), 0, 1);
        else go = -along * 0.35;
        if (braking) go = i > 1 ? -clamp_(along * 3, -11, 11) : go * 0.4;
        let fore = go * share * small, side = -across * share * clamp_(small * 42, 0, 0.55), most = load * K[c + HOLD] * (braking && i > 1 ? 0.42 : 1), asked = sqrt(fore * fore + side * side);
        if (asked > most) { fore *= most / asked; side *= most / asked; }
        hit(b, px, py, pz, ux * load, uy * load, uz * load);
        /* The tyres push nearer its middle than real ones, so it leans but rarely rolls. */
        let lift = -v * 0.7;
        hit(b, px + ux * lift, py + uy * lift, pz + uz * lift, wx * fore + ax * side, wy * fore + ay * side, wz * fore + az * side);
    }
    let slow = (quick * 0.0012 + K[c + FLOOD]) * small;
    B[b + VX] -= B[b + VX] * slow; B[b + VZ] -= B[b + VZ] * slow;
}
function mind_car(b, c, dt) {
    K[c + DRIVEN] += dt;
    let sea = bhigh > 0 ? rb_wet(B[b], B[b + 1], B[b + 2]) : sea_y;
    K[c + FLOOD] = clamp_((sea - (B[b + 1] + K[c + SPOTS + 1]) - 0.12) * 4, 0, 5);
    if (K[c + DOWN] > 0) { K[c + OVER] = 0; B[b + WY] -= B[b + WY] * 1.1 * dt; return; }
    /* In the air it levels out a bit, and on its roof or side it gets back up. */
    B[b + WX] -= B[b + WX] * 1.2 * dt; B[b + WZ] -= B[b + WZ] * 1.2 * dt;
    if (B[b + R11] > 0.55 || fabs(B[b + VX]) + fabs(B[b + VY]) + fabs(B[b + VZ]) > 2.5) { K[c + OVER] = 0; return; }
    K[c + OVER] += dt;
    if (K[c + OVER] < 1.4) return;
    let turn = atan2(B[b + R02], B[b + R22]);
    rp_place(FLOOR(b / NB), B[b], B[b + 1] + 0.9, B[b + 2], turn, 0, 0);
    B[b + WX] = B[b + WY] = B[b + WZ] = 0; K[c + OVER] = 0;
}

/* ---- One picture's worth ---- */
function settle(b, dt) {
    let slow = 1 - (B[b + BALL] > 0 ? 0.85 : 0.35) * dt;
    for (let k = 0; k < 3; k++) B[b + WX + k] *= slow;
    if (fabs(B[b]) > edge_) { B[b] = clamp_(B[b], -edge_, edge_); B[b + VX] = 0; }
    if (fabs(B[b + 2]) > edge_) { B[b + 2] = clamp_(B[b + 2], -edge_, edge_); B[b + VZ] = 0; }
    let low = bhigh > 0 ? 0 : ground(B[b], B[b + 2]);
    if (B[b + 1] < low - 0.2) { B[b + 1] = low + B[b + HH]; B[b + VY] = 0; } /* it got under the ground somehow */
    face(b);
    let calm = 0;
    for (let k = 0; k < 3; k++) calm += B[b + VX + k] * B[b + VX + k] + B[b + WX + k] * B[b + WX + k] * 0.3;
    if (calm > 0.02 || (B[b + CAR] >= 0 && K[B[b + CAR] * NC + DRIVEN] < 1)) { B[b + STILL] = 0; return; }
    B[b + STILL] += dt;
    if (B[b + STILL] < 0.6) return;
    B[b + ASLEEP] = 1;
    for (let k = 0; k < 6; k++) B[b + VX + k] = 0;
}
function rp_step(dt) {
    if (nb < 2) return;
    let small = dt / STEPS;
    /* As stiff as these small steps allow, and far from swinging. */
    let omega = 6.2832 * clamp_(0.25 / small, 5, 60), a1 = 20 + small * omega, a2 = small * omega * a1;
    back_rate = omega / a1; back_share = a2 / (1 + a2); back_less = 1 / (1 + a2);
    let awake = 0;
    for (let i = 1; i < nb; i++) {
        let b = i * NB;
        B[b + BUMP] = 0; B[b + HITV] = 0;
        if (B[b + KIND] != SOLID || B[b + ASLEEP] == 1) continue;
        if (bhigh > 0 && there(FLOOR(B[b]) >> 4, FLOOR(B[b + 2]) >> 4) == 0) { B[b + ASLEEP] = 1; continue; } /* far off, it waits */
        awake++;
        for (let k = 0; k < 6; k++) B[b + GX + k] = 0;
        if (B[b + CAR] >= 0) mind_car(b, B[b + CAR] * NC, dt);
        if (sea_y > -999 || bhigh > 0) swim(b, dt);
    }
    if (awake == 0) { nt = 0; return; }
    find_touches(dt);
    for (let s = 0; s < STEPS; s++) {
        for (let i = 1; i < nb; i++) {
            let b = i * NB;
            if (B[b + KIND] != SOLID || B[b + ASLEEP] == 1) continue;
            B[b + VY] -= PULL * small;
            if (B[b + CAR] >= 0) drive_car(b, B[b + CAR] * NC, small);
        }
        for (let r = 0; r < nr; r++) pull_rope(r, small);
        for (let k = 0; k < nt; k++) { let t = k * NT; shove(t, T[t + TA], T[t + TB], T[t + JN], T[t + JS], T[t + JU]); }
        for (let j = 0; j < nj; j++) do_joint(j, small, 0);
        for (let j = 0; j < nj; j++) do_joint(j, small, 1);
        for (let k = 0; k < nt; k++) { let t = k * NT; press(t, T[t + TA], T[t + TB], small, 1); }
        for (let i = 1; i < nb; i++) {
            let b = i * NB;
            if (B[b + KIND] != SOLID) continue;
            if (B[b + ASLEEP] == 0) move(b, small);
            else if (B[b + HELD] == 0) for (let k = 0; k < 6; k++) B[b + VX + k] = 0; /* asleep, it's as good as a wall */
        }
        for (let j = 0; j < nj; j++) do_joint(j, small, 2);
        for (let k = 0; k < nt; k++) { let t = k * NT; press(t, T[t + TA], T[t + TB], small, 0); }
    }
    for (let k = 0; k < nt; k++) {
        let t = k * NT, a = T[t + TA], b = T[t + TB];
        let speed = -T[t + CLOSING];
        if (T[t + JN] <= 0 || speed <= 0) continue;
        if (B[a + KIND] == WALKER) {
            let v = -(B[b + VX] * T[t + NX] + B[b + VZ] * T[t + NZ]);
            if (v > B[a + HITV]) { B[a + HITV] = v; B[a + HITX] = -T[t + NX]; B[a + HITZ] = -T[t + NZ]; }
            continue;
        }
        if (speed > 1 && T[t + SPRINGY] > 0) { /* it comes back as fast as it bounces */
            let now = 0;
            for (let c = 0; c < 3; c++) now += T[t + NX + c] * (B[b + VX + c] - B[a + VX + c]) + B[b + WX + c] * T[t + B1 + c] - B[a + WX + c] * T[t + A1 + c];
            if (now < T[t + SPRINGY] * speed) shove(t, a, b, T[t + NM] * (T[t + SPRINGY] * speed - now), 0, 0);
        }
        if (speed > B[a + BUMP]) B[a + BUMP] = speed;
        if (speed > B[b + BUMP]) B[b + BUMP] = speed;
    }
    for (let i = 1; i < nb; i++) if (B[i * NB + KIND] == SOLID && B[i * NB + ASLEEP] == 0) settle(i * NB, dt);
    joints_rest();
}
function rp_count(what) { /* 0 touches, 1 bodies that are awake */
    if (what == 0) return nt;
    let n = 0;
    for (let i = 1; i < nb; i++) if (B[i * NB + KIND] == SOLID && B[i * NB + ASLEEP] == 0) n++;
    return n;
}
function rb_put(x, y, z, k) { rb_write(x, y, z, k); rb_relight(x, z); wake_near(x + 0.5, y + 0.5, z + 0.5, 1.2); }
function rp_clear() { nb = 1; nt = 0; nl = 0; nk = 0; nr = 0; nj = 0; nw = 0; ng = 0; cells = 0; bhigh = 0; sea_y = -1000; edge_ = 1e9; if (G) for (let i = 0; i < HASH; i++) G[i] = -1; }
