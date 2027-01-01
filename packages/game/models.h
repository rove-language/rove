/* 3D models from files: corners, bones and movements, read from a .glb.
 *
 * game.rv reads what the file says about itself and asks for its numbers
 * here. Kept to what C and JavaScript share, like physics.h: models.js is
 * made from this by tools/physics.rv. */
#ifndef ROVE_MODELS_H
#define ROVE_MODELS_H
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef double num;
typedef struct { unsigned char *at; int n; } RmFile;
static RmFile rm_files[4096];
static int rm_file_count = 0;
static unsigned char *MD = 0;
static float *more_floats(float *old, int n) { return (float *)realloc(old, sizeof(float) * (size_t)n); }
static num *more_keys(num *old, int n) { return (num *)realloc(old, sizeof(num) * (size_t)n); }
static int *more_order(int *old, int n) { return (int *)realloc(old, sizeof(int) * (size_t)n); }
static int rm_open(const char *path) {
    if (rm_file_count == 4096) return -1;
    FILE *f = fopen(path, "rb");
    if (!f) return -1;
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *all = n > 0 && n < 2000000000 ? (unsigned char *)malloc((size_t)n) : 0;
    bool fine = all && fread(all, 1, (size_t)n, f) == (size_t)n;
    fclose(f);
    if (!fine) { free(all); return -1; }
    rm_files[rm_file_count] = (RmFile){all, (int)n};
    return rm_file_count++;
}
static void rm_close(int file) { free(rm_files[file].at); rm_files[file] = (RmFile){0, 0}; }
static const char *rm_text(int file, int at, int n) {
    static char *out = 0;
    out = (char *)realloc(out, (size_t)n + 1);
    memcpy(out, rm_files[file].at + at, (size_t)n);
    out[n] = 0;
    return out;
}
static num rm_byte(int file, int at) { return at >= 0 && at < rm_files[file].n ? rm_files[file].at[at] : -1; }
static int rm_length(int file) { return rm_files[file].n; }
static void rm_pick(int file) { MD = rm_files[file].at; }
static num rm_get(int at, int type) {
    float f; short s; unsigned short u; unsigned w;
    switch (type) {
    case 5120: return (signed char)MD[at];
    case 5121: return MD[at];
    case 5122: memcpy(&s, MD + at, 2); return s;
    case 5123: memcpy(&u, MD + at, 2); return u;
    case 5125: memcpy(&w, MD + at, 4); return w;
    default: memcpy(&f, MD + at, 4); return isfinite(f) ? f : 0;
    }
}
/*js const sqrt = Math.sqrt, fabs = Math.abs, sin = Math.sin, acos = Math.acos, floor = Math.floor;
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
globalThis.rove_models = () => ({ MV, MI, MP, file: (i) => rm_files[i].at, ends: (i) => [rm_start(i, 3), rm_end(i, 3), rm_start(i, 4), rm_end(i, 4)] });*/

/* A corner: place, normal, colour, glow and look, like every other shape's.
 * Then where it is in its picture, how rough and how metal it is, the four
 * pictures it wears, and the four bones it follows with how much. */
enum { CORNER = 27, PLACE = 0, NORMAL = 3, PAINT = 6, GLOWS = 9, LOOK_ = 10, SPOT = 11, ROUGH = 13, METAL = 14, WEARS = 15, BONES = 19, PULLS = 23 };
/* A node: its parent, how it stands at rest, how it stands now and in the other movement, and where that is in the model. */
enum { NODE = 44, UNDER = 0, REST = 1, NOW = 11, OTHER = 21, WHERE = 31 };
enum { BONE = 13, CLIP = 3, TRACK = 6, MODEL = 11 };

/*c*/static float *MV = 0, *MP = 0; /*js let MV = null, MP = null;*/
/*c*/static int *MI = 0; /*js let MI = null;*/
/*c*/static num *MN = 0, *MB = 0, *MC = 0, *MT = 0, *MK = 0, *MM = 0; /*js let MN = null, MB = null, MC = null, MT = null, MK = null, MM = null;*/
static int mv = 0, mi = 0, mn = 0, mb = 0, mc = 0, mt = 0, mk = 0, mm = 0;
static int mv_room = 0, mi_room = 0, mn_room = 0, mb_room = 0, mc_room = 0, mt_room = 0, mk_room = 0, mm_room = 0, mp_room = 0;
/*c*/static num LOW[3], HIGH[3]; /*js const LOW = new Float64Array(3), HIGH = new Float64Array(3);*/

