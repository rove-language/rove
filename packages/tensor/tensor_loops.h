/* tensor_loops.h: the inner loops of tensor.h, where the time goes.
 *
 * tensor.h includes this file once for each kind of processor it can use,
 * with these set first:
 *   LOOP(name)   the name for this copy
 *   W            how many numbers one step works on
 *   MULADD(a, b, c)   a * b + c, for W numbers
 *   ROOT(x)      the square roots of W numbers
 *
 * The loops are written with vector types rather than left to the C
 * compiler, because `rove run` builds with -O1, which wouldn't use them. */

typedef float LOOP(vec) __attribute__((vector_size(W * 4)));
typedef int LOOP(ivec) __attribute__((vector_size(W * 4)));
/* The same, for reading and writing anywhere in memory. */
typedef float LOOP(mem) __attribute__((vector_size(W * 4), aligned(4), may_alias));

#define V LOOP(vec)
#define IV LOOP(ivec)
#define LOAD(p) ((V) * (const LOOP(mem) *)(p))
#define STORE(p, v) (*(LOOP(mem) *)(p) = (v))
/* x in all W places. (Taking away 0 changes nothing, so it costs nothing;
 * adding 0 would, since it turns -0 into 0.) */
#define ALL(x) ((float)(x) - (V){0})
/* where `test` holds, a, and elsewhere b */
#define PICK(test, a, b) ((V)(((test) & (IV)(a)) | (~(test) & (IV)(b))))

/* C (6 rows, 2 * W columns) += A * B. The heart of multiply. B is packed.
 * In A, the next row is `row` further on, and the next column `column`. */
static void LOOP(block)(int64_t depth, const float *a, int64_t row, int64_t column, const float *b, float *c, int64_t next_row) {
    V c00 = {0}, c01 = {0}, c10 = {0}, c11 = {0}, c20 = {0}, c21 = {0};
    V c30 = {0}, c31 = {0}, c40 = {0}, c41 = {0}, c50 = {0}, c51 = {0};
    for (int64_t p = 0; p < depth; p++) {
        V b0 = LOAD(b), b1 = LOAD(b + W), x;
        x = ALL(a[0]); c00 = MULADD(x, b0, c00); c01 = MULADD(x, b1, c01);
        x = ALL(a[row]); c10 = MULADD(x, b0, c10); c11 = MULADD(x, b1, c11);
        x = ALL(a[2 * row]); c20 = MULADD(x, b0, c20); c21 = MULADD(x, b1, c21);
        x = ALL(a[3 * row]); c30 = MULADD(x, b0, c30); c31 = MULADD(x, b1, c31);
        x = ALL(a[4 * row]); c40 = MULADD(x, b0, c40); c41 = MULADD(x, b1, c41);
        x = ALL(a[5 * row]); c50 = MULADD(x, b0, c50); c51 = MULADD(x, b1, c51);
        a += column;
        b += 2 * W;
    }
#define ROW(i, lo, hi) \
    STORE(c + i * next_row, LOAD(c + i * next_row) + lo); \
    STORE(c + i * next_row + W, LOAD(c + i * next_row + W) + hi);
    ROW(0, c00, c01) ROW(1, c10, c11) ROW(2, c20, c21)
    ROW(3, c30, c31) ROW(4, c40, c41) ROW(5, c50, c51)
#undef ROW
}

/* e to the power x, right to about 7 digits. Below -87 it is 0, and above
 * 88.72 it stays at the largest number there is room for. */
static inline __attribute__((always_inline)) V LOOP(exp1)(V x) {
    V low = ALL(-87.0f), high = ALL(88.72f), most = ALL(127.0f);
    IV tiny = x < low;
    x = PICK(tiny, low, x);
    x = PICK(x > high, high, x);
    V magic = ALL(12582912.0f); /* adding this rounds to a whole number */
    V n = (x * ALL(1.44269504f) + magic) - magic;
    n = PICK(n > most, most, n);
    V r = x - n * ALL(0.693359375f) + n * ALL(2.12194440e-4f);
    V y = ALL(1.0f / 5040);
    y = MULADD(y, r, ALL(1.0f / 720));
    y = MULADD(y, r, ALL(1.0f / 120));
    y = MULADD(y, r, ALL(1.0f / 24));
    y = MULADD(y, r, ALL(1.0f / 6));
    y = MULADD(y, r, ALL(0.5f));
    y = MULADD(y, r, ALL(1.0f));
    y = MULADD(y, r, ALL(1.0f));
    IV power = (__builtin_convertvector(n, IV) + 127) << 23;
    y = y * (V)power;
    return (V)((IV)y & ~tiny);
}

