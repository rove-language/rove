/* Reads a PNG or a JPEG: a browser does this by itself, a computer needs it
 * here. Both give red, green, blue and how solid, a byte each. */
#ifndef ROVE_PICTURES_H
#define ROVE_PICTURES_H
#include <math.h>
#include <setjmp.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct { const unsigned char *at, *end; uint32_t bits; int have; jmp_buf bad; void *held[24]; int holds; } PcIn;
static void *pc_hold(PcIn *in, size_t n) {
    if (in->holds == 24 || n > 1200000000u) longjmp(in->bad, 1);
    void *p = calloc(n ? n : 1, 1);
    if (!p) longjmp(in->bad, 1);
    return in->held[in->holds++] = p;
}

/* ---- What's packed in a PNG ---- */
typedef struct { uint16_t count[16], sign[288]; } PcTree;
static int pc_bits(PcIn *in, int n) {
    while (in->have < n) { if (in->at >= in->end) longjmp(in->bad, 1); in->bits |= (uint32_t)*in->at++ << in->have; in->have += 8; }
    int v = (int)(in->bits & ((1u << n) - 1));
    in->bits >>= n; in->have -= n;
    return v;
}
static void pc_tree(PcTree *t, const unsigned char *lengths, int n) {
    int from[16] = {0};
    memset(t->count, 0, sizeof t->count);
    for (int i = 0; i < n; i++) t->count[lengths[i]]++;
    t->count[0] = 0;
    for (int i = 1; i < 16; i++) from[i] = from[i - 1] + t->count[i - 1];
    for (int i = 0; i < n; i++) if (lengths[i]) t->sign[from[lengths[i]]++] = (uint16_t)i;
}
static int pc_sign(PcIn *in, const PcTree *t) {
    int code = 0, first = 0, index = 0;
    for (int n = 1; n < 16; n++) {
        code |= pc_bits(in, 1);
        if (code - first < t->count[n]) return t->sign[index + code - first];
        index += t->count[n]; first = (first + t->count[n]) << 1; code <<= 1;
    }
    longjmp(in->bad, 1);
}
static void pc_unpack(PcIn *in, unsigned char *out, size_t room) {
    static const uint16_t lens[] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
    static const unsigned char more[] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static const uint16_t backs[] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
    static const unsigned char order[] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
    size_t n = 0;
    int last;
    pc_bits(in, 16); /* the zlib head */
    do {
        last = pc_bits(in, 1);
        int kind = pc_bits(in, 2);
        if (kind == 0) {
            in->bits = 0; in->have = 0;
            if (in->end - in->at < 4) longjmp(in->bad, 1);
            size_t many = in->at[0] | (size_t)in->at[1] << 8;
            in->at += 4;
            if ((size_t)(in->end - in->at) < many || n + many > room) longjmp(in->bad, 1);
            memcpy(out + n, in->at, many); n += many; in->at += many;
            continue;
        }
        if (kind == 3) longjmp(in->bad, 1);
        PcTree words, ways;
        unsigned char lengths[320] = {0};
        if (kind == 1) {
            for (int i = 0; i < 288; i++) lengths[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
            pc_tree(&words, lengths, 288);
            memset(lengths, 5, 30); pc_tree(&ways, lengths, 30);
        } else {
            int w = pc_bits(in, 5) + 257, d = pc_bits(in, 5) + 1, c = pc_bits(in, 4) + 4, i = 0;
            for (int k = 0; k < c; k++) lengths[order[k]] = (unsigned char)pc_bits(in, 3);
            PcTree small;
            pc_tree(&small, lengths, 19);
            memset(lengths, 0, sizeof lengths);
            while (i < w + d) {
                int s = pc_sign(in, &small), again = 1, v = s;
                if (s == 16) { if (!i) longjmp(in->bad, 1); v = lengths[i - 1]; again = 3 + pc_bits(in, 2); }
                else if (s == 17) { v = 0; again = 3 + pc_bits(in, 3); }
                else if (s == 18) { v = 0; again = 11 + pc_bits(in, 7); }
                if (i + again > w + d) longjmp(in->bad, 1);
                while (again--) lengths[i++] = (unsigned char)v;
            }
            if (w > 288) longjmp(in->bad, 1);
            pc_tree(&ways, lengths + w, d);
            pc_tree(&words, lengths, w);
        }
        for (;;) {
            int s = pc_sign(in, &words);
            if (s == 256) break;
            if (s < 256) { if (n == room) longjmp(in->bad, 1); out[n++] = (unsigned char)s; continue; }
            if ((s -= 257) > 28) longjmp(in->bad, 1);
            size_t many = lens[s] + (size_t)pc_bits(in, more[s]);
            int w = pc_sign(in, &ways);
            if (w > 29) longjmp(in->bad, 1);
            size_t back = backs[w] + (size_t)pc_bits(in, w < 2 ? 0 : w / 2 - 1);
            if (back > n || n + many > room) longjmp(in->bad, 1);
            for (; many; many--, n++) out[n] = out[n - back];
        }
    } while (!last);
}
static unsigned pc_four(const unsigned char *p) { return (unsigned)p[0] << 24 | (unsigned)p[1] << 16 | (unsigned)p[2] << 8 | p[3]; }
static unsigned char *pc_png(PcIn *in, int *wide, int *high) {
    const unsigned char *p = in->at + 8, *colors = NULL, *clear = NULL;
    size_t packed = 0, clears = 0, many = 0;
    int w = 0, h = 0, deep = 0, kind = 0;
    unsigned char *all = pc_hold(in, (size_t)(in->end - in->at));
    while (in->end - p >= 12) {
        size_t n = pc_four(p);
        if (n > (size_t)(in->end - p) - 12) longjmp(in->bad, 1);
        const unsigned char *d = p + 8;
        if (!memcmp(p + 4, "IHDR", 4) && n >= 13) { w = (int)pc_four(d); h = (int)pc_four(d + 4); deep = d[8]; kind = d[9]; if (d[12]) longjmp(in->bad, 2); }
        else if (!memcmp(p + 4, "PLTE", 4)) { colors = d; many = n / 3; }
        else if (!memcmp(p + 4, "tRNS", 4)) { clear = d; clears = n; }
        else if (!memcmp(p + 4, "IDAT", 4)) { memcpy(all + packed, d, n); packed += n; }
        p += n + 12;
    }
    int parts = kind == 0 || kind == 3 ? 1 : kind == 2 ? 3 : kind == 4 ? 2 : 4;
    if (w < 1 || h < 1 || w > 16384 || h > 16384 || (deep != 1 && deep != 2 && deep != 4 && deep != 8 && deep != 16) || (kind == 3 && !colors)) longjmp(in->bad, 1);
    size_t row = ((size_t)w * (size_t)parts * (size_t)deep + 7) / 8, step = ((size_t)parts * (size_t)deep + 7) / 8;
    unsigned char *raw = pc_hold(in, (row + 1) * (size_t)h), *out = pc_hold(in, (size_t)w * (size_t)h * 4);
    in->at = all; in->end = all + packed; in->bits = 0; in->have = 0;
    pc_unpack(in, raw, (row + 1) * (size_t)h);
    for (int y = 0; y < h; y++) {
        unsigned char *q = raw + (row + 1) * (size_t)y, how = *q++, *up = y ? q - row - 1 : NULL;
        for (size_t i = 0; i < row; i++) {
            int a = i >= step ? q[i - step] : 0, b = up ? up[i] : 0, c = up && i >= step ? up[i - step] : 0, v = 0;
            if (how == 1) v = a;
            else if (how == 2) v = b;
            else if (how == 3) v = (a + b) / 2;
            else if (how == 4) { int pa = abs(b - c), pb = abs(a - c), pc = abs(a + b - 2 * c); v = pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
            q[i] = (unsigned char)(q[i] + v);
        }
        for (int x = 0; x < w; x++) {
            unsigned char *o = out + ((size_t)y * (size_t)w + (size_t)x) * 4;
            int v[4];
            for (int k = 0; k < parts; k++) {
                size_t i = (size_t)x * (size_t)parts + (size_t)k;
                v[k] = deep == 8 ? q[i] : deep == 16 ? q[i * 2] : (q[i * (size_t)deep / 8] >> (8 - deep - (int)(i * (size_t)deep % 8))) & ((1 << deep) - 1);
            }
            if (kind == 3) { size_t c = (size_t)v[0]; if (c >= many) c = 0; memcpy(o, colors + c * 3, 3); o[3] = c < clears ? clear[c] : 255; continue; }
            if (deep < 8) v[0] = v[0] * 255 / ((1 << deep) - 1);
            o[0] = (unsigned char)v[0]; o[1] = (unsigned char)v[parts > 2 ? 1 : 0]; o[2] = (unsigned char)v[parts > 2 ? 2 : 0];
            o[3] = (unsigned char)(parts == 4 ? v[3] : parts == 2 ? v[1] : 255);
        }
    }
    *wide = w; *high = h;
    return out;
}

/* ---- JPEG, both the plain kind and the one that gets sharper bit by bit ---- */
typedef struct { unsigned char count[17], sign[256]; int ready; } PcCodes;
typedef struct { int id, h, v, q, dc, ac, wide, high, before; int16_t *all; unsigned char *dots; } PcPart;
typedef struct { PcIn *in; int have, ended, run; uint32_t bits; } PcJpg;
static const unsigned char pc_zig[64] = {0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63};
static int pc_bit(PcJpg *j) {
    if (!j->have) {
        PcIn *in = j->in;
        unsigned char b = 0;
        if (!j->ended && in->at < in->end) {
            b = *in->at;
            if (b == 255 && (in->at + 1 >= in->end || in->at[1] != 0)) { j->ended = 1; b = 0; }
            else in->at += b == 255 ? 2 : 1;
        }
        j->bits = b; j->have = 8;
    }
    return (int)(j->bits >> --j->have) & 1;
}
static int pc_take(PcJpg *j, int n) { int v = 0; while (n--) v = v << 1 | pc_bit(j); return v; }
static int pc_signed(PcJpg *j, int n) { if (!n) return 0; int v = pc_take(j, n); return v < 1 << (n - 1) ? v - (1 << n) + 1 : v; }
static int pc_code(PcJpg *j, const PcCodes *t) {
    int code = 0, first = 0, index = 0;
    for (int n = 1; n < 17; n++) {
        code |= pc_bit(j);
        if (code - first < t->count[n]) return t->sign[(index + code - first) & 255];
        index += t->count[n]; first = (first + t->count[n]) << 1; code <<= 1;
    }
    longjmp(j->in->bad, 1);
}
static void pc_block(PcJpg *j, int16_t *b, PcPart *p, const PcCodes *dc, const PcCodes *ac, int from, int to, int high, int low, int grows) {
    if (from == 0) {
        if (!high) { p->before += pc_signed(j, pc_code(j, dc) & 15); b[0] = (int16_t)(p->before * (1 << low)); }
        else if (pc_bit(j)) b[0] = (int16_t)(b[0] | 1 << low);
        if (grows) return;
        from = 1;
    }
    if (!high) {
        if (j->run) { j->run--; return; }
        for (int k = from; k <= to; k++) {
            int s = pc_code(j, ac), r = s >> 4, n = s & 15;
            if (!n) { if (r == 15) { k += 15; continue; } if (r) j->run = (1 << r) + pc_take(j, r) - 1; return; }
            k += r;
            if (k > 63) longjmp(j->in->bad, 1);
            b[pc_zig[k]] = (int16_t)(pc_signed(j, n) * (1 << low));
        }
        return;
    }
    int one = 1 << low, k = from;
#define PC_FINER(c) do { if (pc_bit(j) && !((c) & one)) (c) = (int16_t)((c) + ((c) > 0 ? one : -one)); } while (0)
    if (!j->run) for (; k <= to; k++) {
        int s = pc_code(j, ac), r = s >> 4, v = 0;
        if (s & 15) v = pc_bit(j) ? one : -one;
        else if (r < 15) { j->run = 1 << r; if (r) j->run += pc_take(j, r); break; }
        for (; k <= to; k++) {
            int16_t *c = &b[pc_zig[k]];
            if (*c) PC_FINER(*c);
            else if (r-- == 0) { *c = (int16_t)v; break; }
        }
    }
    if (j->run) { for (; k <= to; k++) { int16_t *c = &b[pc_zig[k]]; if (*c) PC_FINER(*c); } j->run--; }
#undef PC_FINER
}
static unsigned char *pc_jpg(PcIn *in, int *wide, int *high) {
    static float wave[8][8];
    if (wave[0][0] == 0) for (int x = 0; x < 8; x++) for (int u = 0; u < 8; u++) wave[x][u] = (float)(cos((2 * x + 1) * u * 3.14159265358979 / 16) * (u ? .5 : .35355339059));
    PcCodes dc[4] = {0}, ac[4] = {0};
    PcPart parts[4] = {0};
    uint16_t sizes[4][64] = {{0}};
    int w = 0, h = 0, count = 0, grows = 0, every = 0, hm = 1, vm = 1, adobe = -1, scans = 0;
    in->at += 2;
    while (in->end - in->at >= 4) {
        if (in->at[0] != 255) { in->at++; continue; }
        int what = in->at[1];
        if (what == 255 || what == 0 || (what >= 0xD0 && what <= 0xD8)) { in->at += what == 255 ? 1 : 2; continue; }
        if (what == 0xD9) break;
        int n = in->at[2] << 8 | in->at[3];
        const unsigned char *d = in->at + 4, *end = in->at + 2 + n;
        if (n < 2 || end > in->end) longjmp(in->bad, 1);
        in->at = end;
        if (what == 0xDB) while (d < end) {
            int deep = *d >> 4, t = *d & 3; d++;
            if (end - d < (deep ? 128 : 64)) longjmp(in->bad, 1);
            for (int i = 0; i < 64; i++) { sizes[t][pc_zig[i]] = (uint16_t)(deep ? d[0] << 8 | d[1] : d[0]); d += deep ? 2 : 1; }
        } else if (what == 0xC4) while (end - d >= 17) {
            PcCodes *t = *d >> 4 ? &ac[*d & 3] : &dc[*d & 3];
            int sum = 0;
            for (int i = 1; i < 17; i++) sum += t->count[i] = d[i];
            d += 17;
            if (sum > 256 || sum > end - d) longjmp(in->bad, 1);
            memcpy(t->sign, d, (size_t)sum); d += sum; t->ready = 1;
        } else if (what == 0xDD && n >= 4) every = d[0] << 8 | d[1];
        else if (what == 0xEE && n >= 14 && !memcmp(d, "Adobe", 5)) adobe = d[11];
        else if (what == 0xC0 || what == 0xC1 || what == 0xC2) {
            if (count || n < 8 || d[0] != 8) longjmp(in->bad, 2);
            grows = what == 0xC2; h = d[1] << 8 | d[2]; w = d[3] << 8 | d[4]; count = d[5];
            if (w < 1 || h < 1 || w > 16384 || h > 16384 || (count != 1 && count != 3) || n < 8 + count * 3) longjmp(in->bad, 2);
            for (int i = 0; i < count; i++) {
                PcPart *p = &parts[i];
                p->id = d[6 + i * 3]; p->h = d[7 + i * 3] >> 4; p->v = d[7 + i * 3] & 15; p->q = d[8 + i * 3] & 3;
                if (p->h < 1 || p->h > 4 || p->v < 1 || p->v > 4) longjmp(in->bad, 1);
                if (p->h > hm) hm = p->h;
                if (p->v > vm) vm = p->v;
            }
            for (int i = 0; i < count; i++) {
                PcPart *p = &parts[i];
                p->wide = (w + hm * 8 - 1) / (hm * 8) * p->h; p->high = (h + vm * 8 - 1) / (vm * 8) * p->v;
                p->all = pc_hold(in, (size_t)p->wide * (size_t)p->high * 128);
            }
        } else if (what > 0xC2 && what < 0xD0 && what != 0xC8 && what != 0xCC) longjmp(in->bad, 2);
        else if (what == 0xDA) {
            if (!count || n < 6 || n < 6 + d[0] * 2) longjmp(in->bad, 1);
            int many = *d++;
            PcPart *these[4];
            if (many < 1 || many > count) longjmp(in->bad, 1);
            for (int i = 0; i < many; i++, d += 2) {
                these[i] = NULL;
                for (int k = 0; k < count; k++) if (parts[k].id == d[0]) these[i] = &parts[k];
                if (!these[i]) longjmp(in->bad, 1);
                these[i]->dc = d[1] >> 4 & 3; these[i]->ac = d[1] & 3;
            }
            int from = d[0], to = d[1], hi = d[2] >> 4, lo = d[2] & 15;
            if (!grows) { from = 0; to = 63; hi = lo = 0; }
            if (from > 63 || to > 63 || lo > 13 || ++scans > 300) longjmp(in->bad, 1);
            PcJpg j = {.in = in};
            PcPart *p = these[0];
            int across = many > 1 ? (w + hm * 8 - 1) / (hm * 8) : ((w * p->h + hm - 1) / hm + 7) / 8, down = many > 1 ? (h + vm * 8 - 1) / (vm * 8) : ((h * p->v + vm - 1) / vm + 7) / 8, since = 0;
            for (int i = 0; i < count; i++) parts[i].before = 0;
            for (int y = 0; y < down; y++) for (int x = 0; x < across; x++) {
                if (every && since == every) {
                    since = 0; j.have = 0; j.ended = 0; j.run = 0;
                    for (int i = 0; i < count; i++) parts[i].before = 0;
                    while (in->end - in->at >= 2 && !(in->at[0] == 255 && in->at[1] >= 0xD0 && in->at[1] <= 0xD7)) { if (in->at[0] == 255 && in->at[1] != 0 && in->at[1] != 255) break; in->at++; }
                    if (in->end - in->at >= 2 && in->at[1] >= 0xD0 && in->at[1] <= 0xD7) in->at += 2;
                }
                since++;
                if (many == 1) pc_block(&j, p->all + (y * p->wide + x) * 64, p, &dc[p->dc], &ac[p->ac], from, to, hi, lo, grows);
                else for (int i = 0; i < many; i++) { PcPart *q = these[i]; for (int v = 0; v < q->v; v++) for (int u = 0; u < q->h; u++) pc_block(&j, q->all + ((y * q->v + v) * q->wide + x * q->h + u) * 64, q, &dc[q->dc], &ac[q->ac], from, to, hi, lo, grows); }
            }
        }
    }
    if (!count || !scans) longjmp(in->bad, 1);
    for (int i = 0; i < count; i++) {
        PcPart *p = &parts[i];
        p->dots = pc_hold(in, (size_t)p->wide * (size_t)p->high * 64);
        for (int y = 0; y < p->high; y++) for (int x = 0; x < p->wide; x++) {
            int16_t *b = p->all + (y * p->wide + x) * 64;
            float mid[64], sum;
            for (int v = 0; v < 8; v++) {
                float row[8]; int some = 0;
                for (int u = 0; u < 8; u++) { row[u] = (float)(b[v * 8 + u] * sizes[p->q][v * 8 + u]); some |= b[v * 8 + u]; }
                for (int k = 0; k < 8; k++) { sum = 0; if (some) for (int u = 0; u < 8; u++) sum += row[u] * wave[k][u]; mid[v * 8 + k] = sum; }
            }
            for (int k = 0; k < 8; k++) for (int r = 0; r < 8; r++) {
                sum = 128.5f;
                for (int v = 0; v < 8; v++) sum += mid[v * 8 + k] * wave[r][v];
                p->dots[((size_t)y * 8 + (size_t)r) * (size_t)p->wide * 8 + (size_t)x * 8 + (size_t)k] = (unsigned char)(sum < 0 ? 0 : sum > 255 ? 255 : sum);
            }
        }
    }
    unsigned char *out = pc_hold(in, (size_t)w * (size_t)h * 4);
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        float c[3] = {0};
        for (int i = 0; i < count; i++) {
            PcPart *p = &parts[i];
            int pw = p->wide * 8, ph = p->high * 8;
            if (p->h == hm && p->v == vm) { c[i] = p->dots[y * pw + x]; continue; }
            float fx = ((float)x + .5f) * (float)p->h / (float)hm - .5f, fy = ((float)y + .5f) * (float)p->v / (float)vm - .5f; /* the colours are kept smaller: smooth between them */
            if (fx < 0) fx = 0;
            if (fy < 0) fy = 0;
            int x0 = (int)fx, y0 = (int)fy, x1 = x0 + 1 < pw ? x0 + 1 : x0, y1 = y0 + 1 < ph ? y0 + 1 : y0;
            fx -= (float)x0; fy -= (float)y0;
            c[i] = (p->dots[y0 * pw + x0] * (1 - fx) + p->dots[y0 * pw + x1] * fx) * (1 - fy) + (p->dots[y1 * pw + x0] * (1 - fx) + p->dots[y1 * pw + x1] * fx) * fy;
        }
        unsigned char *o = out + ((size_t)y * (size_t)w + (size_t)x) * 4;
        float rgb[3] = {c[0], count == 1 ? c[0] : c[1], count == 1 ? c[0] : c[2]};
        if (count == 3 && adobe != 0) { float b = c[1] - 128, r = c[2] - 128; rgb[0] = c[0] + 1.402f * r; rgb[1] = c[0] - .344136f * b - .714136f * r; rgb[2] = c[0] + 1.772f * b; }
        for (int k = 0; k < 3; k++) o[k] = (unsigned char)(rgb[k] < 0 ? 0 : rgb[k] > 255 ? 255 : rgb[k] + .5f);
        o[3] = 255;
    }
    *wide = w; *high = h;
    return out;
}

/* Gives back w * h * 4 bytes to free, or NULL if it's no picture this reads. */
static unsigned char *pc_read(const unsigned char *at, size_t n, int *w, int *h) {
    PcIn *in = calloc(1, sizeof *in);
    unsigned char *volatile out = NULL;
    if (!in) return NULL;
    in->at = at; in->end = at + n;
    if (n > 16 && !setjmp(in->bad)) {
        if (!memcmp(at, "\x89PNG", 4)) out = pc_png(in, w, h);
        else if (at[0] == 255 && at[1] == 0xD8) out = pc_jpg(in, w, h);
    }
    for (int i = 0; i < in->holds; i++) if (in->held[i] != out) free(in->held[i]);
    free(in);
    return out;
}
/* The same picture, `size` by `size`. */
static unsigned char *pc_sized(const unsigned char *from, int w, int h, int size) {
    unsigned char *out = malloc((size_t)size * (size_t)size * 4);
    if (!out) return NULL;
    for (int y = 0; y < size; y++) for (int x = 0; x < size; x++) {
        double x0 = (double)x * w / size, x1 = (double)(x + 1) * w / size, y0 = (double)y * h / size, y1 = (double)(y + 1) * h / size, sum[4] = {0}, all = 0;
        if (x1 - x0 < 1) { x0 = fmax((x0 + x1) / 2 - .5, 0); x1 = fmin(x0 + 1, w); }
        if (y1 - y0 < 1) { y0 = fmax((y0 + y1) / 2 - .5, 0); y1 = fmin(y0 + 1, h); }
        for (int v = (int)y0; v < y1 && v < h; v++) for (int u = (int)x0; u < x1 && u < w; u++) {
            double share = (fmin(x1, u + 1) - fmax(x0, u)) * (fmin(y1, v + 1) - fmax(y0, v));
            const unsigned char *p = from + ((size_t)v * (size_t)w + (size_t)u) * 4;
            all += share;
            for (int k = 0; k < 4; k++) sum[k] += share * p[k];
        }
        for (int k = 0; k < 4; k++) out[((size_t)y * (size_t)size + (size_t)x) * 4 + (size_t)k] = (unsigned char)(all > 0 ? sum[k] / all + .5 : 0);
    }
    return out;
}
#endif