/* Starts a model. What's added after this is its own. */
static int rm_model(void) {
    if (mm == mm_room) { mm_room = mm_room * 2 + 16; MM = more_keys(MM, mm_room * MODEL); }
    int o = mm * MODEL;
    MM[o] = mn; MM[o + 1] = mb; MM[o + 2] = mc; MM[o + 3] = mv; MM[o + 4] = mi;
    MM[o + 5] = 1; MM[o + 6] = 0; MM[o + 7] = 0; MM[o + 8] = 0; MM[o + 9] = 0; MM[o + 10] = 1;
    mm++;
    return mm - 1;
}
/* How big it is in the game, which way round, and what goes to the middle. */
static void rm_fit(int model, num size, num x, num y, num z, num turn) { int o = model * MODEL; MM[o + 5] = size; MM[o + 6] = x; MM[o + 7] = y; MM[o + 8] = z; MM[o + 9] = sin(turn); MM[o + 10] = sin(turn + 1.5707963267948966); }

static int rm_node(int under) {
    if (mn == mn_room) { mn_room = mn_room * 2 + 64; MN = more_keys(MN, mn_room * NODE); }
    int o = mn * NODE;
    for (int k = 0; k < NODE; k++) MN[o + k] = 0;
    MN[o + UNDER] = under;
    MN[o + REST + 6] = 1; MN[o + REST + 7] = 1; MN[o + REST + 8] = 1; MN[o + REST + 9] = 1;
    mn++;
    return mn - 1;
}
/* what: 0 to 2 place, 3 to 6 turn (a quaternion), 7 to 9 size */
static void rm_rest(int node, int what, num value) { MN[node * NODE + REST + what] = value; }
/* The same from a matrix, by columns. */
/*c*/static num MX[16]; /*js const MX = new Float64Array(16);*/
static void rm_cell(int i, num value) { MX[i] = value; }
static void rm_rest_matrix(int node) {
    int o = node * NODE + REST;
    for (int c = 0; c < 3; c++) {
        MN[o + c] = MX[12 + c];
        num far = sqrt(MX[c * 4] * MX[c * 4] + MX[c * 4 + 1] * MX[c * 4 + 1] + MX[c * 4 + 2] * MX[c * 4 + 2]);
        if (c == 0 && MX[0] * (MX[5] * MX[10] - MX[6] * MX[9]) - MX[4] * (MX[1] * MX[10] - MX[2] * MX[9]) + MX[8] * (MX[1] * MX[6] - MX[2] * MX[5]) < 0) far = 0 - far;
        MN[o + 7 + c] = far;
        for (int r = 0; r < 3; r++) MX[c * 4 + r] = far == 0 ? 0 : MX[c * 4 + r] / far;
    }
    num t = MX[0] + MX[5] + MX[10], x = 0, y = 0, z = 0, w = 1;
    if (t > 0) { num s = sqrt(t + 1) * 2; w = s / 4; x = (MX[6] - MX[9]) / s; y = (MX[8] - MX[2]) / s; z = (MX[1] - MX[4]) / s; }
    else if (MX[0] > MX[5] && MX[0] > MX[10]) { num s = sqrt(1 + MX[0] - MX[5] - MX[10]) * 2; w = (MX[6] - MX[9]) / s; x = s / 4; y = (MX[4] + MX[1]) / s; z = (MX[8] + MX[2]) / s; }
    else if (MX[5] > MX[10]) { num s = sqrt(1 + MX[5] - MX[0] - MX[10]) * 2; w = (MX[8] - MX[2]) / s; x = (MX[4] + MX[1]) / s; y = s / 4; z = (MX[9] + MX[6]) / s; }
    else { num s = sqrt(1 + MX[10] - MX[0] - MX[5]) * 2; w = (MX[1] - MX[4]) / s; x = (MX[8] + MX[2]) / s; y = (MX[9] + MX[6]) / s; z = s / 4; }
    MN[o + 3] = x; MN[o + 4] = y; MN[o + 5] = z; MN[o + 6] = w;
}