/* The same, but too big for a 32-bit decimal is infinity, as in C. */
static inline __attribute__((always_inline)) V LOOP(exp2)(V x) {
    return PICK(x > ALL(88.7228f), ALL(INFINITY), LOOP(exp1)(x));
}

static void LOOP(exp)(const float *x, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) STORE(y + i, LOOP(exp2)(LOAD(x + i)));
    if (i < n) {
        float some[W] = {0};
        memcpy(some, x + i, (n - i) * 4);
        STORE(some, LOOP(exp2)(LOAD(some)));
        memcpy(y + i, some, (n - i) * 4);
    }
}

/* GELU, the smooth step GPT-2 uses, and its slope when asked for. */
static inline __attribute__((always_inline)) V LOOP(gelu1)(V x, V *slope) {
    const float k = 0.79788456f, q = 0.044715f;
    V xx = x * x;
    V u = x * (ALL(k) + xx * ALL(k * q));
    V two_u = u + u;
    two_u = PICK(two_u > ALL(80.0f), ALL(80.0f), two_u);
    V t = ALL(1.0f) - ALL(2.0f) / (LOOP(exp1)(two_u) + ALL(1.0f)); /* tanh(u) */
    V half = ALL(0.5f) * (ALL(1.0f) + t);
    if (slope) *slope = half + ALL(0.5f) * x * (ALL(1.0f) - t * t) * (ALL(k) + xx * ALL(3 * k * q));
    return x * half;
}

static void LOOP(gelu)(const float *x, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) STORE(y + i, LOOP(gelu1)(LOAD(x + i), 0));
    if (i < n) {
        float some[W] = {0};
        memcpy(some, x + i, (n - i) * 4);
        STORE(some, LOOP(gelu1)(LOAD(some), 0));
        memcpy(y + i, some, (n - i) * 4);
    }
}

/* gx += g * (the slope of GELU at x) */
static void LOOP(gelu_back)(const float *x, const float *g, float *gx, int64_t n) {
    int64_t i = 0;
    V slope;
    for (; i + W <= n; i += W) {
        LOOP(gelu1)(LOAD(x + i), &slope);
        STORE(gx + i, LOAD(gx + i) + LOAD(g + i) * slope);
    }
    if (i < n) {
        float some[W] = {0};
        memcpy(some, x + i, (n - i) * 4);
        LOOP(gelu1)(LOAD(some), &slope);
        STORE(some, slope);
        for (int64_t j = i; j < n; j++) gx[j] += g[j] * some[j - i];
    }
}

/* SiLU: x / (1 + e^-x), and its slope for gradients. */
static void LOOP(silu)(const float *x, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) {
        V v = LOAD(x + i);
        STORE(y + i, v / (ALL(1.0f) + LOOP(exp1)(-v)));
    }
    for (; i < n; i++) y[i] = x[i] / (1 + expf(-x[i]));
}

/* gx += g * (the slope of SiLU at x) */
static void LOOP(silu_back)(const float *x, const float *g, float *gx, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) {
        V v = LOAD(x + i), s = ALL(1.0f) / (ALL(1.0f) + LOOP(exp1)(-v));
        STORE(gx + i, LOAD(gx + i) + LOAD(g + i) * s * (ALL(1.0f) + v * (ALL(1.0f) - s)));
    }
    for (; i < n; i++) {
        float s = 1 / (1 + expf(-x[i]));
        gx[i] += g[i] * s * (1 + x[i] * (1 - s));
    }
}

/* y += x */
static void LOOP(add)(const float *x, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) STORE(y + i, LOAD(y + i) + LOAD(x + i));
    for (; i < n; i++) y[i] += x[i];
}

/* y = a + b */
static void LOOP(plus)(const float *a, const float *b, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) STORE(y + i, LOAD(a + i) + LOAD(b + i));
    for (; i < n; i++) y[i] = a[i] + b[i];
}

/* The W numbers in v, added up. */
static inline __attribute__((always_inline)) float LOOP(sum1)(V v) {
    float all[W], sum = 0;
    STORE(all, v);
    for (int i = 0; i < W; i++) sum += all[i];
    return sum;
}

