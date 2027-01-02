// Made from models.h by tools/physics.rv: change that one, not this.
const sqrt = Math.sqrt, fabs = Math.abs, sin = Math.sin, acos = Math.acos, atan2 = Math.atan2, floor = Math.floor;
const rm_files = [];
let MD = null;
const more_floats = (old, n) => { const big = new Float32Array(n); if (old) big.set(old); return big; };
const more_keys = (old, n) => { const big = new Float64Array(n); if (old) big.set(old); return big; };
const more_order = (old, n) => { const big = new Int32Array(n); if (old) big.set(old); return big; };
function rm_open(path) {
  let all = null;
  if (typeof document === "undefined") { try { all = new Uint8Array(process.getBuiltinModule("fs").readFileSync(path)); } catch (e) { return -1; } }
  else {
    try {
      const ask = new XMLHttpRequest();
      ask.open("GET", path, false); ask.overrideMimeType("text/plain; charset=x-user-defined"); ask.send();
      if (ask.status !== 200) return -1;
      const words = ask.responseText; all = new Uint8Array(words.length);
      for (let i = 0; i < all.length; i++) all[i] = words.charCodeAt(i);
    } catch (e) { return -1; }
  }
  return rm_files.push({ at: all, n: all.length, view: new DataView(all.buffer) }) - 1;
}
function rm_close(file) { rm_files[file] = { at: new Uint8Array(0), n: 0, view: null }; }
function rm_text(file, at, n) { return new TextDecoder().decode(rm_files[file].at.subarray(at, at + n)); }
function rm_byte(file, at) { return at >= 0 && at < rm_files[file].n ? rm_files[file].at[at] : -1; }
function rm_length(file) { return rm_files[file].n; }
function rm_pick(file) { MD = rm_files[file].view; }
function rm_get(at, type) {
  switch (type) {
    case 5120: return MD.getInt8(at);
    case 5121: return MD.getUint8(at);
    case 5122: return MD.getInt16(at, true);
    case 5123: return MD.getUint16(at, true);
    case 5125: return MD.getUint32(at, true);
    default: { const f = MD.getFloat32(at, true); return isFinite(f) ? f : 0; }
  }
}
globalThis.rove_models = () => ({ MV, MI, MP, file: (i) => rm_files[i].at, ends: (i) => [rm_start(i, 3), rm_end(i, 3), rm_start(i, 4), rm_end(i, 4)] });

/* A corner: place, normal, colour, glow and look, like every other shape's.
 * Then where it is in its picture, how rough and how metal it is, the four
 * pictures it wears, and the four bones it follows with how much. */
const CORNER = 27;
const PLACE = 0;
const NORMAL = 3;
const PAINT = 6;
const GLOWS = 9;
const LOOK_ = 10;
const SPOT = 11;
const ROUGH = 13;
const METAL = 14;
const WEARS = 15;
const BONES = 19;
const PULLS = 23;
/* A node: its parent, how it stands at rest, how it stands now and in the other movement, and where that is in the model. */
const NODE = 44;
const UNDER = 0;
const REST = 1;
const NOW = 11;
const OTHER = 21;
const WHERE = 31;
const BONE = 13;
const CLIP = 3;
const TRACK = 6;
const MODEL = 11;

let MV = null, MP = null;
let MI = null;
let MN = null, MB = null, MC = null, MT = null, MK = null, MM = null;
let mv = 0, mi = 0, mn = 0, mb = 0, mc = 0, mt = 0, mk = 0, mm = 0;
let mv_room = 0, mi_room = 0, mn_room = 0, mb_room = 0, mc_room = 0, mt_room = 0, mk_room = 0, mm_room = 0, mp_room = 0;
const LOW = new Float64Array(3), HIGH = new Float64Array(3);

/* Starts a model. What's added after this is its own. */
function rm_model() {
    if (mm == mm_room) { mm_room = mm_room * 2 + 16; MM = more_keys(MM, mm_room * MODEL); }
    let o = mm * MODEL;
    MM[o] = mn; MM[o + 1] = mb; MM[o + 2] = mc; MM[o + 3] = mv; MM[o + 4] = mi;
    MM[o + 5] = 1; MM[o + 6] = 0; MM[o + 7] = 0; MM[o + 8] = 0; MM[o + 9] = 0; MM[o + 10] = 1;
    mm++;
    return mm - 1;
}
/* How big it is in the game, which way round, and what goes to the middle. */
function rm_fit(model, size, x, y, z, turn) { let o = model * MODEL; MM[o + 5] = size; MM[o + 6] = x; MM[o + 7] = y; MM[o + 8] = z; MM[o + 9] = sin(turn); MM[o + 10] = sin(turn + 1.5707963267948966); }