/* True when `n` rows of `wide` numbers fit in the file from `at`. */
static int rm_size(int type) { return type < 5122 ? 1 : type < 5125 ? 2 : 4; }
static int rm_fits(int file, num at, num stride, num n, num wide, int type) { return at >= 0 && stride >= 0 && n >= 1 && at + stride * (n - 1) + wide * rm_size(type) <= rm_length(file) ? 1 : 0; }
static num rm_number(int at, int type, int whole) {
    num v = rm_get(at, type);
    if (whole == 1) {
        if (type == 5121) return v / 255;
        if (type == 5123) return v / 65535;
        if (type == 5120) return v < -127 ? -1 : v / 127;
        if (type == 5122) return v < -32767 ? -1 : v / 32767;
    }
    return v;
}

/* A bone: the node it follows, and what takes a corner to that node (16 numbers at `at`; below 0, nothing does). */
static int rm_bone(int node, int at) {
    if (mb == mb_room) { mb_room = mb_room * 2 + 64; MB = more_keys(MB, mb_room * BONE); }
    int o = mb * BONE;
    MB[o] = node;
    for (int r = 0; r < 3; r++) for (int c = 0; c < 4; c++) MB[o + 1 + r * 4 + c] = at < 0 ? (r == c ? 1 : 0) : rm_get(at + (c * 4 + r) * 4, 5126);
    mb++;
    return mb - 1;
}

/* ---- Movements ---- */
static int rm_clip(void) {
    if (mc == mc_room) { mc_room = mc_room * 2 + 16; MC = more_keys(MC, mc_room * CLIP); }
    MC[mc * CLIP] = mt; MC[mc * CLIP + 1] = 0; MC[mc * CLIP + 2] = 0;
    mc++;
    return mc - 1;
}
/* What one node does in the newest clip. way: 0 place, 1 turn, 2 size. bend: 0 straight, 1 steps, 2 curves. */
static void rm_track(int node, int way, int n, int bend, int times, int tgap, int values, int vgap, int type, int whole) {
    if (mt == mt_room) { mt_room = mt_room * 2 + 64; MT = more_keys(MT, mt_room * TRACK); }
    int wide = way == 1 ? 4 : 3, rows = bend == 2 ? n * 3 : n;
    while (mk + n + rows * wide > mk_room) { mk_room = mk_room * 2 + 4096; MK = more_keys(MK, mk_room); }
    int o = mt * TRACK;
    MT[o] = node; MT[o + 1] = way; MT[o + 2] = mk; MT[o + 3] = n; MT[o + 4] = bend; MT[o + 5] = wide;
    for (int i = 0; i < n; i++) MK[mk + i] = rm_get(times + i * tgap, 5126);
    for (int i = 0; i < rows; i++) for (int k = 0; k < wide; k++) MK[mk + n + i * wide + k] = rm_number(values + i * vgap + k * rm_size(type), type, whole);
    if (MK[mk + n - 1] > MC[(mc - 1) * CLIP + 2]) MC[(mc - 1) * CLIP + 2] = MK[mk + n - 1];
    mk += n + rows * wide;
    mt++;
    MC[(mc - 1) * CLIP + 1] = MC[(mc - 1) * CLIP + 1] + 1;
}
static num rm_clip_time(int clip) { return MC[clip * CLIP + 2]; }