/* The sum of a[i] * b[i]. */
static float LOOP(dot)(const float *a, const float *b, int64_t n) {
    V sums = {0}, more = {0};
    int64_t i = 0;
    for (; i + 2 * W <= n; i += 2 * W) {
        sums = MULADD(LOAD(a + i), LOAD(b + i), sums);
        more = MULADD(LOAD(a + i + W), LOAD(b + i + W), more);
    }
    for (; i + W <= n; i += W) sums = MULADD(LOAD(a + i), LOAD(b + i), sums);
    float sum = 0;
    for (; i < n; i++) sum += a[i] * b[i];
    return sum + LOOP(sum1)(sums + more);
}

/* out[j] += the sum of a[i] * b[j * row + i], for four lines of b. */
static void LOOP(dot4)(const float *a, const float *b, int64_t row, int64_t n, float *out) {
    V s0 = ALL(0.0f) - ALL(0.0f), s1 = s0, s2 = s0, s3 = s0;
    const float *b0 = b, *b1 = b + row, *b2 = b + 2 * row, *b3 = b + 3 * row;
    int64_t i = 0;
    for (; i + W <= n; i += W) {
        V x = LOAD(a + i);
        s0 = MULADD(x, LOAD(b0 + i), s0);
        s1 = MULADD(x, LOAD(b1 + i), s1);
        s2 = MULADD(x, LOAD(b2 + i), s2);
        s3 = MULADD(x, LOAD(b3 + i), s3);
    }
    float r0 = LOOP(sum1)(s0), r1 = LOOP(sum1)(s1), r2 = LOOP(sum1)(s2), r3 = LOOP(sum1)(s3);
    for (; i < n; i++) r0 += a[i] * b0[i], r1 += a[i] * b1[i], r2 += a[i] * b2[i], r3 += a[i] * b3[i];
    out[0] += r0, out[1] += r1, out[2] += r2, out[3] += r3;
}

/* y += x * k */
static void LOOP(add_times)(const float *x, float k, float *y, int64_t n) {
    int64_t i = 0;
    for (; i + W <= n; i += W) STORE(y + i, MULADD(LOAD(x + i), ALL(k), LOAD(y + i)));
    for (; i < n; i++) y[i] += x[i] * k;
}

/* One line of scores as chances. */
static void LOOP(softmax)(const float *x, float *y, int64_t n) {
    float top = -INFINITY, sum = 0;
    int64_t i = 0;
    if (n >= W) {
        V tops = LOAD(x);
        for (i = W; i + W <= n; i += W) {
            V v = LOAD(x + i);
            tops = PICK(tops > v, tops, v);
        }
        for (int j = 0; j < W; j++) top = tops[j] > top ? tops[j] : top;
    }
    for (; i < n; i++) top = x[i] > top ? x[i] : top;
    V sums = {0};
    for (i = 0; i + W <= n; i += W) {
        V v = LOOP(exp1)(LOAD(x + i) - ALL(top));
        STORE(y + i, v);
        sums += v;
    }
    if (i < n) {
        float some[W];
        for (int j = 0; j < W; j++) some[j] = i + j < n ? x[i + j] - top : -INFINITY;
        STORE(some, LOOP(exp1)(LOAD(some)));
        for (int64_t j = i; j < n; j++) y[j] = some[j - i], sum += y[j];
    }
    sum = 1 / (sum + LOOP(sum1)(sums));
    for (i = 0; i + W <= n; i += W) STORE(y + i, LOAD(y + i) * ALL(sum));
    for (; i < n; i++) y[i] *= sum;
}

/* And its gradients, from the chances y: gx += scale * y * (g - y . g). */
static void LOOP(softmax_back)(const float *y, const float *g, float *gx, int64_t n, float scale) {
    V alongs = {0};
    float along = 0;
    int64_t i = 0;
    for (; i + W <= n; i += W) alongs = MULADD(LOAD(y + i), LOAD(g + i), alongs);
    for (; i < n; i++) along += y[i] * g[i];
    along += LOOP(sum1)(alongs);
    for (i = 0; i + W <= n; i += W) STORE(gx + i, LOAD(gx + i) + ALL(scale) * LOAD(y + i) * (LOAD(g + i) - ALL(along)));
    for (; i < n; i++) gx[i] += scale * y[i] * (g[i] - along);
}