function rm_node(under) {
    if (mn == mn_room) { mn_room = mn_room * 2 + 64; MN = more_keys(MN, mn_room * NODE); }
    let o = mn * NODE;
    for (let k = 0; k < NODE; k++) MN[o + k] = 0;
    MN[o + UNDER] = under;
    MN[o + REST + 6] = 1; MN[o + REST + 7] = 1; MN[o + REST + 8] = 1; MN[o + REST + 9] = 1;
    mn++;
    return mn - 1;
}
/* what: 0 to 2 place, 3 to 6 turn (a quaternion), 7 to 9 size */
function rm_rest(node, what, value) { MN[node * NODE + REST + what] = value; }
/* The same from a matrix, by columns. */
const MX = new Float64Array(16);
function rm_cell(i, value) { MX[i] = value; }
function rm_rest_matrix(node) {
    let o = node * NODE + REST;
    for (let c = 0; c < 3; c++) {
        MN[o + c] = MX[12 + c];
        let far = sqrt(MX[c * 4] * MX[c * 4] + MX[c * 4 + 1] * MX[c * 4 + 1] + MX[c * 4 + 2] * MX[c * 4 + 2]);
        if (c == 0 && MX[0] * (MX[5] * MX[10] - MX[6] * MX[9]) - MX[4] * (MX[1] * MX[10] - MX[2] * MX[9]) + MX[8] * (MX[1] * MX[6] - MX[2] * MX[5]) < 0) far = 0 - far;
        MN[o + 7 + c] = far;
        for (let r = 0; r < 3; r++) MX[c * 4 + r] = far == 0 ? 0 : MX[c * 4 + r] / far;
    }
    let t = MX[0] + MX[5] + MX[10], x = 0, y = 0, z = 0, w = 1;
    if (t > 0) { let s = sqrt(t + 1) * 2; w = s / 4; x = (MX[6] - MX[9]) / s; y = (MX[8] - MX[2]) / s; z = (MX[1] - MX[4]) / s; }
    else if (MX[0] > MX[5] && MX[0] > MX[10]) { let s = sqrt(1 + MX[0] - MX[5] - MX[10]) * 2; w = (MX[6] - MX[9]) / s; x = s / 4; y = (MX[4] + MX[1]) / s; z = (MX[8] + MX[2]) / s; }
    else if (MX[5] > MX[10]) { let s = sqrt(1 + MX[5] - MX[0] - MX[10]) * 2; w = (MX[8] - MX[2]) / s; x = (MX[4] + MX[1]) / s; y = s / 4; z = (MX[9] + MX[6]) / s; }
    else { let s = sqrt(1 + MX[10] - MX[0] - MX[5]) * 2; w = (MX[1] - MX[4]) / s; x = (MX[8] + MX[2]) / s; y = (MX[9] + MX[6]) / s; z = s / 4; }
    MN[o + 3] = x; MN[o + 4] = y; MN[o + 5] = z; MN[o + 6] = w;
}

/* True when `n` rows of `wide` numbers fit in the file from `at`. */
function rm_size(type) { return type < 5122 ? 1 : type < 5125 ? 2 : 4; }
function rm_fits(file, at, stride, n, wide, type) { return at >= 0 && stride >= 0 && n >= 1 && at + stride * (n - 1) + wide * rm_size(type) <= rm_length(file) ? 1 : 0; }
function rm_number(at, type, whole) {
    let v = rm_get(at, type);
    if (whole == 1) {
        if (type == 5121) return v / 255;
        if (type == 5123) return v / 65535;
        if (type == 5120) return v < -127 ? -1 : v / 127;
        if (type == 5122) return v < -32767 ? -1 : v / 32767;
    }
    return v;
}

/* A bone: the node it follows, and what takes a corner to that node (16 numbers at `at`; below 0, nothing does). */
function rm_bone(node, at) {
    if (mb == mb_room) { mb_room = mb_room * 2 + 64; MB = more_keys(MB, mb_room * BONE); }
    let o = mb * BONE;
    MB[o] = node;
    for (let r = 0; r < 3; r++) for (let c = 0; c < 4; c++) MB[o + 1 + r * 4 + c] = at < 0 ? (r == c ? 1 : 0) : rm_get(at + (c * 4 + r) * 4, 5126);
    mb++;
    return mb - 1;
}

/* ---- Movements ---- */
function rm_clip() {
    if (mc == mc_room) { mc_room = mc_room * 2 + 16; MC = more_keys(MC, mc_room * CLIP); }
    MC[mc * CLIP] = mt; MC[mc * CLIP + 1] = 0; MC[mc * CLIP + 2] = 0;
    mc++;
    return mc - 1;
}
/* What one node does in the newest clip. way: 0 place, 1 turn, 2 size. bend: 0 straight, 1 steps, 2 curves. */
function rm_track(node, way, n, bend, times, tgap, values, vgap, type, whole) {
    if (mt == mt_room) { mt_room = mt_room * 2 + 64; MT = more_keys(MT, mt_room * TRACK); }
    let wide = way == 1 ? 4 : 3, rows = bend == 2 ? n * 3 : n;
    while (mk + n + rows * wide > mk_room) { mk_room = mk_room * 2 + 4096; MK = more_keys(MK, mk_room); }
    let o = mt * TRACK;
    MT[o] = node; MT[o + 1] = way; MT[o + 2] = mk; MT[o + 3] = n; MT[o + 4] = bend; MT[o + 5] = wide;
    for (let i = 0; i < n; i++) MK[mk + i] = rm_get(times + i * tgap, 5126);
    for (let i = 0; i < rows; i++) for (let k = 0; k < wide; k++) MK[mk + n + i * wide + k] = rm_number(values + i * vgap + k * rm_size(type), type, whole);
    if (MK[mk + n - 1] > MC[(mc - 1) * CLIP + 2]) MC[(mc - 1) * CLIP + 2] = MK[mk + n - 1];
    mk += n + rows * wide;
    mt++;
    MC[(mc - 1) * CLIP + 1] = MC[(mc - 1) * CLIP + 1] + 1;
}
function rm_clip_time(clip) { return MC[clip * CLIP + 2]; }