/* Two turns mixed: the short way round. */
static void mix_turns(int o, num bx, num by, num bz, num bw, num share) {
    num d = MN[o] * bx + MN[o + 1] * by + MN[o + 2] * bz + MN[o + 3] * bw, a = 1 - share, b = share;
    if (fabs(d) < 0.995) { num far = acos(fabs(d)), s = sin(far); a = sin(far * (1 - share)) / s; b = sin(far * share) / s; }
    if (d < 0) b = 0 - b;
    num x = MN[o] * a + bx * b, y = MN[o + 1] * a + by * b, z = MN[o + 2] * a + bz * b, w = MN[o + 3] * a + bw * b, n = sqrt(x * x + y * y + z * z + w * w);
    if (n == 0) { w = 1; n = 1; }
    MN[o] = x / n; MN[o + 1] = y / n; MN[o + 2] = z / n; MN[o + 3] = w / n;
}
static void play_clip(int clip, num t) {
    int first = (int)(MC[clip * CLIP]), count = (int)(MC[clip * CLIP + 1]);
    for (int q = first; q < first + count; q++) {
        int o = q * TRACK, at = (int)(MT[o + 2]), n = (int)(MT[o + 3]), bend = (int)(MT[o + 4]), wide = (int)(MT[o + 5]), way = (int)(MT[o + 1]);
        int to = (int)(MT[o]) * NODE + NOW + (way == 0 ? 0 : way == 1 ? 3 : 7);
        int low = 0, high = n - 1;
        while (high - low > 1) { int mid = (low + high) >> 1; if (MK[at + mid] <= t) low = mid; else high = mid; }
        num gap = MK[at + high] - MK[at + low], share = gap > 0 ? (t - MK[at + low]) / gap : 0;
        if (share < 0) share = 0;
        if (share > 1) share = 1;
        if (bend == 1) share = share < 1 ? 0 : 1;
        int v = at + n, a = v + low * wide, b = v + high * wide;
        if (bend == 2) {
            a = v + (low * 3 + 1) * wide; b = v + (high * 3 + 1) * wide;
            num s2 = share * share, s3 = s2 * share;
            for (int k = 0; k < wide; k++) MN[to + k] = (2 * s3 - 3 * s2 + 1) * MK[a + k] + gap * (s3 - 2 * s2 + share) * MK[a + wide + k] + (3 * s2 - 2 * s3) * MK[b + k] + gap * (s3 - s2) * MK[b - wide + k];
            if (way == 1) mix_turns(to, MN[to], MN[to + 1], MN[to + 2], MN[to + 3], 0);
        } else {
            for (int k = 0; k < wide; k++) MN[to + k] = way == 1 ? MK[a + k] : MK[a + k] + (MK[b + k] - MK[a + k]) * share;
            if (way == 1) mix_turns(to, MK[b], MK[b + 1], MK[b + 2], MK[b + 3], share);
        }
    }
}
static int model_end(int model, int what) { return model + 1 < mm ? (int)(MM[(model + 1) * MODEL + what]) : what == 0 ? mn : what == 1 ? mb : what == 2 ? mc : what == 3 ? mv : mi; }
static void stand_nodes(int model) {
    int o = model * MODEL, first = (int)(MM[o]), end = model_end(model, 0);
    num sn = MM[o + 9], cs = MM[o + 10], big = MM[o + 5];
    for (int i = first; i < end; i++) {
        int q = i * NODE, n = q + NOW, w = q + WHERE, up = (int)(MN[q + UNDER]);
        num x = MN[n + 3], y = MN[n + 4], z = MN[n + 5], s = MN[n + 6], a = MN[n + 7], b = MN[n + 8], c = MN[n + 9];
        MX[0] = (1 - 2 * (y * y + z * z)) * a; MX[1] = 2 * (x * y - z * s) * b; MX[2] = 2 * (x * z + y * s) * c; MX[3] = MN[n];
        MX[4] = 2 * (x * y + z * s) * a; MX[5] = (1 - 2 * (x * x + z * z)) * b; MX[6] = 2 * (y * z - x * s) * c; MX[7] = MN[n + 1];
        MX[8] = 2 * (x * z - y * s) * a; MX[9] = 2 * (y * z + x * s) * b; MX[10] = (1 - 2 * (x * x + y * y)) * c; MX[11] = MN[n + 2];
        if (up >= 0) {
            int p = up * NODE + WHERE;
            for (int r = 0; r < 3; r++) for (int k = 0; k < 4; k++) MN[w + r * 4 + k] = MN[p + r * 4] * MX[k] + MN[p + r * 4 + 1] * MX[4 + k] + MN[p + r * 4 + 2] * MX[8 + k] + (k == 3 ? MN[p + r * 4 + 3] : 0);
        } else {
            MX[3] -= MM[o + 6]; MX[7] -= MM[o + 7]; MX[11] -= MM[o + 8];
            for (int k = 0; k < 4; k++) { MN[w + k] = (cs * MX[k] + sn * MX[8 + k]) * big; MN[w + 4 + k] = MX[4 + k] * big; MN[w + 8 + k] = (cs * MX[8 + k] - sn * MX[k]) * big; }
        }
    }
}
/* How the model stands: `a` at ta seconds, over to `b` by `share`. -1 is at rest. Its bones go to MP from `slot` on. */
static void rm_pose(int model, int a, num ta, int b, num tb, num share, int slot) {
    int o = model * MODEL, first = (int)(MM[o]), end = model_end(model, 0), bone = (int)(MM[o + 1]), bones = model_end(model, 1) - bone;
    for (int i = first; i < end; i++) for (int k = 0; k < 10; k++) MN[i * NODE + NOW + k] = MN[i * NODE + REST + k];
    if (share > 0 && b >= 0) {
        play_clip(b, tb);
        if (share < 1) {
            for (int i = first; i < end; i++) for (int k = 0; k < 10; k++) { MN[i * NODE + OTHER + k] = MN[i * NODE + NOW + k]; MN[i * NODE + NOW + k] = MN[i * NODE + REST + k]; }
            if (a >= 0) play_clip(a, ta);
            for (int i = first; i < end; i++) {
                int n = i * NODE + NOW, p = i * NODE + OTHER;
                for (int k = 0; k < 10; k++) if (k < 3 || k > 6) MN[n + k] += (MN[p + k] - MN[n + k]) * share;
                mix_turns(n + 3, MN[p + 3], MN[p + 4], MN[p + 5], MN[p + 6], share);
            }
        }
    } else if (a >= 0) play_clip(a, ta);
    stand_nodes(model);
    if ((slot + bones) * 12 > mp_room) { mp_room = (slot + bones) * 24 + 12288; mp_room -= mp_room % 4096; MP = more_floats(MP, mp_room); }
    for (int i = 0; i < bones; i++) {
        int q = (bone + i) * BONE, w = (int)(MB[q]) * NODE + WHERE, out = (slot + i) * 12;
        for (int r = 0; r < 3; r++) for (int k = 0; k < 4; k++) MP[out + r * 4 + k] = MN[w + r * 4] * MB[q + 1 + k] + MN[w + r * 4 + 1] * MB[q + 5 + k] + MN[w + r * 4 + 2] * MB[q + 9 + k] + (k == 3 ? MN[w + r * 4 + 3] : 0);
    }
}
static int rm_bones(int model) { return model_end(model, 1) - (int)(MM[model * MODEL + 1]); }
/* Where a node is now, in the model: what 0 to 2 its place, 3 its turn. After rm_pose. */
static num rm_node_at(int node, int what) { return MN[node * NODE + WHERE + what * 4 + 3]; }