/* One line of layer norm: y = (x - mean) * scale * gain + shift. */
static void LOOP(norm)(const float *x, const float *gain, const float *shift, float *y, int64_t n, float *mean_to, float *scale_to) {
    V sums = {0}, squares = {0};
    float mean = 0, square = 0;
    int64_t i = 0;
    for (; i + W <= n; i += W) sums += LOAD(x + i);
    for (; i < n; i++) mean += x[i];
    mean = (mean + LOOP(sum1)(sums)) / n;
    for (i = 0; i + W <= n; i += W) {
        V d = LOAD(x + i) - ALL(mean);
        squares = MULADD(d, d, squares);
    }
    for (; i < n; i++) square += (x[i] - mean) * (x[i] - mean);
    float scale = 1 / sqrtf((square + LOOP(sum1)(squares)) / n + 1e-5f);
    for (i = 0; i + W <= n; i += W) STORE(y + i, MULADD((LOAD(x + i) - ALL(mean)) * ALL(scale), LOAD(gain + i), LOAD(shift + i)));
    for (; i < n; i++) y[i] = (x[i] - mean) * scale * gain[i] + shift[i];
    *mean_to = mean;
    *scale_to = scale;
}

/* And its gradients. Any of gx, ggain and gshift can be left out (0). */
static void LOOP(norm_back)(const float *x, const float *gain, const float *g, float *gx, float *ggain, float *gshift, int64_t n, float mean, float scale) {
    V sums = {0}, alongs = {0};
    float sum = 0, along = 0;
    int64_t i = 0;
    for (; i + W <= n; i += W) {
        V h = (LOAD(x + i) - ALL(mean)) * ALL(scale), gi = LOAD(g + i), gh = gi * LOAD(gain + i);
        sums += gh;
        alongs = MULADD(gh, h, alongs);
        if (ggain) STORE(ggain + i, MULADD(gi, h, LOAD(ggain + i)));
        if (gshift) STORE(gshift + i, LOAD(gshift + i) + gi);
    }
    for (; i < n; i++) {
        float h = (x[i] - mean) * scale, gh = g[i] * gain[i];
        sum += gh;
        along += gh * h;
        if (ggain) ggain[i] += g[i] * h;
        if (gshift) gshift[i] += g[i];
    }
    if (!gx) return;
    sum = (sum + LOOP(sum1)(sums)) / n;
    along = (along + LOOP(sum1)(alongs)) / n;
    for (i = 0; i + W <= n; i += W) {
        V h = (LOAD(x + i) - ALL(mean)) * ALL(scale);
        STORE(gx + i, LOAD(gx + i) + ALL(scale) * (LOAD(g + i) * LOAD(gain + i) - ALL(sum) - h * ALL(along)));
    }
    for (; i < n; i++) gx[i] += scale * (g[i] * gain[i] - sum - (x[i] - mean) * scale * along);
}

/* One AdamW step. `size` and `size2` undo the start-up bias of m and v. */
static void LOOP(adam)(float *x, const float *g, float *m, float *v, int64_t n, float rate, float shrink,
                       float scale, float size, float size2) {
    const float b1 = 0.9f, b2 = 0.999f, tiny = 1e-8f;
    int64_t i = 0;
    for (; i + W <= n; i += W) {
        V gi = LOAD(g + i) * ALL(scale);
        V mi = ALL(b1) * LOAD(m + i) + ALL(1 - b1) * gi;
        V vi = ALL(b2) * LOAD(v + i) + ALL(1 - b2) * gi * gi;
        STORE(m + i, mi);
        STORE(v + i, vi);
        STORE(x + i, LOAD(x + i) * ALL(shrink) - ALL(rate) * (mi * ALL(size)) / (ROOT(vi * ALL(size2)) + ALL(tiny)));
    }
    for (; i < n; i++) {
        float gi = g[i] * scale;
        m[i] = b1 * m[i] + (1 - b1) * gi;
        v[i] = b2 * v[i] + (1 - b2) * gi * gi;
        x[i] = x[i] * shrink - rate * (m[i] * size) / (sqrtf(v[i] * size2) + tiny);
    }
}

#undef V
#undef IV
#undef LOAD
#undef STORE
#undef ALL
#undef PICK