/* Two turns mixed: the short way round. */
function mix_turns(o, bx, by, bz, bw, share) {
    let d = MN[o] * bx + MN[o + 1] * by + MN[o + 2] * bz + MN[o + 3] * bw, a = 1 - share, b = share;
    if (fabs(d) < 0.995) { let far = acos(fabs(d)), s = sin(far); a = sin(far * (1 - share)) / s; b = sin(far * share) / s; }
    if (d < 0) b = 0 - b;
    let x = MN[o] * a + bx * b, y = MN[o + 1] * a + by * b, z = MN[o + 2] * a + bz * b, w = MN[o + 3] * a + bw * b, n = sqrt(x * x + y * y + z * z + w * w);
    if (n == 0) { w = 1; n = 1; }
    MN[o] = x / n; MN[o + 1] = y / n; MN[o + 2] = z / n; MN[o + 3] = w / n;
}
function play_clip(clip, t) {
    let first = (MC[clip * CLIP]), count = (MC[clip * CLIP + 1]);
    for (let q = first; q < first + count; q++) {
        let o = q * TRACK, at = (MT[o + 2]), n = (MT[o + 3]), bend = (MT[o + 4]), wide = (MT[o + 5]), way = (MT[o + 1]);
        let to = (MT[o]) * NODE + NOW + (way == 0 ? 0 : way == 1 ? 3 : 7);
        let low = 0, high = n - 1;
        while (high - low > 1) { let mid = (low + high) >> 1; if (MK[at + mid] <= t) low = mid; else high = mid; }
        let gap = MK[at + high] - MK[at + low], share = gap > 0 ? (t - MK[at + low]) / gap : 0;
        if (share < 0) share = 0;
        if (share > 1) share = 1;
        if (bend == 1) share = share < 1 ? 0 : 1;
        let v = at + n, a = v + low * wide, b = v + high * wide;
        if (bend == 2) {
            a = v + (low * 3 + 1) * wide; b = v + (high * 3 + 1) * wide;
            let s2 = share * share, s3 = s2 * share;
            for (let k = 0; k < wide; k++) MN[to + k] = (2 * s3 - 3 * s2 + 1) * MK[a + k] + gap * (s3 - 2 * s2 + share) * MK[a + wide + k] + (3 * s2 - 2 * s3) * MK[b + k] + gap * (s3 - s2) * MK[b - wide + k];
            if (way == 1) mix_turns(to, MN[to], MN[to + 1], MN[to + 2], MN[to + 3], 0);
        } else {
            for (let k = 0; k < wide; k++) MN[to + k] = way == 1 ? MK[a + k] : MK[a + k] + (MK[b + k] - MK[a + k]) * share;
            if (way == 1) mix_turns(to, MK[b], MK[b + 1], MK[b + 2], MK[b + 3], share);
        }
    }
}
function model_end(model, what) { return model + 1 < mm ? (MM[(model + 1) * MODEL + what]) : what == 0 ? mn : what == 1 ? mb : what == 2 ? mc : what == 3 ? mv : mi; }
function stand_nodes(model) {
    let o = model * MODEL, first = (MM[o]), end = model_end(model, 0);
    let sn = MM[o + 9], cs = MM[o + 10], big = MM[o + 5];
    for (let i = first; i < end; i++) {
        let q = i * NODE, n = q + NOW, w = q + WHERE, up = (MN[q + UNDER]);
        let x = MN[n + 3], y = MN[n + 4], z = MN[n + 5], s = MN[n + 6], a = MN[n + 7], b = MN[n + 8], c = MN[n + 9];
        MX[0] = (1 - 2 * (y * y + z * z)) * a; MX[1] = 2 * (x * y - z * s) * b; MX[2] = 2 * (x * z + y * s) * c; MX[3] = MN[n];
        MX[4] = 2 * (x * y + z * s) * a; MX[5] = (1 - 2 * (x * x + z * z)) * b; MX[6] = 2 * (y * z - x * s) * c; MX[7] = MN[n + 1];
        MX[8] = 2 * (x * z - y * s) * a; MX[9] = 2 * (y * z + x * s) * b; MX[10] = (1 - 2 * (x * x + y * y)) * c; MX[11] = MN[n + 2];
        if (up >= 0) {
            let p = up * NODE + WHERE;
            for (let r = 0; r < 3; r++) for (let k = 0; k < 4; k++) MN[w + r * 4 + k] = MN[p + r * 4] * MX[k] + MN[p + r * 4 + 1] * MX[4 + k] + MN[p + r * 4 + 2] * MX[8 + k] + (k == 3 ? MN[p + r * 4 + 3] : 0);
        } else {
            MX[3] -= MM[o + 6]; MX[7] -= MM[o + 7]; MX[11] -= MM[o + 8];
            for (let k = 0; k < 4; k++) { MN[w + k] = (cs * MX[k] + sn * MX[8 + k]) * big; MN[w + 4 + k] = MX[4 + k] * big; MN[w + 8 + k] = (cs * MX[8 + k] - sn * MX[k]) * big; }
        }
    }
}
/* How the model stands: `a` at ta seconds, over to `b` by `share`. -1 is at rest. Its bones go to MP from `slot` on. */
function rm_pose(model, a, ta, b, tb, share, slot) {
    let o = model * MODEL, first = (MM[o]), end = model_end(model, 0), bone = (MM[o + 1]), bones = model_end(model, 1) - bone;
    for (let i = first; i < end; i++) for (let k = 0; k < 10; k++) MN[i * NODE + NOW + k] = MN[i * NODE + REST + k];
    if (share > 0 && b >= 0) {
        play_clip(b, tb);
        if (share < 1) {
            for (let i = first; i < end; i++) for (let k = 0; k < 10; k++) { MN[i * NODE + OTHER + k] = MN[i * NODE + NOW + k]; MN[i * NODE + NOW + k] = MN[i * NODE + REST + k]; }
            if (a >= 0) play_clip(a, ta);
            for (let i = first; i < end; i++) {
                let n = i * NODE + NOW, p = i * NODE + OTHER;
                for (let k = 0; k < 10; k++) if (k < 3 || k > 6) MN[n + k] += (MN[p + k] - MN[n + k]) * share;
                mix_turns(n + 3, MN[p + 3], MN[p + 4], MN[p + 5], MN[p + 6], share);
            }
        }
    } else if (a >= 0) play_clip(a, ta);
    stand_nodes(model);
    if ((slot + bones) * 12 > mp_room) { mp_room = (slot + bones) * 24 + 12288; mp_room -= mp_room % 4096; MP = more_floats(MP, mp_room); }
    for (let i = 0; i < bones; i++) {
        let q = (bone + i) * BONE, w = (MB[q]) * NODE + WHERE, out = (slot + i) * 12;
        for (let r = 0; r < 3; r++) for (let k = 0; k < 4; k++) MP[out + r * 4 + k] = MN[w + r * 4] * MB[q + 1 + k] + MN[w + r * 4 + 1] * MB[q + 5 + k] + MN[w + r * 4 + 2] * MB[q + 9 + k] + (k == 3 ? MN[w + r * 4 + 3] : 0);
    }
}
function rm_bones(model) { return model_end(model, 1) - (MM[model * MODEL + 1]); }
/* Where a node is now, in the model: what 0 to 2 its place, 3 its turn. After rm_pose. */
function rm_node_at(node, what) { return MN[node * NODE + WHERE + what * 4 + 3]; }