/* ---- Corners ---- */

/* Room for `n` corners, all plain. Gives back the first. */
static int rm_corners(int n, num r, num g, num b, num glow, num look, num rough, num metal) {
    if (mv + n > mv_room) { mv_room = mv_room * 2 + n; MV = more_floats(MV, mv_room * CORNER); }
    for (int i = mv; i < mv + n; i++) {
        int o = i * CORNER;
        for (int k = 0; k < CORNER; k++) MV[o + k] = 0;
        MV[o + PAINT] = (float)r; MV[o + PAINT + 1] = (float)g; MV[o + PAINT + 2] = (float)b; MV[o + GLOWS] = (float)glow; MV[o + LOOK_] = (float)look;
        MV[o + ROUGH] = (float)rough; MV[o + METAL] = (float)metal;
    }
    mv += n;
    return mv - n;
}
static void rm_wear(int first, num a, num b, num c, num d) {
    for (int i = first; i < mv; i++) { int o = i * CORNER + WEARS; MV[o] = (float)a; MV[o + 1] = (float)b; MV[o + 2] = (float)c; MV[o + 3] = (float)d; }
}
/* Fills `wide` numbers of each corner from `first` on. how: 0 puts them there, 1 multiplies. */
static void rm_fill(int first, int field, int wide, int at, int stride, int type, int whole, int how) {
    for (int i = first; i < mv; i++) for (int k = 0; k < wide; k++) {
        num v = rm_number(at + (i - first) * stride + k * rm_size(type), type, whole);
        MV[i * CORNER + field + k] = (float)(how == 1 ? MV[i * CORNER + field + k] * v : v);
    }
}
/* Moves the places in the picture, as KHR_texture_transform says. */
static void rm_spots(int first, num x, num y, num sx, num sy, num turn) {
    num s = sin(turn), c = sin(turn + 1.5707963267948966);
    for (int i = first; i < mv; i++) { int o = i * CORNER + SPOT; num u = MV[o] * sx, v = MV[o + 1] * sy; MV[o] = (float)(x + c * u + s * v); MV[o + 1] = (float)(y + c * v - s * u); }
}
static void add_order(int a) { if (mi == mi_room) { mi_room = mi_room * 2 + 4096; MI = more_order(MI, mi_room); } MI[mi] = a; mi++; }
/* The triangles: shape 4 is one after another, 5 a strip, 6 a fan. `at` below 0: the corners in their order. Gives back 0 if one isn't there. */
static int rm_order(int model, int first, int at, int type, int n, int shape) {
    int base = first - (int)(MM[model * MODEL + 3]), room = mv - first;
    for (int i = 0; i + 2 < n; i += (shape == 4 ? 3 : 1)) {
        int a = i, b = i + 1, c = i + 2;
        if (shape == 5 && i % 2 == 1) { a = i + 1; b = i; }
        if (shape == 6) a = 0;
        if (at >= 0) { int s = rm_size(type); a = (int)(rm_get(at + a * s, type)); b = (int)(rm_get(at + b * s, type)); c = (int)(rm_get(at + c * s, type)); }
        if (a < 0 || b < 0 || c < 0 || a >= room || b >= room || c >= room) return 0;
        add_order(base + a); add_order(base + b); add_order(base + c);
    }
    return 1;
}
/* Normals for a shape whose file has none, from the triangles since `from`. */
static void rm_normals(int model, int from) {
    int base = (int)(MM[model * MODEL + 3]);
    for (int i = from; i + 2 < mi; i += 3) {
        int a = (base + MI[i]) * CORNER, b = (base + MI[i + 1]) * CORNER, c = (base + MI[i + 2]) * CORNER;
        num ax = MV[b] - MV[a], ay = MV[b + 1] - MV[a + 1], az = MV[b + 2] - MV[a + 2], bx = MV[c] - MV[a], by = MV[c + 1] - MV[a + 1], bz = MV[c + 2] - MV[a + 2];
        num x = ay * bz - az * by, y = az * bx - ax * bz, z = ax * by - ay * bx;
        for (int k = 0; k < 3; k++) {
            int o = (k == 0 ? a : k == 1 ? b : c) + NORMAL;
            MV[o] = (float)(MV[o] + x); MV[o + 1] = (float)(MV[o + 1] + y); MV[o + 2] = (float)(MV[o + 2] + z);
        }
    }
}
/* Ties the corners since `first` to bones: those of a skin, `bone` on, or all to one. 0 if one isn't there. */
static int rm_tie(int model, int first, int bone, int skin) {
    int base = bone - (int)(MM[model * MODEL + 1]), bones = mb - (int)(MM[model * MODEL + 1]);
    for (int i = first; i < mv; i++) {
        int o = i * CORNER;
        if (skin == 0) { MV[o + BONES] = (float)base; MV[o + PULLS] = 1; continue; }
        num sum = 0;
        int most = 0;
        for (int k = 0; k < 4; k++) { sum += MV[o + PULLS + k]; if (MV[o + PULLS + k] > MV[o + PULLS + most]) most = k; }
        for (int k = 0; k < 4; k++) {
            num b = MV[o + BONES + k] + base;
            if (sum > 0 && MV[o + PULLS + k] > 0) { if (b >= bones) return 0; } else b = base;
            MV[o + BONES + k] = (float)b; MV[o + PULLS + k] = (float)(sum > 0 ? MV[o + PULLS + k] / sum : k == 0 ? 1 : 0);
        }
        if (most > 0) { /* the strongest first: above 0 there is how a corner with bones is known */
            num b = MV[o + BONES], p = MV[o + PULLS];
            MV[o + BONES] = MV[o + BONES + most]; MV[o + PULLS] = MV[o + PULLS + most]; MV[o + BONES + most] = (float)b; MV[o + PULLS + most] = (float)p;
        }
    }
    return 1;
}
/* Puts the corners of a model that never moves where its bones have them, and lets go of the bones. After rm_pose into slot 0. */
static void rm_settle(int model) {
    int first = (int)(MM[model * MODEL + 3]), end = model_end(model, 3);
    for (int i = first; i < end; i++) {
        int o = i * CORNER, b = (int)(MV[o + BONES]) * 12;
        num x = MV[o], y = MV[o + 1], z = MV[o + 2], p = MV[o + 3], q = MV[o + 4], r = MV[o + 5];
        /* a normal turns by the other two columns crossed, so it's right when the sizes differ too */
        num cx = (MP[b + 5] * MP[b + 10] - MP[b + 6] * MP[b + 9]) * p + (MP[b + 6] * MP[b + 8] - MP[b + 4] * MP[b + 10]) * q + (MP[b + 4] * MP[b + 9] - MP[b + 5] * MP[b + 8]) * r;
        num cy = (MP[b + 2] * MP[b + 9] - MP[b + 1] * MP[b + 10]) * p + (MP[b] * MP[b + 10] - MP[b + 2] * MP[b + 8]) * q + (MP[b + 1] * MP[b + 8] - MP[b] * MP[b + 9]) * r;
        num cz = (MP[b + 1] * MP[b + 6] - MP[b + 2] * MP[b + 5]) * p + (MP[b + 2] * MP[b + 4] - MP[b] * MP[b + 6]) * q + (MP[b] * MP[b + 5] - MP[b + 1] * MP[b + 4]) * r;
        num n = sqrt(cx * cx + cy * cy + cz * cz);
        if (n == 0) n = 1;
        for (int k = 0; k < 3; k++) MV[o + k] = (float)(MP[b + k * 4] * x + MP[b + k * 4 + 1] * y + MP[b + k * 4 + 2] * z + MP[b + k * 4 + 3]);
        MV[o + 3] = (float)(cx / n); MV[o + 4] = (float)(cy / n); MV[o + 5] = (float)(cz / n);
        for (int k = 0; k < 8; k++) MV[o + BONES + k] = 0;
    }
}
/* How far the corners from `first` to `end` reach as they stand in `slot`; below 0, without bones. */
static void rm_measure(int first, int end, int slot) {
    for (int k = 0; k < 3; k++) { LOW[k] = 1e9; HIGH[k] = -1e9; }
    for (int i = first; i < end; i++) {
        int o = i * CORNER;
        for (int k = 0; k < 3; k++) {
            num v = slot < 0 ? MV[o + k] : 0;
            if (slot >= 0) for (int j = 0; j < 4; j++) {
                num pull = MV[o + PULLS + j];
                if (pull > 0) { int b = (slot + (int)(MV[o + BONES + j])) * 12 + k * 4; v += pull * (MP[b] * MV[o] + MP[b + 1] * MV[o + 1] + MP[b + 2] * MV[o + 2] + MP[b + 3]); }
            }
            if (v < LOW[k]) LOW[k] = v;
            if (v > HIGH[k]) HIGH[k] = v;
        }
    }
}
static num rm_low(int k) { return LOW[k]; }
static num rm_high(int k) { return HIGH[k]; }
/* what: 3 the first corner, 4 the first of its order; then the ends */
static int rm_start(int model, int what) { return (int)(MM[model * MODEL + what]); }
static int rm_end(int model, int what) { return model_end(model, what); }

/* ---- What a picture in the file is ---- */
static int rm_two(int file, num at) { return (int)(rm_byte(file, (int)(at)) * 256 + rm_byte(file, (int)(at) + 1)); }
/* How wide it is (or high, with `high` 1). 0: not a picture this reads. */
static int rm_picture_size(int file, int at, int n, int high) {
    if (rm_byte(file, at) == 137 && rm_byte(file, at + 1) == 80) return rm_two(file, at + (high == 1 ? 22 : 18));
    if (rm_byte(file, at) != 255 || rm_byte(file, at + 1) != 216) return 0;
    int o = at + 2;
    while (o + 9 < at + n && rm_byte(file, o) == 255) {
        int what = (int)(rm_byte(file, o + 1));
        if (what >= 192 && what <= 207 && what != 196 && what != 200 && what != 204) return rm_two(file, o + (high == 1 ? 5 : 7));
        if (what == 255) { o += 1; continue; }
        o += 2 + rm_two(file, o + 2);
    }
    return 0;
}
#endif