/* ---- Corners ---- */

/* Room for `n` corners, all plain. Gives back the first. */
function rm_corners(n, r, g, b, glow, look, rough, metal) {
    if (mv + n > mv_room) { mv_room = mv_room * 2 + n; MV = more_floats(MV, mv_room * CORNER); }
    for (let i = mv; i < mv + n; i++) {
        let o = i * CORNER;
        for (let k = 0; k < CORNER; k++) MV[o + k] = 0;
        MV[o + PAINT] = r; MV[o + PAINT + 1] = g; MV[o + PAINT + 2] = b; MV[o + GLOWS] = glow; MV[o + LOOK_] = look;
        MV[o + ROUGH] = rough; MV[o + METAL] = metal;
    }
    mv += n;
    return mv - n;
}
function rm_wear(first, a, b, c, d) {
    for (let i = first; i < mv; i++) { let o = i * CORNER + WEARS; MV[o] = a; MV[o + 1] = b; MV[o + 2] = c; MV[o + 3] = d; }
}
/* Fills `wide` numbers of each corner from `first` on. how: 0 puts them there, 1 multiplies. */
function rm_fill(first, field, wide, at, stride, type, whole, how) {
    for (let i = first; i < mv; i++) for (let k = 0; k < wide; k++) {
        let v = rm_number(at + (i - first) * stride + k * rm_size(type), type, whole);
        MV[i * CORNER + field + k] = (how == 1 ? MV[i * CORNER + field + k] * v : v);
    }
}
/* Moves the places in the picture, as KHR_texture_transform says. */
function rm_spots(first, x, y, sx, sy, turn) {
    let s = sin(turn), c = sin(turn + 1.5707963267948966);
    for (let i = first; i < mv; i++) { let o = i * CORNER + SPOT; let u = MV[o] * sx, v = MV[o + 1] * sy; MV[o] = (x + c * u + s * v); MV[o + 1] = (y + c * v - s * u); }
}
function add_order(a) { if (mi == mi_room) { mi_room = mi_room * 2 + 4096; MI = more_order(MI, mi_room); } MI[mi] = a; mi++; }
/* The triangles: shape 4 is one after another, 5 a strip, 6 a fan. `at` below 0: the corners in their order. Gives back 0 if one isn't there. */
function rm_order(model, first, at, type, n, shape) {
    let base = first - (MM[model * MODEL + 3]), room = mv - first;
    for (let i = 0; i + 2 < n; i += (shape == 4 ? 3 : 1)) {
        let a = i, b = i + 1, c = i + 2;
        if (shape == 5 && i % 2 == 1) { a = i + 1; b = i; }
        if (shape == 6) a = 0;
        if (at >= 0) { let s = rm_size(type); a = (rm_get(at + a * s, type)); b = (rm_get(at + b * s, type)); c = (rm_get(at + c * s, type)); }
        if (a < 0 || b < 0 || c < 0 || a >= room || b >= room || c >= room) return 0;
        add_order(base + a); add_order(base + b); add_order(base + c);
    }
    return 1;
}
/* Normals for a shape whose file has none, from the triangles since `from`. */
function rm_normals(model, from) {
    let base = (MM[model * MODEL + 3]);
    for (let i = from; i + 2 < mi; i += 3) {
        let a = (base + MI[i]) * CORNER, b = (base + MI[i + 1]) * CORNER, c = (base + MI[i + 2]) * CORNER;
        let ax = MV[b] - MV[a], ay = MV[b + 1] - MV[a + 1], az = MV[b + 2] - MV[a + 2], bx = MV[c] - MV[a], by = MV[c + 1] - MV[a + 1], bz = MV[c + 2] - MV[a + 2];
        let x = ay * bz - az * by, y = az * bx - ax * bz, z = ax * by - ay * bx;
        for (let k = 0; k < 3; k++) {
            let o = (k == 0 ? a : k == 1 ? b : c) + NORMAL;
            MV[o] = (MV[o] + x); MV[o + 1] = (MV[o + 1] + y); MV[o + 2] = (MV[o + 2] + z);
        }
    }
}
/* Ties the corners since `first` to bones: those of a skin, `bone` on, or all to one. 0 if one isn't there. */
function rm_tie(model, first, bone, skin) {
    let base = bone - (MM[model * MODEL + 1]), bones = mb - (MM[model * MODEL + 1]);
    for (let i = first; i < mv; i++) {
        let o = i * CORNER;
        if (skin == 0) { MV[o + BONES] = base; MV[o + PULLS] = 1; continue; }
        let sum = 0;
        let most = 0;
        for (let k = 0; k < 4; k++) { sum += MV[o + PULLS + k]; if (MV[o + PULLS + k] > MV[o + PULLS + most]) most = k; }
        for (let k = 0; k < 4; k++) {
            let b = MV[o + BONES + k] + base;
            if (sum > 0 && MV[o + PULLS + k] > 0) { if (b >= bones) return 0; } else b = base;
            MV[o + BONES + k] = b; MV[o + PULLS + k] = (sum > 0 ? MV[o + PULLS + k] / sum : k == 0 ? 1 : 0);
        }
        if (most > 0) { /* the strongest first: above 0 there is how a corner with bones is known */
            let b = MV[o + BONES], p = MV[o + PULLS];
            MV[o + BONES] = MV[o + BONES + most]; MV[o + PULLS] = MV[o + PULLS + most]; MV[o + BONES + most] = b; MV[o + PULLS + most] = p;
        }
    }
    return 1;
}
/* Puts the corners of a model that never moves where its bones have them, and lets go of the bones. After rm_pose into slot 0. */
function rm_settle(model) {
    let first = (MM[model * MODEL + 3]), end = model_end(model, 3);
    for (let i = first; i < end; i++) {
        let o = i * CORNER, b = (MV[o + BONES]) * 12;
        let x = MV[o], y = MV[o + 1], z = MV[o + 2], p = MV[o + 3], q = MV[o + 4], r = MV[o + 5];
        /* a normal turns by the other two columns crossed, so it's right when the sizes differ too */
        let cx = (MP[b + 5] * MP[b + 10] - MP[b + 6] * MP[b + 9]) * p + (MP[b + 6] * MP[b + 8] - MP[b + 4] * MP[b + 10]) * q + (MP[b + 4] * MP[b + 9] - MP[b + 5] * MP[b + 8]) * r;
        let cy = (MP[b + 2] * MP[b + 9] - MP[b + 1] * MP[b + 10]) * p + (MP[b] * MP[b + 10] - MP[b + 2] * MP[b + 8]) * q + (MP[b + 1] * MP[b + 8] - MP[b] * MP[b + 9]) * r;
        let cz = (MP[b + 1] * MP[b + 6] - MP[b + 2] * MP[b + 5]) * p + (MP[b + 2] * MP[b + 4] - MP[b] * MP[b + 6]) * q + (MP[b] * MP[b + 5] - MP[b + 1] * MP[b + 4]) * r;
        let n = sqrt(cx * cx + cy * cy + cz * cz);
        if (n == 0) n = 1;
        for (let k = 0; k < 3; k++) MV[o + k] = (MP[b + k * 4] * x + MP[b + k * 4 + 1] * y + MP[b + k * 4 + 2] * z + MP[b + k * 4 + 3]);
        MV[o + 3] = (cx / n); MV[o + 4] = (cy / n); MV[o + 5] = (cz / n);
        for (let k = 0; k < 8; k++) MV[o + BONES + k] = 0;
    }
}
/* How far the corners from `first` to `end` reach as they stand in `slot`; below 0, without bones. */
function rm_measure(first, end, slot) {
    for (let k = 0; k < 3; k++) { LOW[k] = 1e9; HIGH[k] = -1e9; }
    for (let i = first; i < end; i++) {
        let o = i * CORNER;
        for (let k = 0; k < 3; k++) {
            let v = slot < 0 ? MV[o + k] : 0;
            if (slot >= 0) for (let j = 0; j < 4; j++) {
                let pull = MV[o + PULLS + j];
                if (pull > 0) { let b = (slot + (MV[o + BONES + j])) * 12 + k * 4; v += pull * (MP[b] * MV[o] + MP[b + 1] * MV[o + 1] + MP[b + 2] * MV[o + 2] + MP[b + 3]); }
            }
            if (v < LOW[k]) LOW[k] = v;
            if (v > HIGH[k]) HIGH[k] = v;
        }
    }
}
function rm_low(k) { return LOW[k]; }
function rm_high(k) { return HIGH[k]; }
/* what: 3 the first corner, 4 the first of its order; then the ends */
function rm_start(model, what) { return (MM[model * MODEL + what]); }
function rm_end(model, what) { return model_end(model, what); }

/* Row by row, where a node stands in the model: 12 numbers. After rm_pose. */
function rm_node_cell(node, k) { return MN[node * NODE + WHERE + k]; }

/* ---- What's solid in a shape from a scene, after rm_settle ---- */

/* A box: middle x and z, half its width and depth, its turn, bottom, top and how much it leans, like rp_wall takes it. */
let MSOLID = null, MCELL = null, MTOP = null;
const MWAY = new Float64Array(12);
let nbx = 0, bx_room = 0, vx_room = 0, ht_room = 0;
function rm_solid_at(i, k) { return MSOLID[i * 8 + k]; }
function model_solid(x, z, hw, hd, turn, low, high, tilt) {
    if (nbx == bx_room) { bx_room = bx_room * 2 + 64; MSOLID = more_keys(MSOLID, bx_room * 8); }
    let o = nbx * 8;
    MSOLID[o] = x; MSOLID[o + 1] = z; MSOLID[o + 2] = hw; MSOLID[o + 3] = hd; MSOLID[o + 4] = turn; MSOLID[o + 5] = low; MSOLID[o + 6] = high; MSOLID[o + 7] = tilt;
    nbx++;
}
/* Is it a plain box, turned any way a wall can be? Then that's the one box it needs. */
function model_box(model) {
    let base = (MM[model * MODEL + 3]), first = (MM[model * MODEL + 4]), end = model_end(model, 4), ways = 0;
    for (let i = first; i + 2 < end; i += 3) {
        let a = (base + MI[i]) * CORNER, b = (base + MI[i + 1]) * CORNER, c = (base + MI[i + 2]) * CORNER;
        let ax = MV[b] - MV[a], ay = MV[b + 1] - MV[a + 1], az = MV[b + 2] - MV[a + 2], bx = MV[c] - MV[a], by = MV[c + 1] - MV[a + 1], bz = MV[c + 2] - MV[a + 2];
        let x = ay * bz - az * by, y = az * bx - ax * bz, z = ax * by - ay * bx, n = sqrt(x * x + y * y + z * z);
        if (n < 1e-9) continue;
        let known = 0;
        for (let k = 0; k < ways; k++) {
            let d = fabs(MWAY[k * 3] * x + MWAY[k * 3 + 1] * y + MWAY[k * 3 + 2] * z) / n;
            if (d > 0.9995) known = 1; else if (d > 0.01) return 0;
        }
        if (known == 1) continue;
        if (ways == 3) return 0;
        MWAY[ways * 3] = x / n; MWAY[ways * 3 + 1] = y / n; MWAY[ways * 3 + 2] = z / n; ways++;
    }
    if (ways < 3) return 0;
    let level = -1;
    for (let k = 0; k < 3; k++) if (fabs(MWAY[k * 3 + 1]) < 0.002 && level < 0) level = k;
    if (level < 0) return 0;
    let up = (level + 1) % 3, on = (level + 2) % 3;
    if (fabs(MWAY[on * 3 + 1]) > fabs(MWAY[up * 3 + 1])) { let t = up; up = on; on = t; }
    let way = MWAY[up * 3 + 1] < 0 ? -1 : 1, c = MWAY[level * 3], s = -MWAY[level * 3 + 2];
    for (let k = 0; k < 3; k++) MWAY[9 + k] = MWAY[up * 3 + k] * way;
    let st = s * MWAY[9] + c * MWAY[11], ct = MWAY[10];
    MWAY[0] = c; MWAY[1] = 0; MWAY[2] = -s; MWAY[3] = s * st; MWAY[4] = ct; MWAY[5] = c * st; MWAY[6] = s * ct; MWAY[7] = -st; MWAY[8] = c * ct;
    for (let pass = 0; pass < 2; pass++) {
        if (pass == 0) for (let k = 0; k < 3; k++) { LOW[k] = 1e9; HIGH[k] = -1e9; }
        for (let i = first; i < end; i++) {
            let o = (base + MI[i]) * CORNER;
            for (let k = 0; k < 3; k++) {
                let v = MV[o] * MWAY[k * 3] + MV[o + 1] * MWAY[k * 3 + 1] + MV[o + 2] * MWAY[k * 3 + 2];
                if (pass == 0) { if (v < LOW[k]) LOW[k] = v; if (v > HIGH[k]) HIGH[k] = v; }
                else if (v - LOW[k] > 0.002 + (HIGH[k] - LOW[k]) * 0.01 && HIGH[k] - v > 0.002 + (HIGH[k] - LOW[k]) * 0.01) return 0;
            }
        }
    }
    let mx = (LOW[0] + HIGH[0]) / 2, my = (LOW[1] + HIGH[1]) / 2, mz = (LOW[2] + HIGH[2]) / 2, half = (HIGH[1] - LOW[1]) / 2;
    let x = mx * MWAY[0] + my * MWAY[3] + mz * MWAY[6], y = mx * MWAY[1] + my * MWAY[4] + mz * MWAY[7], z = mx * MWAY[2] + my * MWAY[5] + mz * MWAY[8];
    model_solid(x, z, (HIGH[0] - LOW[0]) / 2, (HIGH[2] - LOW[2]) / 2, atan2(s, c), y - half, y + half, atan2(st, ct));
    return 1;
}
/* Six numbers a cell: how far what's in it reaches. Cells in a row that reach the same way become one. */
function model_alike(a, b, skip) {
    for (let k = 0; k < 3; k++) if (k != skip && (fabs(MCELL[a + k] - MCELL[b + k]) > 0.02 || fabs(MCELL[a + 3 + k] - MCELL[b + 3 + k]) > 0.02)) return 0;
    return 1;
}
function rm_solids(model) {
    nbx = 0;
    if (model_box(model) == 1) return nbx;
    let base = (MM[model * MODEL + 3]), first = (MM[model * MODEL + 4]), end = model_end(model, 4);
    rm_measure(base, model_end(model, 3), -1);
    let wide = HIGH[0] - LOW[0], high = HIGH[1] - LOW[1], deep = HIGH[2] - LOW[2];
    let cell = wide > deep ? wide : deep;
    if (high > cell) cell = high;
    cell = cell / 40 < 0.2 ? 0.2 : cell / 40;
    let nx = (floor(wide / cell)) + 1, ny = (floor(high / cell)) + 1, nz = (floor(deep / cell)) + 1, all = nx * ny * nz;
    if (all * 6 > vx_room) { vx_room = all * 6; MCELL = more_keys(MCELL, vx_room); }
    for (let i = 0; i < all; i++) for (let k = 0; k < 3; k++) { MCELL[i * 6 + k] = 1e9; MCELL[i * 6 + 3 + k] = -1e9; }
    for (let i = first; i + 2 < end; i += 3) {
        let a = (base + MI[i]) * CORNER, b = (base + MI[i + 1]) * CORNER, c = (base + MI[i + 2]) * CORNER;
        let far = 0;
        for (let k = 0; k < 3; k++) { let u = fabs(MV[b + k] - MV[a + k]), v = fabs(MV[c + k] - MV[a + k]), w = fabs(MV[c + k] - MV[b + k]); if (u > far) far = u; if (v > far) far = v; if (w > far) far = w; }
        let steps = (floor(far / cell * 4)) + 1;
        for (let p = 0; p <= steps; p++) for (let q = 0; q <= steps - p; q++) {
            let u = p / steps, v = q / steps;
            let x = MV[a] + (MV[b] - MV[a]) * u + (MV[c] - MV[a]) * v, y = MV[a + 1] + (MV[b + 1] - MV[a + 1]) * u + (MV[c + 1] - MV[a + 1]) * v, z = MV[a + 2] + (MV[b + 2] - MV[a + 2]) * u + (MV[c + 2] - MV[a + 2]) * v;
            let ix = (floor((x - LOW[0]) / cell)), iy = (floor((y - LOW[1]) / cell)), iz = (floor((z - LOW[2]) / cell));
            if (ix < 0) ix = 0; if (iy < 0) iy = 0; if (iz < 0) iz = 0;
            if (ix >= nx) ix = nx - 1; if (iy >= ny) iy = ny - 1; if (iz >= nz) iz = nz - 1;
            let o = (iy * nz + iz) * nx * 6 + ix * 6;
            if (x < MCELL[o]) MCELL[o] = x; if (y < MCELL[o + 1]) MCELL[o + 1] = y; if (z < MCELL[o + 2]) MCELL[o + 2] = z;
            if (x > MCELL[o + 3]) MCELL[o + 3] = x; if (y > MCELL[o + 4]) MCELL[o + 4] = y; if (z > MCELL[o + 5]) MCELL[o + 5] = z;
        }
    }
    for (let way = 0; way < 3; way++) {
        let skip = way == 0 ? 0 : way == 1 ? 2 : 1, gap = way == 0 ? 1 : way == 1 ? nx : nx * nz, n = way == 0 ? nx : way == 1 ? nz : ny;
        for (let i = 0; i < all; i++) {
            let at = (floor(i / gap)) % n, o = i * 6;
            if (at > 0 || n < 2) continue;
            let from = o;
            for (let k = 1; k < n; k++) {
                let e = o + k * gap * 6;
                if (MCELL[from] < 1e8 && MCELL[e] < 1e8 && MCELL[e + skip] - MCELL[from + 3 + skip] < cell && model_alike(from, e, skip) == 1) { MCELL[from + 3 + skip] = MCELL[e + 3 + skip]; MCELL[e] = 1e9; }
                else from = e;
            }
        }
    }
    for (let i = 0; i < all; i++) {
        let o = i * 6;
        if (MCELL[o] > 1e8) continue;
        let hw = (MCELL[o + 3] - MCELL[o]) / 2, hd = (MCELL[o + 5] - MCELL[o + 2]) / 2, low = MCELL[o + 1], top = MCELL[o + 4];
        if (top - low < 0.1) low = top - 0.1;
        model_solid((MCELL[o] + MCELL[o + 3]) / 2, (MCELL[o + 2] + MCELL[o + 5]) / 2, hw < 0.05 ? 0.05 : hw, hd < 0.05 ? 0.05 : hd, 0, low, top, 0);
    }
    return nbx;
}
/* Is every corner as far from the middle? */
function rm_is_ball(model) {
    let first = (MM[model * MODEL + 3]), end = model_end(model, 3);
    rm_measure(first, end, -1);
    let x = (LOW[0] + HIGH[0]) / 2, y = (LOW[1] + HIGH[1]) / 2, z = (LOW[2] + HIGH[2]) / 2, r = (HIGH[1] - LOW[1]) / 2;
    if (end - first < 40) return 0;
    for (let i = first; i < end; i++) {
        let o = i * CORNER;
        let a = MV[o] - x, b = MV[o + 1] - y, c = MV[o + 2] - z;
        if (fabs(sqrt(a * a + b * b + c * c) - r) > r * 0.03) return 0;
    }
    return 1;
}
/* Ground from a shape: how high its top is at n by n spots `gap` apart round the middle of the world. */
function rm_heights(model, n, gap, ox, oy, oz) {
    let base = (MM[model * MODEL + 3]), first = (MM[model * MODEL + 4]), end = model_end(model, 4);
    let half = (n - 1) * gap / 2;
    rm_measure(base, model_end(model, 3), -1);
    if (n * n > ht_room) { ht_room = n * n; MTOP = more_keys(MTOP, ht_room); }
    for (let i = 0; i < n * n; i++) MTOP[i] = -1e9;
    for (let i = first; i + 2 < end; i += 3) {
        let a = (base + MI[i]) * CORNER, b = (base + MI[i + 1]) * CORNER, c = (base + MI[i + 2]) * CORNER;
        let ax = (MV[a] + ox + half) / gap, az = (MV[a + 2] + oz + half) / gap, bx = (MV[b] + ox + half) / gap, bz = (MV[b + 2] + oz + half) / gap, cx = (MV[c] + ox + half) / gap, cz = (MV[c + 2] + oz + half) / gap;
        let d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
        if (fabs(d) < 1e-12) continue;
        let lx = ax < bx ? ax : bx, hx = ax > bx ? ax : bx, lz = az < bz ? az : bz, hz = az > bz ? az : bz;
        if (cx < lx) lx = cx; if (cx > hx) hx = cx; if (cz < lz) lz = cz; if (cz > hz) hz = cz;
        for (let iz = (floor(lz)); iz <= hz + 1; iz++) for (let ix = (floor(lx)); ix <= hx + 1; ix++) {
            if (ix < 0 || iz < 0 || ix >= n || iz >= n) continue;
            let u = ((bz - cz) * (ix - cx) + (cx - bx) * (iz - cz)) / d, v = ((cz - az) * (ix - cx) + (ax - cx) * (iz - cz)) / d, w = 1 - u - v;
            if (u < -0.0001 || v < -0.0001 || w < -0.0001) continue;
            let y = MV[a + 1] * u + MV[b + 1] * v + MV[c + 1] * w;
            if (y > MTOP[iz * n + ix]) MTOP[iz * n + ix] = y;
        }
    }
    for (let i = 0; i < n * n; i++) MTOP[i] = MTOP[i] < -1e8 ? LOW[1] + oy : MTOP[i] + oy;
}
function rm_height_at(i) { return MTOP[i]; }

/* ---- What a picture in the file is ---- */
function rm_two(file, at) { return (rm_byte(file, (at)) * 256 + rm_byte(file, (at) + 1)); }
/* How wide it is (or high, with `high` 1). 0: not a picture this reads. */
function rm_picture_size(file, at, n, high) {
    if (rm_byte(file, at) == 137 && rm_byte(file, at + 1) == 80) return rm_two(file, at + (high == 1 ? 22 : 18));
    if (rm_byte(file, at) != 255 || rm_byte(file, at + 1) != 216) return 0;
    let o = at + 2;
    while (o + 9 < at + n && rm_byte(file, o) == 255) {
        let what = (rm_byte(file, o + 1));
        if (what >= 192 && what <= 207 && what != 196 && what != 200 && what != 204) return rm_two(file, o + (high == 1 ? 5 : 7));
        if (what == 255) { o += 1; continue; }
        o += 2 + rm_two(file, o + 2);
    }
    return 0;
}
