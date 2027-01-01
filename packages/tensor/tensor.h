/* tensor.h: the fast half of the tensor package.
 *
 * tensor.rv calls these functions; programs shouldn't need to. Each tensor
 * counts what holds it: Rove (until its collector finds nothing uses the
 * tensor any more, and calls tn_let_go), and the tensors made from it that
 * may still need it to work out gradients. The last one to let go frees it.
 *
 * A function that can fail gives back 0 (or false), and tn_error() says why.
 */
#ifndef ROVE_TENSOR_H
#define ROVE_TENSOR_H

#include <math.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sched.h>
#include <unistd.h>

#define TN_DIMS 6
#define TN_MIN(a, b) ((a) < (b) ? (a) : (b))
#define TN_MAX(a, b) ((a) > (b) ? (a) : (b))

/* ---- The inner loops, for each kind of processor ---- */

#define W 8
#define LOOP(name) tn_any_##name
#define MULADD(a, b, c) ((a) * (b) + (c))
#define ROOT(x) tn_any_root(x)
typedef float tn_any_eight __attribute__((vector_size(32)));
static inline __attribute__((always_inline)) tn_any_eight tn_any_root(tn_any_eight x) {
    for (int i = 0; i < 8; i++) x[i] = sqrtf(x[i]);
    return x;
}
#include "tensor_loops.h"
#undef W
#undef LOOP
#undef MULADD
#undef ROOT

#if defined(__x86_64__)
/* The C compiler's own names for these instructions, rather than
 * <immintrin.h>, which takes longer to read than the rest of this file. */
typedef float tn_m256 __attribute__((vector_size(32)));
typedef float tn_m512 __attribute__((vector_size(64)));

#if defined(__clang__)
#pragma clang attribute push(__attribute__((target("avx2,fma"))), apply_to = function)
#else
#pragma GCC push_options
#pragma GCC target("avx2,fma")
#endif
#define W 8
#define LOOP(name) tn_avx2_##name
#define MULADD(a, b, c) ((__typeof__(c))__builtin_ia32_vfmaddps256((tn_m256)(a), (tn_m256)(b), (tn_m256)(c)))
#define ROOT(x) ((__typeof__(x))__builtin_ia32_sqrtps256((tn_m256)(x)))
#include "tensor_loops.h"
#undef W
#undef LOOP
#undef MULADD
#undef ROOT
#if defined(__clang__)
#pragma clang attribute pop
#pragma clang attribute push(__attribute__((target("avx512f"))), apply_to = function)
#else
#pragma GCC pop_options
#pragma GCC push_options
#pragma GCC target("avx512f")
#endif
#define W 16
#define LOOP(name) tn_avx512_##name
#define MULADD(a, b, c) ((__typeof__(c))__builtin_ia32_vfmaddps512_mask((tn_m512)(a), (tn_m512)(b), (tn_m512)(c), (unsigned short)-1, 4))
#if defined(__clang__)
#define ROOT(x) ((__typeof__(x))__builtin_ia32_sqrtps512((tn_m512)(x), 4))
#else
#define ROOT(x) ((__typeof__(x))__builtin_ia32_sqrtps512_mask((tn_m512)(x), (tn_m512)(x), (unsigned short)-1, 4))
#endif
#include "tensor_loops.h"
#undef W
#undef LOOP
#undef MULADD
#undef ROOT
#if defined(__clang__)
#pragma clang attribute pop
#else
#pragma GCC pop_options
#endif
#endif /* __x86_64__ */

/* The loops picked for the processor the program is running on. */
static struct {
    int width; /* columns the multiply block does at once: 2 * W */
    void (*block)(int64_t, const float *, int64_t, int64_t, const float *, float *, int64_t);
    void (*exp)(const float *, float *, int64_t);
    void (*gelu)(const float *, float *, int64_t);
    void (*gelu_back)(const float *, const float *, float *, int64_t);
    void (*silu)(const float *, float *, int64_t);
    float (*dot)(const float *, const float *, int64_t);
    void (*dot4)(const float *, const float *, int64_t, int64_t, float *);
    void (*add_times)(const float *, float, float *, int64_t);
    void (*silu_back)(const float *, const float *, float *, int64_t);
    void (*add)(const float *, float *, int64_t);
    void (*plus)(const float *, const float *, float *, int64_t);
    void (*softmax)(const float *, float *, int64_t);
    void (*softmax_back)(const float *, const float *, float *, int64_t, float);
    void (*norm)(const float *, const float *, const float *, float *, int64_t, float *, float *);
    void (*norm_back)(const float *, const float *, const float *, float *, float *, float *, int64_t, float, float);
    void (*adam)(float *, const float *, float *, float *, int64_t, float, float, float, float, float);
} tn_do;

#define TN_PICK(kind, w)                                                                               \
    tn_do.width = 2 * w, tn_do.block = tn_##kind##_block, tn_do.exp = tn_##kind##_exp,                 \
    tn_do.gelu = tn_##kind##_gelu, tn_do.gelu_back = tn_##kind##_gelu_back, tn_do.add = tn_##kind##_add, \
    tn_do.silu = tn_##kind##_silu, tn_do.silu_back = tn_##kind##_silu_back,                             \
    tn_do.dot = tn_##kind##_dot, tn_do.dot4 = tn_##kind##_dot4, tn_do.add_times = tn_##kind##_add_times,                               \
    tn_do.plus = tn_##kind##_plus, tn_do.adam = tn_##kind##_adam,                 \
    tn_do.softmax = tn_##kind##_softmax, tn_do.softmax_back = tn_##kind##_softmax_back, \
    tn_do.norm = tn_##kind##_norm, tn_do.norm_back = tn_##kind##_norm_back

static const char *tn_processor = "";

/* Use the loops called `want` ("any", "avx2", "avx512"), or the best ones
 * this processor has. Gives back false if it doesn't have them. */
static bool tn_pick(const char *want) {
    bool best = !strcmp(want, "best");
#if defined(__x86_64__)
    __builtin_cpu_init();
    if ((best || !strcmp(want, "avx512")) && __builtin_cpu_supports("avx512f")) {
        TN_PICK(avx512, 16);
        tn_processor = "avx512";
        return true;
    }
    if ((best || !strcmp(want, "avx2")) && __builtin_cpu_supports("avx2") && __builtin_cpu_supports("fma")) {
        TN_PICK(avx2, 8);
        tn_processor = "avx2";
        return true;
    }
#endif
    if (best || !strcmp(want, "any")) {
        TN_PICK(any, 8);
        tn_processor = "any";
        return true;
    }
    return false;
}

static const char *tn_loops(void) { return tn_processor; }

/* ---- What went wrong ---- */

static char tn_why[400];
static const char *tn_error(void) { return tn_why; }
#define TN_FAIL(...) (snprintf(tn_why, sizeof tn_why, __VA_ARGS__), 0)
#define TN_NONE(...) (TN_FAIL(__VA_ARGS__), (void *)0)

/* ---- Tensors ---- */

/* Every number is a 32-bit decimal, and those hold whole numbers exactly
 * only this far. A position past it would quietly be the wrong one. */
#define TN_EXACT 16777216
/* More numbers than this are added up in 64 bits: in 32, each one adds a
 * little less than it should, and past TN_EXACT nothing at all. */
#define TN_MANY 1024
#define TN_TOO_LONG "positions in a line of %lld numbers can't be kept: a tensor holds whole numbers exactly only up to 16777216."

enum {
    TN_LEAF, TN_ADD, TN_SUB, TN_MUL, TN_DIV, TN_EXP, TN_LOG, TN_SQRT, TN_RELU, TN_GELU, TN_TANH,
    TN_SIGMOID, TN_POWER, TN_MATMUL, TN_SWAP, TN_RESHAPE, TN_TOTAL, TN_TOTAL_AXIS, TN_SOFTMAX,
    TN_LOOKUP, TN_NORM, TN_LOSS, TN_DROPOUT, TN_PART, TN_STACK, TN_ATTEND, TN_ABS, TN_SILU,
    TN_LARGER, TN_SMALLER, TN_CHOOSE, TN_LARGEST_AXIS, TN_RMS, TN_ROTARY,
    TN_ABOVE, TN_BELOW, TN_EQUAL, /* comparisons: their answers don't carry gradients */
    TN_LINEAR
};

typedef struct Tensor {
    int64_t serial; /* counts up: a tensor is always newer than what it was made from */
    int holders;
    int nd;
    int64_t shape[TN_DIMS];
    int64_t n;
    float *data, *grad;
    float *m, *v; /* the optimizer's memory, for weights */
    int64_t steps;
    int64_t round; /* the last call of improve that counted it */
    int op;
    struct Tensor *from[3]; /* what it was made from, if gradients flow through it */
    int64_t a, start;       /* details of the op, like which dimension */
    float *extra;           /* what backward needs that isn't kept elsewhere */
    int64_t b;              /* how many numbers extra holds */
    bool needs;             /* gradients flow through it */
    bool weight;            /* it learns */
    bool used;              /* backward went through it, and let go of how it was made */
    bool seen;
    struct Tensor *next;    /* for lists while working */
} Tensor;

static int64_t tn_serial, tn_alive, tn_bytes;
static bool tn_recording = true;

static void tn_start(void) {
    if (!tn_do.block) tn_pick("best");
}

/* Freed memory is kept for the next tensor of the same size. Each step of
 * learning makes the same sizes again, and fresh memory from the system is
 * slow the first time it's touched. */
typedef struct TnSpare {
    struct TnSpare *next;
} TnSpare;
static struct {
    int64_t n;
    TnSpare *first;
} tn_spares[256];
static int64_t tn_spare_bytes;

static void tn_empty_spares(int i) {
    while (tn_spares[i].first) {
        TnSpare *s = tn_spares[i].first;
        tn_spares[i].first = s->next;
        tn_spare_bytes -= tn_spares[i].n * 4;
        free(s);
    }
}

static int tn_spare_place(int64_t n) { return (int)((uint64_t)n * 0x9e3779b97f4a7c15u >> 56); }

static float *tn_floats(int64_t n) {
    void *p = 0;
    if (n < 2) n = 2; /* room for a TnSpare */
    int i = tn_spare_place(n);
    if (tn_spares[i].n == n && tn_spares[i].first) {
        p = tn_spares[i].first;
        tn_spares[i].first = tn_spares[i].first->next;
        tn_spare_bytes -= n * 4;
    } else if (n > (int64_t)1 << 40 || posix_memalign(&p, 64, n * 4)) {
        for (int j = 0; j < 256; j++) tn_empty_spares(j);
        if (n > (int64_t)1 << 40 || posix_memalign(&p, 64, n * 4)) {
            TN_FAIL("there isn't enough memory for a tensor of %lld numbers.", (long long)n);
            return 0;
        }
    }
    tn_bytes += n * 4;
    rove_memory(n * 4);
    return p;
}

static void tn_drop(float **p, int64_t n) {
    if (!*p) return;
    if (n < 2) n = 2;
    tn_bytes -= n * 4;
    rove_memory(-n * 4);
    int i = tn_spare_place(n);
    if (tn_spares[i].n != n) {
        tn_empty_spares(i);
        tn_spares[i].n = n;
    }
    TnSpare *s = (TnSpare *)*p;
    s->next = tn_spares[i].first;
    tn_spares[i].first = s;
    tn_spare_bytes += n * 4;
    *p = 0;
    if (tn_spare_bytes > (int64_t)1 << 30) /* never sit on more than a gigabyte */
        for (int j = 0; j < 256; j++) tn_empty_spares(j);
}

/* A new tensor with this shape. Its numbers aren't set. Whoever asks
 * for it holds it. */
static Tensor *tn_new(int nd, const int64_t *shape) {
    tn_start();
    if (nd > TN_DIMS) return TN_NONE("a tensor can have at most %d dimensions, but this has %d.", TN_DIMS, nd);
    int64_t n = 1;
    for (int i = 0; i < nd; i++) {
        if (shape[i] < 0) return TN_NONE("a tensor's shape can't have a negative size, but got %lld.", (long long)shape[i]);
        if (__builtin_mul_overflow(n, shape[i], &n)) return TN_NONE("that shape is too big.");
    }
    float *data = tn_floats(n);
    if (!data) return 0;
    Tensor *t = calloc(1, sizeof *t);
    if (!t) {
        tn_drop(&data, n);
        return TN_NONE("there isn't enough memory for another tensor.");
    }
    t->serial = ++tn_serial;
    t->holders = 1;
    t->nd = nd;
    for (int i = 0; i < nd; i++) t->shape[i] = shape[i];
    t->n = n;
    t->data = data;
    tn_alive++;
    return t;
}

/* One holder fewer. The last one frees it, and lets go of what it was made
 * from, which can free those too. */
static void tn_let_go(Tensor *t) {
    Tensor *first = 0;
    if (t && !--t->holders) first = t;
    while (first) {
        t = first;
        first = t->next;
        for (int i = 0; i < 3; i++) {
            Tensor *p = t->from[i];
            if (p && !--p->holders) p->next = first, first = p;
        }
        tn_drop(&t->data, t->n);
        tn_drop(&t->grad, t->n);
        tn_drop(&t->m, t->n);
        tn_drop(&t->v, t->n);
        tn_drop(&t->extra, t->b);
        free(t);
        tn_alive--;
    }
}

/* Forget how it was made. Its numbers stay. */
static void tn_forget(Tensor *t) {
    for (int i = 0; i < 3; i++) {
        tn_let_go(t->from[i]);
        t->from[i] = 0;
    }
    tn_drop(&t->extra, t->b);
    t->op = TN_LEAF;
}

/* Remember how `t` was made, if anything it was made from needs gradients. */
static Tensor *tn_made(Tensor *t, int op, Tensor *a, Tensor *b, Tensor *c) {
    Tensor *from[3] = {a, b, c};
    if (tn_recording)
        for (int i = 0; i < 3; i++)
            if (from[i] && from[i]->needs) t->needs = true;
    if (t->needs) {
        t->op = op;
        for (int i = 0; i < 3; i++)
            if ((t->from[i] = from[i])) from[i]->holders++;
    } else tn_drop(&t->extra, t->b); /* that was for backward */
    return t;
}

static const char *tn_shape_text(const Tensor *t) {
    static char texts[4][160];
    static int turn;
    char *s = texts[turn++ & 3];
    int at = snprintf(s, 160, "[");
    for (int i = 0; i < t->nd; i++) at += snprintf(s + at, 160 - at, i ? ", %lld" : "%lld", (long long)t->shape[i]);
    snprintf(s + at, 160 - at, "]");
    return s;
}

/* ---- Working on several processors at once ---- */

#define TN_PIECE 16384 /* numbers in one turn of a long job: whole cache lines */

#define TN_MAX_THREADS 64

/* Workers wait for jobs without a lock: `job` counts up by 2 for each one,
 * and is odd while the next job is being set out. A worker says it's in a
 * job (busy) before it looks again at which job it is, so the one handing
 * out jobs only changes them when no worker is in one. The lock is only for
 * going to sleep and waking up. */
static struct {
    pthread_mutex_t lock;
    pthread_cond_t go;
    int started, want;
    pid_t owner;
    void (*work)(void *, int64_t);
    void *what;
    int64_t count, next; /* turns in this job, and the next one to take */
    int64_t job, busy, sleeping;
} tn_pool = {.lock = PTHREAD_MUTEX_INITIALIZER, .go = PTHREAD_COND_INITIALIZER};
static __thread bool tn_is_worker;

static void tn_take_turns(void) {
    int64_t i, count = tn_pool.count;
    while ((i = __atomic_fetch_add(&tn_pool.next, 1, __ATOMIC_RELAXED)) < count) tn_pool.work(tn_pool.what, i);
}

static inline void tn_pause(void) {
#if defined(__x86_64__)
    __builtin_ia32_pause();
#endif
}

/* Look for a new job for a moment before going to sleep: the next one is
 * usually microseconds away, and waking up takes longer than that. */
static int64_t tn_next_job(int64_t last) {
    for (int i = 0; i < 20000; i++) {
        int64_t job = __atomic_load_n(&tn_pool.job, __ATOMIC_SEQ_CST);
        if (job != last && !(job & 1)) return job;
        tn_pause();
    }
    pthread_mutex_lock(&tn_pool.lock);
    __atomic_add_fetch(&tn_pool.sleeping, 1, __ATOMIC_SEQ_CST);
    int64_t job;
    while ((job = __atomic_load_n(&tn_pool.job, __ATOMIC_SEQ_CST)) == last || (job & 1)) pthread_cond_wait(&tn_pool.go, &tn_pool.lock);
    __atomic_sub_fetch(&tn_pool.sleeping, 1, __ATOMIC_SEQ_CST);
    pthread_mutex_unlock(&tn_pool.lock);
    return job;
}

static void *tn_worker(void *number) {
    tn_is_worker = true;
    int64_t last = __atomic_load_n(&tn_pool.job, __ATOMIC_SEQ_CST) & ~(int64_t)1;
    for (;;) {
        last = tn_next_job(last);
        if ((intptr_t)number >= __atomic_load_n(&tn_pool.want, __ATOMIC_RELAXED)) continue;
        __atomic_add_fetch(&tn_pool.busy, 1, __ATOMIC_SEQ_CST);
        if (__atomic_load_n(&tn_pool.job, __ATOMIC_SEQ_CST) == last) tn_take_turns();
        __atomic_sub_fetch(&tn_pool.busy, 1, __ATOMIC_SEQ_CST);
    }
    return 0;
}

static int64_t tn_threads(void) {
    if (!tn_pool.want) {
        long n = sysconf(_SC_NPROCESSORS_ONLN);
        tn_pool.want = n < 1 ? 1 : n > TN_MAX_THREADS ? TN_MAX_THREADS : (int)n;
    }
    return tn_pool.want;
}

static void tn_set_threads(int64_t n) {
    __atomic_store_n(&tn_pool.want, n < 1 ? 1 : n > TN_MAX_THREADS ? TN_MAX_THREADS : (int)n, __ATOMIC_RELAXED);
}

static void tn_wait_for_workers(void) {
    for (int64_t tries = 0; __atomic_load_n(&tn_pool.busy, __ATOMIC_SEQ_CST); tries++) {
        if (tries < 100000) tn_pause();
        else sched_yield();
    }
}

/* work(what, i) for every i below count, shared out if there's enough to do. */
static void tn_share(int64_t count, bool worth_it, void (*work)(void *, int64_t), void *what) {
    int threads = (int)tn_threads();
    if (count < 2 || threads < 2 || !worth_it || tn_is_worker) {
        for (int64_t i = 0; i < count; i++) work(what, i);
        return;
    }
    if (tn_pool.owner != getpid()) { /* a forked copy of a program has none of its threads */
        tn_pool.owner = getpid();
        tn_pool.started = 0;
        tn_pool.busy = 0;
        tn_pool.sleeping = 0;
        tn_pool.job &= ~(int64_t)1;
        pthread_mutex_init(&tn_pool.lock, 0);
        pthread_cond_init(&tn_pool.go, 0);
    }
    while (tn_pool.started < threads - 1) {
        pthread_t t;
        if (pthread_create(&t, 0, tn_worker, (void *)(intptr_t)(tn_pool.started + 1))) break;
        pthread_detach(t);
        tn_pool.started++;
    }
    __atomic_add_fetch(&tn_pool.job, 1, __ATOMIC_SEQ_CST); /* odd: setting out */
    tn_wait_for_workers();                                  /* anyone still looking at the last job */
    tn_pool.work = work;
    tn_pool.what = what;
    tn_pool.count = count;
    tn_pool.next = 0;
    __atomic_add_fetch(&tn_pool.job, 1, __ATOMIC_SEQ_CST); /* even: ready */
    if (__atomic_load_n(&tn_pool.sleeping, __ATOMIC_SEQ_CST)) {
        pthread_mutex_lock(&tn_pool.lock);
        pthread_cond_broadcast(&tn_pool.go);
        pthread_mutex_unlock(&tn_pool.lock);
    }
    tn_is_worker = true; /* work inside work isn't shared again */
    tn_take_turns();
    tn_is_worker = false;
    tn_wait_for_workers(); /* every turn is taken: wait for the ones still being done */
}

/* A long array, cut into pieces for tn_share. */
typedef struct {
    void (*f)(const float *, float *, int64_t);
    void (*back)(const float *, const float *, float *, int64_t);
    const float *x;
    const float *g;
    float *y;
    int64_t n;
} TnPieces;

static void tn_piece(void *what, int64_t i) {
    TnPieces *p = what;
    int64_t at = i * TN_PIECE, n = TN_MIN(TN_PIECE, p->n - at);
    if (p->back) p->back(p->x + at, p->g + at, p->y + at, n);
    else p->f(p->x + at, p->y + at, n);
}

/* y = f(x), or with g, y += back(x, g), shared out in pieces. */
static void tn_over_back(void (*f)(const float *, float *, int64_t), void (*back)(const float *, const float *, float *, int64_t),
                         const float *x, const float *g, float *y, int64_t n) {
    TnPieces p = {f, back, x, g, y, n};
    tn_share((n + TN_PIECE - 1) / TN_PIECE, true, tn_piece, &p);
}

static void tn_over(void (*f)(const float *, float *, int64_t), const float *x, const float *g, float *y, int64_t n) {
    tn_over_back(f, g ? tn_do.gelu_back : 0, x, g, y, n);
}

/* Copies, shared out when they're big: `count` runs of `size` numbers. */
typedef struct {
    const float *from;
    float *to;
    int64_t size, from_step, to_step, per_turn, count;
} TnCopy;

static void tn_copy_turn(void *what, int64_t turn) {
    TnCopy *w = what;
    int64_t end = TN_MIN((turn + 1) * w->per_turn, w->count);
    for (int64_t i = turn * w->per_turn; i < end; i++) memcpy(w->to + i * w->to_step, w->from + i * w->from_step, w->size * 4);
}

static void tn_copy(const float *from, int64_t from_step, float *to, int64_t to_step, int64_t size, int64_t count) {
    if (count == 1 && size > TN_PIECE) { /* one long run: cut it up */
        int64_t whole = size / TN_PIECE * TN_PIECE;
        tn_copy(from, TN_PIECE, to, TN_PIECE, TN_PIECE, whole / TN_PIECE);
        memcpy(to + whole, from + whole, (size - whole) * 4);
        return;
    }
    int64_t per_turn = size >= TN_PIECE ? 1 : TN_PIECE / (size ? size : 1);
    TnCopy w = {from, to, size, from_step, to_step, per_turn, count};
    tn_share((count + per_turn - 1) / per_turn, size * count > 4 * TN_PIECE, tn_copy_turn, &w);
}

/* to[j] += the sum of rows[i * n + j] over `count` rows. Each turn adds up
 * some of the rows on its own, and then the turns' sums are added. */
typedef struct {
    const float *rows;
    float *sums;
    int64_t n, count, per_turn;
} TnRowSums;

static void tn_row_sums_turn(void *what, int64_t turn) {
    TnRowSums *w = what;
    float *sum = w->sums + turn * w->n;
    int64_t end = TN_MIN((turn + 1) * w->per_turn, w->count);
    memset(sum, 0, w->n * 4);
    for (int64_t i = turn * w->per_turn; i < end; i++) tn_do.add(w->rows + i * w->n, sum, w->n);
}

static bool tn_row_sums(const float *rows, int64_t n, int64_t count, float *to) {
    int64_t threads = tn_threads();
    if (threads < 2 || n * count < 4 * TN_PIECE) {
        for (int64_t i = 0; i < count; i++) tn_do.add(rows + i * n, to, n);
        return true;
    }
    int64_t turns = TN_MIN(count, 2 * threads), per_turn = (count + turns - 1) / turns;
    turns = (count + per_turn - 1) / per_turn;
    float *sums = tn_floats(turns * n);
    if (!sums) return false;
    TnRowSums w = {rows, sums, n, count, per_turn};
    tn_share(turns, true, tn_row_sums_turn, &w);
    for (int64_t i = 0; i < turns; i++) tn_do.add(sums + i * n, to, n);
    tn_drop(&sums, turns * n);
    return true;
}

/* to[i * to_step ...] += from[i * from_step ...], `size` numbers, for each i. */
typedef struct {
    const float *from;
    float *to;
    int64_t size, from_step, to_step, count;
} TnAddRuns;

static void tn_add_runs_turn(void *what, int64_t i) {
    TnAddRuns *w = what;
    tn_do.add(w->from + i * w->from_step, w->to + i * w->to_step, w->size);
}

static void tn_zero_piece(void *what, int64_t i) {
    Tensor *t = what;
    int64_t at = i * TN_PIECE;
    memset(t->grad + at, 0, TN_MIN(TN_PIECE, t->n - at) * 4);
}

static bool tn_grad(Tensor *t) {
    if (t->grad) return true;
    if (!(t->grad = tn_floats(t->n))) return false;
    tn_share((t->n + TN_PIECE - 1) / TN_PIECE, t->n > 4 * TN_PIECE, tn_zero_piece, t);
    return true;
}

/* ---- Multiplying grids: c += a * b ---- */

/* A grid to read: item (i, j) is at p[i * row + j * column], so a grid on
 * its side is the same grid with the two steps swapped. */
typedef struct {
    const float *p;
    int64_t row, column;
} TnGrid;

#define TN_DEEP 256
#define TN_TALL 96 /* a multiple of the block's 6 rows */

typedef struct {
    TnGrid a, b;
    float *packed_b; /* all of b, cut into strips as wide as a block */
    float *c;
    bool fresh;         /* c hasn't been set: start its rows at `shift`, or 0 */
    const float *shift;
    int64_t m, k, n, tall, wide; /* each turn does tall rows and wide columns of c */
    int64_t c_row;               /* the next row of c is this far on */
} TnMultiply;

/* Pack one strip of b. */
static void tn_pack_strip(void *what, int64_t turn) {
    TnMultiply *w = what;
    int width = tn_do.width;
    int64_t j = turn * width, here = TN_MIN(width, w->n - j);
    float *to = w->packed_b + j * w->k;
    const float *from = w->b.p + j * w->b.column;
    if (w->b.row == 1 && here == width && width <= 16) { /* b on its side: turn it a square at a time */
        int64_t p = 0;
        for (; p + 16 <= w->k; p += 16) {
            float tile[16][16];
            for (int q = 0; q < width; q++) memcpy(tile[q], from + q * w->b.column + p, 64);
            for (int r = 0; r < 16; r++)
                for (int q = 0; q < width; q++) to[(p + r) * width + q] = tile[q][r];
        }
        for (; p < w->k; p++)
            for (int q = 0; q < width; q++) to[p * width + q] = from[q * w->b.column + p];
        return;
    }
    for (int64_t p = 0; p < w->k; p++, to += width, from += w->b.row) {
        if (w->b.column == 1 && here == width) memcpy(to, from, width * 4);
        else {
            for (int64_t q = 0; q < here; q++) to[q] = from[q * w->b.column];
            for (int64_t q = here; q < width; q++) to[q] = 0;
        }
    }
}

/* Work out a tile of c, a depth of b at a time. */
static void tn_multiply_rows(void *what, int64_t turn) {
    TnMultiply *w = what;
    int width = tn_do.width;
    int64_t across = (w->n + w->wide - 1) / w->wide;
    int64_t top = turn / across * w->tall, rows = TN_MIN(w->tall, w->m - top);
    int64_t left = turn % across * w->wide, right = TN_MIN(left + w->wide, w->n);
    float packed[TN_TALL * TN_DEEP] __attribute__((aligned(64))); /* rows of a that can't be read where they are */
    if (w->fresh) for (int64_t i = top; i < top + rows; i++) {
        if (w->shift) memcpy(w->c + i * w->c_row + left, w->shift + left, (right - left) * 4);
        else memset(w->c + i * w->c_row + left, 0, (right - left) * 4);
    }
    for (int64_t deep = 0; deep < w->k; deep += TN_DEEP) {
        int64_t depth = TN_MIN(TN_DEEP, w->k - deep);
        for (int64_t i = 0; i < rows; i += 6) {
            float *to = packed + i * depth;
            int64_t here = TN_MIN(6, rows - i);
            const float *from = w->a.p + (top + i) * w->a.row + deep * w->a.column;
            if (here == 6 && w->a.column == 1) continue; /* fine where it is */
            for (int64_t p = 0; p < depth; p++, to += 6, from += w->a.column) {
                if (here == 6 && w->a.row == 1) for (int r = 0; r < 6; r++) to[r] = from[r];
                else {
                    for (int64_t r = 0; r < here; r++) to[r] = from[r * w->a.row];
                    for (int64_t r = here; r < 6; r++) to[r] = 0;
                }
            }
        }
        for (int64_t j = left; j < right; j += width) {
            const float *b = w->packed_b + j * w->k + deep * width;
            int64_t columns = TN_MIN(width, right - j);
            for (int64_t i = 0; i < rows; i += 6) {
                float *c = w->c + (top + i) * w->c_row + j;
                int64_t here = TN_MIN(6, rows - i), row = 1, column = 6;
                const float *a = packed + i * depth;
                if (here == 6 && w->a.column == 1) a = w->a.p + (top + i) * w->a.row + deep, row = w->a.row, column = 1;
                if (here == 6 && columns == width) {
                    tn_do.block(depth, a, row, column, b, c, w->c_row);
                    continue;
                }
                float some[6 * 32] __attribute__((aligned(64))) = {0}; /* an edge: do a whole block to one side */
                tn_do.block(depth, a, row, column, b, some, width);
                for (int64_t r = 0; r < here; r++)
                    for (int64_t q = 0; q < columns; q++) c[r * w->c_row + q] += some[r * width + q];
            }
        }
    }
}

/* A few rows of a, times b: each turn does some columns of c, straight
 * from b, with no packing. This is what writing one token at a time does. */
typedef struct {
    TnGrid a, b;
    float *c;
    int64_t c_row, m, k, n, per_turn;
    bool fresh;
    const float *shift;
} TnFew;

static void tn_few_turn(void *what, int64_t turn) {
    TnFew *w = what;
    int64_t left = turn * w->per_turn, right = TN_MIN(left + w->per_turn, w->n);
    for (int64_t i = 0; i < w->m; i++) {
        float *c = w->c + i * w->c_row;
        const float *a = w->a.p + i * w->a.row;
        if (w->fresh) for (int64_t j = left; j < right; j++) c[j] = w->shift ? w->shift[j] : 0;
        if (w->b.row == 1 && w->a.column == 1) { /* b on its side: each column of b is a row in memory */
            int64_t j = left;
            for (; j + 4 <= right; j += 4) tn_do.dot4(a, w->b.p + j * w->b.column, w->b.column, w->k, c + j);
            for (; j < right; j++) c[j] += tn_do.dot(a, w->b.p + j * w->b.column, w->k);
        }
        else if (w->b.column == 1)
            for (int64_t p = 0; p < w->k; p++) tn_do.add_times(w->b.p + p * w->b.row + left, a[p * w->a.column], c + left, right - left);
        else
            for (int64_t j = left; j < right; j++)
                for (int64_t p = 0; p < w->k; p++) c[j] += a[p * w->a.column] * w->b.p[p * w->b.row + j * w->b.column];
    }
}

/* c += a * b, or c = a * b + shift when it's fresh. Row i of c starts at
 * c + i * c_row. */
static bool tn_multiply_into(TnGrid a, TnGrid b, float *c, int64_t c_row, int64_t m, int64_t k, int64_t n, bool fresh, const float *shift) {
    int width = tn_do.width;
    if (!m || !n || (!k && !fresh)) return true;
    if (m <= 3) {
        int64_t per_turn = TN_MAX(64, (n + 4 * tn_threads() - 1) / (4 * tn_threads()));
        TnFew w = {a, b, c, c_row, m, k, n, per_turn, fresh, shift};
        tn_share((n + per_turn - 1) / per_turn, m * k * n > 100000, tn_few_turn, &w);
        return true;
    }
    int64_t strips = (n + width - 1) / width, room = k * strips * width + 16;
    /* Kept for the next multiply on this thread: most are the same size. */
    static __thread float *packed;
    static __thread int64_t packed_room;
    if (room > packed_room) {
        free(packed);
        packed_room = 0;
        if (posix_memalign((void **)&packed, 64, room * 4)) return packed = 0, false;
        packed_room = room;
    }
    /* A turn is a tile of whole blocks: as tall as fits, and cut across
     * too when there aren't enough rows to go round. */
    int64_t threads = tn_threads(), tiles = (m + TN_TALL - 1) / TN_TALL, across = 1;
    int64_t tall = ((m + tiles - 1) / tiles + 5) / 6 * 6; /* never above TN_TALL: that's the room for packing */
    /* Tall tiles read each strip of b more times while it's close at hand,
     * so cut across first, and make them shorter only when that isn't enough. */
    while ((m + tall - 1) / tall * across < 3 * threads) {
        if (across < strips) across++;
        else if (tall > 6) tall -= 6;
        else break;
    }
    int64_t wide = (strips + across - 1) / across * width;
    TnMultiply w = {a, b, packed, c, fresh, shift, m, k, n, tall, wide, c_row};
    tn_share(strips, k * n > 100000, tn_pack_strip, &w);
    tn_share((m + tall - 1) / tall * ((n + wide - 1) / wide), m * k * n > 1000000, tn_multiply_rows, &w);
    return true;
}

static bool tn_multiply(TnGrid a, TnGrid b, float *c, int64_t m, int64_t k, int64_t n, bool fresh, const float *shift) {
    return tn_multiply_into(a, b, c, n, m, k, n, fresh, shift);
}

/* Many grids at once: each c[i] += a[i] * b[i]. */
typedef struct {
    TnGrid a, b;
    float *c;
    bool fresh;
    const float *shift;
    int64_t count, m, k, n;
    bool failed;
} TnBatch;

static void tn_batch_turn(void *what, int64_t i) {
    TnBatch *w = what;
    TnGrid a = w->a, b = w->b;
    a.p += i * w->m * w->k;
    b.p += i * w->k * w->n;
    if (!tn_multiply(a, b, w->c + i * w->m * w->n, w->m, w->k, w->n, w->fresh, w->shift)) w->failed = true;
}

static bool tn_multiply_all(TnBatch w) {
    /* A few big grids are shared out row by row, many small ones grid by grid. */
    if (w.count >= tn_threads()) tn_share(w.count, w.count * w.m * w.k * w.n > 1000000, tn_batch_turn, &w);
    else for (int64_t i = 0; i < w.count; i++) tn_batch_turn(&w, i);
    return !w.failed || TN_FAIL("there isn't enough memory to multiply these.");
}

/* ---- Making tensors, and reading and writing their numbers ---- */

/* The shape is built up one size at a time, since C can't take a Rove list. */
static int64_t tn_shape_now[TN_DIMS + 1];
static int tn_shape_count;
static void tn_shape_start(void) { tn_shape_count = 0; }
static void tn_shape_add(int64_t n) {
    if (tn_shape_count < TN_DIMS + 1) tn_shape_now[tn_shape_count++] = n;
}

static Tensor *tn_filled(double x) {
    Tensor *t = tn_new(tn_shape_count, tn_shape_now);
    if (!t) return 0;
    for (int64_t i = 0; i < t->n; i++) t->data[i] = (float)x;
    return t;
}

static uint64_t tn_random_state;
static uint64_t tn_random_next(void) { /* splitmix64 */
    uint64_t z = tn_random_state += 0x9e3779b97f4a7c15u;
    z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9u;
    z = (z ^ z >> 27) * 0x94d049bb133111ebu;
    return z ^ z >> 31;
}
static double tn_random_unit(void) { return (tn_random_next() >> 11) * (1.0 / 9007199254740992.0); }

/* Random numbers: evenly from low to high, or in a bell shape around 0. */
static Tensor *tn_random(int64_t seed, bool bell, double low, double high) {
    Tensor *t = tn_new(tn_shape_count, tn_shape_now);
    if (!t) return 0;
    tn_random_state = (uint64_t)seed;
    for (int64_t i = 0; i < t->n; i++) {
        double u = tn_random_unit();
        t->data[i] = (float)(bell ? sqrt(-2 * log(1 - u)) * cos(6.283185307179586 * tn_random_unit()) * high : low + u * (high - low));
    }
    return t;
}

static bool tn_set(Tensor *t, int64_t i, double x) {
    if (i < 0 || i >= t->n) return TN_FAIL("there's no number at position %lld.", (long long)i);
    t->data[i] = (float)x;
    return true;
}

static double tn_at(const Tensor *t, int64_t i) { return i >= 0 && i < t->n ? t->data[i] : 0; }
/* Whether a goes before b, largest first. Something that isn't a number (0 / 0,
 * say) goes before everything, so a mistake shows instead of getting lost. */
static inline bool tn_tops(float a, float b) { return a > b || (a != a && b == b); }

static int64_t tn_rank(const Tensor *t) { return t->nd; }
static int64_t tn_size(const Tensor *t, int64_t i) { return i >= 0 && i < t->nd ? t->shape[i] : 0; }
static int64_t tn_memory(void) { return tn_bytes; }
static int64_t tn_count(void) { return tn_alive; }

/* ---- Learning on or off ---- */

static bool tn_weight(Tensor *t) {
    tn_forget(t);
    t->used = false;
    t->needs = t->weight = true;
    return true;
}

static bool tn_record(bool on) {
    bool before = tn_recording;
    tn_recording = on;
    return before;
}

/* ---- Two tensors, number by number ---- */

/* Steps through two shapes that are stretched to fit each other. */
typedef struct {
    int nd;
    int64_t shape[TN_DIMS], step_a[TN_DIMS], step_b[TN_DIMS];
} TnFit;

static bool tn_fit(const Tensor *a, const Tensor *b, TnFit *f) {
    f->nd = a->nd > b->nd ? a->nd : b->nd;
    int64_t sa = 1, sb = 1;
    for (int i = f->nd - 1; i >= 0; i--) {
        int ia = i - (f->nd - a->nd), ib = i - (f->nd - b->nd);
        int64_t na = ia < 0 ? 1 : a->shape[ia], nb = ib < 0 ? 1 : b->shape[ib];
        if (na != nb && na != 1 && nb != 1)
            return TN_FAIL("can't match the shapes %s and %s. From the right, each size must be the same, or 1.", tn_shape_text(a), tn_shape_text(b));
        f->shape[i] = na == 1 ? nb : na;
        f->step_a[i] = na == 1 ? 0 : sa;
        f->step_b[i] = nb == 1 ? 0 : sb;
        sa *= na;
        sb *= nb;
    }
    return true;
}

/* Runs the code given for each line of the last dimension. In it: pa and pb are where
 * the line starts in a and b, at where it starts in the answer, n its
 * length, and sa and sb the steps along it. */
#define TN_LINES(f, ...)                                                                      \
    do {                                                                                      \
        int last = (f).nd - 1;                                                                \
        int64_t n = last < 0 ? 1 : (f).shape[last], sa = last < 0 ? 0 : (f).step_a[last];     \
        int64_t sb = last < 0 ? 0 : (f).step_b[last], pa = 0, pb = 0, at = 0, lines = 1;      \
        int64_t index[TN_DIMS] = {0};                                                         \
        for (int d = 0; d < last; d++) lines *= (f).shape[d];                                 \
        if (!n) lines = 0;                                                                    \
        for (int64_t line = 0; line < lines; line++, at += n) {                               \
            __VA_ARGS__                                                                       \
            for (int d = last - 1; d >= 0; d--) {                                             \
                pa += (f).step_a[d];                                                          \
                pb += (f).step_b[d];                                                          \
                if (++index[d] < (f).shape[d]) break;                                         \
                pa -= (f).step_a[d] * (f).shape[d];                                           \
                pb -= (f).step_b[d] * (f).shape[d];                                           \
                index[d] = 0;                                                                 \
            }                                                                                 \
        }                                                                                     \
    } while (0)

/* Whether `larger` or `smaller` takes a rather than b. If either isn't a
 * number, the answer isn't one. */
#define TN_FIRST(test, a, b) ((a) test (b) || (a) != (a))

static Tensor *tn_pair(Tensor *a, Tensor *b, int op) {
    TnFit f;
    if (!tn_fit(a, b, &f)) return 0;
    Tensor *t = tn_new(f.nd, f.shape);
    if (!t) return 0;
    const float *x = a->data, *y = b->data;
    float *z = t->data;
    TN_LINES(f, {
        const float *p = x + pa, *q = y + pb;
        float *o = z + at;
        if (op == TN_ADD && sa == 1 && sb == 1) tn_do.plus(p, q, o, n);
        else if (op == TN_ADD) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] + q[i * sb];
        else if (op == TN_SUB) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] - q[i * sb];
        else if (op == TN_MUL) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] * q[i * sb];
        else if (op == TN_DIV) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] / q[i * sb];
        else if (op == TN_LARGER) for (int64_t i = 0; i < n; i++) o[i] = TN_FIRST(>=, p[i * sa], q[i * sb]) ? p[i * sa] : q[i * sb];
        else if (op == TN_SMALLER) for (int64_t i = 0; i < n; i++) o[i] = TN_FIRST(<=, p[i * sa], q[i * sb]) ? p[i * sa] : q[i * sb];
        else if (op == TN_ABOVE) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] > q[i * sb];
        else if (op == TN_BELOW) for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] < q[i * sb];
        else for (int64_t i = 0; i < n; i++) o[i] = p[i * sa] == q[i * sb];
    });
    if (op >= TN_ABOVE) return t;
    return tn_made(t, op, a, b, 0);
}

static Tensor *tn_add(Tensor *a, Tensor *b) { return tn_pair(a, b, TN_ADD); }
static Tensor *tn_sub(Tensor *a, Tensor *b) { return tn_pair(a, b, TN_SUB); }
static Tensor *tn_mul(Tensor *a, Tensor *b) { return tn_pair(a, b, TN_MUL); }
static Tensor *tn_div(Tensor *a, Tensor *b) { return tn_pair(a, b, TN_DIV); }
/* op: 0 the larger of each pair, 1 the smaller, 2 1 where a > b and 0
 * elsewhere, 3 where a < b, 4 where a == b. */
static Tensor *tn_compare(Tensor *a, Tensor *b, int64_t op) {
    static const int ops[] = {TN_LARGER, TN_SMALLER, TN_ABOVE, TN_BELOW, TN_EQUAL};
    return op >= 0 && op < 5 ? tn_pair(a, b, ops[op]) : TN_NONE("unknown op");
}

/* The gradient of one of the two (x, and the other is y) when each of its
 * numbers was used very many times: added up in 64 bits. */
static bool tn_pair_back_many(Tensor *t, Tensor *a, Tensor *b, bool second) {
    Tensor *x = second ? b : a;
    double *sums = calloc(x->n ? x->n : 1, 8);
    if (!sums) return false;
    TnFit f;
    tn_fit(a, b, &f);
    int op = t->op;
    TN_LINES(f, {
        const float *p = a->data + pa, *q = b->data + pb, *from = t->grad + at;
        double *to = sums + (second ? pb : pa);
        int64_t s = second ? sb : sa;
        if (op == TN_ADD || (op == TN_SUB && !second)) for (int64_t i = 0; i < n; i++) to[i * s] += from[i];
        else if (op == TN_SUB) for (int64_t i = 0; i < n; i++) to[i * s] -= from[i];
        else if (op == TN_MUL && second) for (int64_t i = 0; i < n; i++) to[i * s] += from[i] * p[i * sa];
        else if (op == TN_MUL) for (int64_t i = 0; i < n; i++) to[i * s] += from[i] * q[i * sb];
        else if (op == TN_DIV && second) for (int64_t i = 0; i < n; i++) to[i * s] -= from[i] * p[i * sa] / (q[i * sb] * q[i * sb]);
        else if (op == TN_DIV) for (int64_t i = 0; i < n; i++) to[i * s] += from[i] / q[i * sb];
        else for (int64_t i = 0; i < n; i++)
            if ((op == TN_LARGER ? TN_FIRST(>=, p[i * sa], q[i * sb]) : TN_FIRST(<=, p[i * sa], q[i * sb])) != second) to[i * s] += from[i];
    });
    for (int64_t i = 0; i < x->n; i++) x->grad[i] += (float)sums[i];
    free(sums);
    return true;
}

static void tn_pair_back(Tensor *t, Tensor *a, Tensor *b) {
    TnFit f;
    tn_fit(a, b, &f);
    const float *x = a->data, *y = b->data, *g = t->grad;
    int op = t->op;
    if (op == TN_ADD && a->n == t->n && b->n == t->n) { /* the usual case, like adding a layer's work */
        if (a->needs) tn_over(tn_do.add, g, 0, a->grad, t->n);
        if (b->needs) tn_over(tn_do.add, g, 0, b->grad, t->n);
        return;
    }
    if (a->needs && !(a->n && t->n / a->n > TN_MANY && tn_pair_back_many(t, a, b, false))) TN_LINES(f, {
        float *to = a->grad + pa;
        const float *q = y + pb, *from = g + at;
        if ((op == TN_ADD || op == TN_SUB) && sa == 1) tn_do.add(from, to, n);
        else if (op == TN_ADD || op == TN_SUB) for (int64_t i = 0; i < n; i++) to[i * sa] += from[i];
        else if (op == TN_MUL) for (int64_t i = 0; i < n; i++) to[i * sa] += from[i] * q[i * sb];
        else if (op == TN_DIV) for (int64_t i = 0; i < n; i++) to[i * sa] += from[i] / q[i * sb];
        else {
            const float *p = x + pa;
            for (int64_t i = 0; i < n; i++)
                if (op == TN_LARGER ? TN_FIRST(>=, p[i * sa], q[i * sb]) : TN_FIRST(<=, p[i * sa], q[i * sb])) to[i * sa] += from[i];
        }
    });
    if (b->needs && !(b->n && t->n / b->n > TN_MANY && tn_pair_back_many(t, a, b, true))) TN_LINES(f, {
        float *to = b->grad + pb;
        const float *p = x + pa, *q = y + pb, *from = g + at;
        if (op == TN_ADD && sb == 1) tn_do.add(from, to, n);
        else if (op == TN_ADD) for (int64_t i = 0; i < n; i++) to[i * sb] += from[i];
        else if (op == TN_SUB) for (int64_t i = 0; i < n; i++) to[i * sb] -= from[i];
        else if (op == TN_MUL) for (int64_t i = 0; i < n; i++) to[i * sb] += from[i] * p[i * sa];
        else if (op == TN_DIV) for (int64_t i = 0; i < n; i++) to[i * sb] -= from[i] * p[i * sa] / (q[i * sb] * q[i * sb]);
        else for (int64_t i = 0; i < n; i++)
            if (op == TN_LARGER ? !TN_FIRST(>=, p[i * sa], q[i * sb]) : !TN_FIRST(<=, p[i * sa], q[i * sb])) to[i * sb] += from[i];
    });
}

/* ---- One tensor, number by number ---- */

static Tensor *tn_each(Tensor *a, int64_t op, double power) {
    Tensor *t = tn_new(a->nd, a->shape);
    if (!t) return 0;
    const float *x = a->data;
    float *y = t->data;
    int64_t n = t->n;
    switch (op) {
    case TN_EXP: tn_over(tn_do.exp, x, 0, y, n); break;
    case TN_GELU: tn_over(tn_do.gelu, x, 0, y, n); break;
    case TN_LOG: for (int64_t i = 0; i < n; i++) y[i] = logf(x[i]); break;
    case TN_SQRT: for (int64_t i = 0; i < n; i++) y[i] = sqrtf(x[i]); break;
    case TN_RELU: for (int64_t i = 0; i < n; i++) y[i] = x[i] <= 0 ? 0 : x[i]; break; /* nan stays */
    case TN_TANH: for (int64_t i = 0; i < n; i++) y[i] = tanhf(x[i]); break;
    case TN_SIGMOID: for (int64_t i = 0; i < n; i++) y[i] = 1 / (1 + expf(-x[i])); break;
    case TN_ABS: for (int64_t i = 0; i < n; i++) y[i] = fabsf(x[i]); break;
    case TN_SILU: tn_over(tn_do.silu, x, 0, y, n); break;
    case TN_POWER:
        if (!(t->extra = tn_floats(1))) { tn_let_go(t); return 0; }
        t->b = 1;
        t->extra[0] = (float)power;
        for (int64_t i = 0; i < n; i++) y[i] = powf(x[i], (float)power);
        break;
    default: tn_let_go(t); return TN_NONE("unknown op");
    }
    return tn_made(t, (int)op, a, 0, 0);
}

static void tn_each_back(Tensor *t, Tensor *a) {
    const float *x = a->data, *y = t->data, *g = t->grad;
    float *to = a->grad;
    int64_t n = t->n;
    switch (t->op) {
    case TN_EXP: for (int64_t i = 0; i < n; i++) to[i] += g[i] * y[i]; break;
    case TN_LOG: for (int64_t i = 0; i < n; i++) to[i] += g[i] / x[i]; break;
    case TN_SQRT: for (int64_t i = 0; i < n; i++) to[i] += g[i] * 0.5f / y[i]; break;
    case TN_RELU: for (int64_t i = 0; i < n; i++) to[i] += x[i] <= 0 ? 0 : g[i]; break;
    case TN_GELU: tn_over(0, x, g, to, n); break;
    case TN_TANH: for (int64_t i = 0; i < n; i++) to[i] += g[i] * (1 - y[i] * y[i]); break;
    case TN_SIGMOID: for (int64_t i = 0; i < n; i++) to[i] += g[i] * y[i] * (1 - y[i]); break;
    case TN_ABS: for (int64_t i = 0; i < n; i++) to[i] += x[i] > 0 ? g[i] : x[i] < 0 ? -g[i] : 0; break;
    case TN_SILU: tn_over_back(0, tn_do.silu_back, x, g, to, n); break;
    case TN_POWER: {
        float p = t->extra[0];
        if (p != 0) for (int64_t i = 0; i < n; i++) to[i] += g[i] * p * powf(x[i], p - 1); /* to the power 0 is always 1 */
    }
    }
}

/* ---- Multiply ---- */

/* How the grids in a and b line up: one big b for every row of a (when b is
 * a single grid), or as many grids in b as in a. */
static bool tn_grids(const Tensor *a, const Tensor *b, int64_t *count, int64_t *m, int64_t *k, int64_t *n) {
    if (a->nd < 2 || b->nd < 2) return TN_FAIL("it needs grids (2 dimensions or more), but got the shapes %s and %s.", tn_shape_text(a), tn_shape_text(b));
    *m = a->shape[a->nd - 2], *k = a->shape[a->nd - 1], *n = b->shape[b->nd - 1], *count = 1;
    bool fits = b->shape[b->nd - 2] == *k;
    for (int i = 0; i < a->nd - 2; i++) *count *= a->shape[i];
    if (b->nd == 2) *m *= *count, *count = 1;
    else {
        fits = fits && a->nd == b->nd;
        for (int i = 0; fits && i < a->nd - 2; i++) fits = a->shape[i] == b->shape[i];
    }
    return fits || TN_FAIL("can't match the shapes %s and %s. The last size of the first must be the same as the second-last size of the second, and any sizes before those must be the same.", tn_shape_text(a), tn_shape_text(b));
}

/* a * b, plus a shift for each column when there is one (is isn't 0). */
static Tensor *tn_layer(Tensor *a, Tensor *b, Tensor *shift) {
    int64_t count, m, k, n, shape[TN_DIMS];
    if (!tn_grids(a, b, &count, &m, &k, &n)) return 0;
    if (shift && (shift->nd != 1 || shift->n != n)) return TN_NONE("the shift needs the shape [%lld], but has %s.", (long long)n, tn_shape_text(shift));
    memcpy(shape, a->shape, sizeof shape);
    shape[a->nd - 1] = n;
    Tensor *t = tn_new(a->nd, shape);
    if (!t) return 0;
    if (!tn_multiply_all((TnBatch){{a->data, k, 1}, {b->data, n, 1}, t->data, true, shift ? shift->data : 0, count, m, k, n, false})) {
        tn_let_go(t);
        return 0;
    }
    return tn_made(t, TN_MATMUL, a, b, shift);
}

static bool tn_matmul_back(Tensor *t, Tensor *a, Tensor *b, Tensor *shift) {
    int64_t count, m, k, n;
    tn_grids(a, b, &count, &m, &k, &n);
    if (shift && shift->needs && n && !tn_row_sums(t->grad, n, t->n / n, shift->grad)) return false;
    /* a: the answer's gradient * b on its side. b: a on its side * the answer's gradient. */
    /* A gradient that isn't there yet is written straight in, not added to zeros. */
    bool fresh = a->needs && !a->grad;
    if (fresh && !(a->grad = tn_floats(a->n))) return false;
    if (a->needs && !tn_multiply_all((TnBatch){{t->grad, n, 1}, {b->data, 1, n}, a->grad, fresh, 0, count, m, n, k, false})) return false;
    fresh = b->needs && !b->grad;
    if (fresh && !(b->grad = tn_floats(b->n))) return false;
    return !b->needs || tn_multiply_all((TnBatch){{a->data, 1, k}, {t->grad, n, 1}, b->grad, fresh, 0, count, k, m, n, false});
}

static Tensor *tn_matmul(Tensor *a, Tensor *b) { return tn_layer(a, b, 0); }

/* How many lines of the last dimension there are, even when they're empty. */
static int64_t tn_lines(const Tensor *t) {
    int64_t lines = 1;
    for (int i = 0; i < t->nd - 1; i++) lines *= t->shape[i];
    return lines;
}

/* a times w on its side, plus shift if there is one: w is [out, in], the
 * way PyTorch's nn.Linear and Hugging Face's files keep it. */
static Tensor *tn_linear(Tensor *a, Tensor *w, Tensor *shift) {
    int64_t shape[TN_DIMS];
    if (a->nd < 1 || w->nd != 2 || a->shape[a->nd - 1] != w->shape[1])
        return TN_NONE("it needs numbers whose last size is the second size of a weight of shape [out, in], but got %s and %s.", tn_shape_text(a), tn_shape_text(w));
    int64_t k = w->shape[1], n = w->shape[0], m = tn_lines(a);
    if (shift && (shift->nd != 1 || shift->n != n)) return TN_NONE("the shift needs the shape [%lld], but has %s.", (long long)n, tn_shape_text(shift));
    memcpy(shape, a->shape, sizeof shape);
    shape[a->nd - 1] = n;
    Tensor *t = tn_new(a->nd, shape);
    if (!t) return 0;
    if (!tn_multiply((TnGrid){a->data, k, 1}, (TnGrid){w->data, 1, k}, t->data, m, k, n, true, shift ? shift->data : 0)) {
        tn_let_go(t);
        return TN_NONE("there isn't enough memory to multiply these.");
    }
    return tn_made(t, TN_LINEAR, a, w, shift);
}

static bool tn_linear_back(Tensor *t, Tensor *a, Tensor *w, Tensor *shift) {
    int64_t k = w->shape[1], n = w->shape[0], m = tn_lines(a);
    if (shift && shift->needs && n && !tn_row_sums(t->grad, n, t->n / n, shift->grad)) return false;
    bool fresh = a->needs && !a->grad;
    if (fresh && !(a->grad = tn_floats(a->n))) return false;
    if (a->needs && !tn_multiply((TnGrid){t->grad, n, 1}, (TnGrid){w->data, k, 1}, a->grad, m, n, k, fresh, 0)) return false;
    fresh = w->needs && !w->grad;
    if (fresh && !(w->grad = tn_floats(w->n))) return false;
    return !w->needs || tn_multiply((TnGrid){t->grad, 1, n}, (TnGrid){a->data, k, 1}, w->grad, n, m, k, fresh, 0);
}

/* ---- Changing the shape ---- */

/* y (+)= x with dimensions a and b swapped; `shape` is x's. */
typedef struct {
    const float *x;
    float *y;
    int64_t outer, middle, inner, na, nb;
    bool add;
} TnSwap;

static void tn_swap_turn(void *what, int64_t turn) {
    TnSwap *w = what;
    int64_t o = turn / w->nb, j = turn % w->nb, middle = w->middle, inner = w->inner, na = w->na, nb = w->nb;
    const float *x = w->x + o * na * middle * nb * inner;
    float *y = w->y + o * na * middle * nb * inner;
    for (int64_t q = 0; q < middle; q++)
        for (int64_t i = 0; i < na; i++) {
            const float *from = x + ((i * middle + q) * nb + j) * inner;
            float *to = y + ((j * middle + q) * na + i) * inner;
            if (w->add) tn_do.add(from, to, inner);
            else if (inner == 1) *to = *from;
            else memcpy(to, from, inner * 4);
        }
}

static void tn_swap_into(const float *x, float *y, int nd, const int64_t *shape, int a, int b, bool add) {
    TnSwap w = {x, y, 1, 1, 1, shape[a], shape[b], add};
    for (int i = 0; i < a; i++) w.outer *= shape[i];
    for (int i = a + 1; i < b; i++) w.middle *= shape[i];
    for (int i = b + 1; i < nd; i++) w.inner *= shape[i];
    int64_t all = w.outer * w.na * w.middle * w.nb * w.inner;
    tn_share(w.outer * w.nb, all > 4 * TN_PIECE, tn_swap_turn, &w);
}

static bool tn_axis(const Tensor *t, int64_t *axis) {
    int64_t given = *axis;
    if (*axis < 0) *axis += t->nd;
    return (*axis >= 0 && *axis < t->nd) || TN_FAIL("there's no dimension %lld in the shape %s.", (long long)given, tn_shape_text(t));
}

static Tensor *tn_swap(Tensor *x, int64_t a, int64_t b) {
    int64_t shape[TN_DIMS];
    if (!tn_axis(x, &a) || !tn_axis(x, &b)) return 0;
    if (a > b) { int64_t c = a; a = b; b = c; }
    memcpy(shape, x->shape, sizeof shape);
    shape[a] = x->shape[b];
    shape[b] = x->shape[a];
    Tensor *t = tn_new(x->nd, shape);
    if (!t) return 0;
    if (a == b) memcpy(t->data, x->data, x->n * 4);
    else tn_swap_into(x->data, t->data, x->nd, x->shape, (int)a, (int)b, false);
    t->a = a << 8 | b;
    return tn_made(t, TN_SWAP, x, 0, 0);
}

/* The same numbers in the shape given by tn_shape_add. One size can be -1:
 * whatever is left. */
static Tensor *tn_reshape(Tensor *x) {
    int64_t known = 1, shape[TN_DIMS + 1];
    int open = -1;
    memcpy(shape, tn_shape_now, sizeof shape);
    for (int i = 0; i < tn_shape_count; i++) {
        if (shape[i] == -1 && open < 0) open = i;
        else if (shape[i] < 0 || __builtin_mul_overflow(known, shape[i], &known)) return TN_NONE("a size can't be negative (one can be -1, for whatever is left).");
    }
    if (open >= 0 && known) shape[open] = x->n / known, known *= shape[open];
    if (known != x->n || (open >= 0 && shape[open] < 0)) return TN_NONE("the shape %s holds %lld numbers, which don't fit the new shape.", tn_shape_text(x), (long long)x->n);
    Tensor *t = tn_new(tn_shape_count, shape);
    if (!t) return 0;
    tn_copy(x->data, 0, t->data, 0, t->n, 1);
    return tn_made(t, TN_RESHAPE, x, 0, 0);
}

/* Items from..to (not including to) along one dimension. */
static Tensor *tn_part(Tensor *x, int64_t from, int64_t to, int64_t axis) {
    int64_t shape[TN_DIMS], outer = 1, inner = 1;
    if (!tn_axis(x, &axis)) return 0;
    int64_t size = x->shape[axis];
    if (from < 0) from += size;
    if (to < 0) to += size;
    if (from < 0 || to > size || from > to) return TN_NONE("%lld to %lld isn't inside a dimension of size %lld.", (long long)from, (long long)to, (long long)size);
    memcpy(shape, x->shape, sizeof shape);
    shape[axis] = to - from;
    for (int i = 0; i < axis; i++) outer *= shape[i];
    for (int i = (int)axis + 1; i < x->nd; i++) inner *= shape[i];
    Tensor *t = tn_new(x->nd, shape);
    if (!t) return 0;
    tn_copy(x->data + from * inner, size * inner, t->data, (to - from) * inner, (to - from) * inner, outer);
    t->a = axis;
    t->start = from;
    return tn_made(t, TN_PART, x, 0, 0);
}

static Tensor *tn_stack(Tensor *a, Tensor *b, int64_t axis) {
    int64_t shape[TN_DIMS], outer = 1, inner = 1;
    if (!tn_axis(a, &axis)) return 0;
    bool fits = a->nd == b->nd;
    for (int i = 0; fits && i < a->nd; i++) fits = i == axis || a->shape[i] == b->shape[i];
    if (!fits) return TN_NONE("the shapes %s and %s must be the same, apart from dimension %lld.", tn_shape_text(a), tn_shape_text(b), (long long)axis);
    memcpy(shape, a->shape, sizeof shape);
    int64_t na = a->shape[axis], nb = b->shape[axis];
    shape[axis] = na + nb;
    for (int i = 0; i < axis; i++) outer *= shape[i];
    for (int i = (int)axis + 1; i < a->nd; i++) inner *= shape[i];
    Tensor *t = tn_new(a->nd, shape);
    if (!t) return 0;
    for (int64_t o = 0; o < outer; o++) {
        memcpy(t->data + o * (na + nb) * inner, a->data + o * na * inner, na * inner * 4);
        memcpy(t->data + (o * (na + nb) + na) * inner, b->data + o * nb * inner, nb * inner * 4);
    }
    t->a = axis;
    return tn_made(t, TN_STACK, a, b, 0);
}

/* ---- Adding up ---- */

static Tensor *tn_total(Tensor *x) {
    Tensor *t = tn_new(0, 0);
    if (!t) return 0;
    double sum = 0;
    for (int64_t i = 0; i < x->n; i++) sum += x->data[i];
    t->data[0] = (float)sum;
    return tn_made(t, TN_TOTAL, x, 0, 0);
}

/* Along one dimension, which stays with size 1, so the answer still lines
 * up with x. */
static Tensor *tn_total_axis(Tensor *x, int64_t axis) {
    int64_t shape[TN_DIMS], outer = 1, inner = 1;
    if (!tn_axis(x, &axis)) return 0;
    memcpy(shape, x->shape, sizeof shape);
    int64_t size = shape[axis];
    shape[axis] = 1;
    for (int i = 0; i < axis; i++) outer *= shape[i];
    for (int i = (int)axis + 1; i < x->nd; i++) inner *= shape[i];
    Tensor *t = tn_new(x->nd, shape);
    if (!t) return 0;
    if (size > TN_MANY) {
        double *sums = malloc((inner ? inner : 1) * 8);
        if (!sums) { tn_let_go(t); return TN_NONE("there isn't enough memory to add these up."); }
        for (int64_t o = 0; o < outer; o++) {
            memset(sums, 0, inner * 8);
            const float *p = x->data + o * size * inner;
            for (int64_t i = 0; i < size; i++, p += inner)
                for (int64_t j = 0; j < inner; j++) sums[j] += p[j];
            for (int64_t j = 0; j < inner; j++) t->data[o * inner + j] = (float)sums[j];
        }
        free(sums);
    } else {
        memset(t->data, 0, t->n * 4);
        for (int64_t o = 0; o < outer; o++)
            for (int64_t i = 0; i < size; i++) tn_do.add(x->data + (o * size + i) * inner, t->data + o * inner, inner);
    }
    t->a = axis;
    return tn_made(t, TN_TOTAL_AXIS, x, 0, 0);
}

/* The position of the biggest number along the last dimension. */
static Tensor *tn_biggest(Tensor *x) {
    if (x->nd < 1 || !x->shape[x->nd - 1]) return TN_NONE("it needs at least one number in the last dimension, but got the shape %s.", tn_shape_text(x));
    int64_t size = x->shape[x->nd - 1];
    if (size > TN_EXACT) return TN_NONE(TN_TOO_LONG, (long long)size);
    Tensor *t = tn_new(x->nd - 1, x->shape);
    if (!t) return 0;
    for (int64_t i = 0; i < t->n; i++) {
        const float *p = x->data + i * size;
        int64_t best = 0;
        for (int64_t j = 1; j < size; j++) if (tn_tops(p[j], p[best])) best = j;
        t->data[i] = (float)best;
    }
    return t;
}

typedef struct {
    float number;
    int64_t at;
} TnRanked;

static int tn_rank_order(const void *a, const void *b) {
    const TnRanked *x = a, *y = b;
    if (tn_tops(x->number, y->number)) return -1;
    if (tn_tops(y->number, x->number)) return 1;
    return x->at < y->at ? -1 : x->at > y->at;
}

/* The positions of the k largest numbers in each line of the last
 * dimension, largest first (an earlier position first when two are the
 * same). */
static Tensor *tn_top(Tensor *x, int64_t k) {
    if (x->nd < 1) return TN_NONE("it needs at least one dimension, but got the shape %s.", tn_shape_text(x));
    int64_t size = x->shape[x->nd - 1];
    if (k < 0 || k > size) return TN_NONE("it can give from 0 to %lld positions, but was asked for %lld.", (long long)size, (long long)k);
    if (size > TN_EXACT) return TN_NONE(TN_TOO_LONG, (long long)size);
    int64_t shape[TN_DIMS];
    memcpy(shape, x->shape, sizeof shape);
    shape[x->nd - 1] = k;
    Tensor *t = tn_new(x->nd, shape);
    if (!t) return 0;
    TnRanked *kept = malloc((size + 1) * sizeof *kept);
    if (!kept) { tn_let_go(t); return TN_NONE("there isn't enough memory for that."); }
    int64_t lines = size ? x->n / size : 0;
    for (int64_t line = 0; line < lines; line++) {
        const float *p = x->data + line * size;
        int64_t n = 0;
        if (k && k * 16 < size) { /* few: keep the best k in order as we go */
            for (int64_t j = 0; j < size; j++) {
                if (n == k && !tn_tops(p[j], kept[n - 1].number)) continue;
                int64_t i = n < k ? n++ : k - 1;
                while (i > 0 && tn_tops(p[j], kept[i - 1].number)) kept[i] = kept[i - 1], i--;
                kept[i] = (TnRanked){p[j], j};
            }
        } else {
            for (int64_t j = 0; j < size; j++) kept[j] = (TnRanked){p[j], j};
            qsort(kept, size, sizeof *kept, tn_rank_order);
        }
        for (int64_t i = 0; i < k; i++) t->data[line * k + i] = (float)kept[i].at;
    }
    free(kept);
    return t;
}

/* ---- The parts of a neural network ---- */

typedef struct {
    const float *x;
    float *y;
    int64_t size, rows; /* rows: in each grid, when rows can't look ahead */
    float scale;
    const float *g;
} TnLines;

static void tn_softmax_turn(void *what, int64_t i) {
    TnLines *w = what;
    int64_t size = w->size, seen = size;
    const float *x = w->x + i * size;
    float *y = w->y + i * size;
    if (w->rows) seen = TN_MIN(size, i % w->rows + 1);
    if (w->scale != 1) for (int64_t j = 0; j < seen; j++) y[j] = x[j] * w->scale;
    tn_do.softmax(w->scale != 1 ? y : x, y, seen);
    memset(y + seen, 0, (size - seen) * 4);
}

/* Scores as chances, after times `scale`. When `causal`, row i of each grid
 * only looks at columns 0 to i, and gives the rest no chance at all. */
static Tensor *tn_softmax(Tensor *x, double scale, bool causal) {
    if (x->nd < 1 + causal) return TN_NONE("it needs %s, but got the shape %s.", causal ? "a grid of scores" : "a list of scores", tn_shape_text(x));
    Tensor *t = tn_new(x->nd, x->shape);
    if (!t) return 0;
    if (!(t->extra = tn_floats(1))) { tn_let_go(t); return 0; }
    t->b = 1;
    t->extra[0] = (float)scale;
    t->a = causal ? x->shape[x->nd - 2] : 0;
    TnLines w = {x->data, t->data, x->shape[x->nd - 1], t->a, (float)scale, 0};
    if (w.size) tn_share(x->n / w.size, x->n > 20000, tn_softmax_turn, &w);
    return tn_made(t, TN_SOFTMAX, x, 0, 0);
}

static void tn_softmax_back_turn(void *what, int64_t i) {
    TnLines *w = what;
    int64_t size = w->size, seen = w->rows ? TN_MIN(size, i % w->rows + 1) : size;
    tn_do.softmax_back(w->x + i * size, w->g + i * size, w->y + i * size, seen, w->scale);
}

/* Row number ids[i] of the table, for each id. */
static Tensor *tn_lookup(Tensor *table, Tensor *ids) {
    int64_t shape[TN_DIMS + 1];
    if (table->nd != 2) return TN_NONE("it needs a table with 2 dimensions, but got the shape %s.", tn_shape_text(table));
    for (int64_t i = 0; i < ids->n; i++)
        if (!(ids->data[i] >= 0 && ids->data[i] < table->shape[0]))
            return TN_NONE("there's no row %.9g in a table with %lld rows.", ids->data[i], (long long)table->shape[0]);
        else if (ids->data[i] != floorf(ids->data[i])) return TN_NONE("rows are counted in whole numbers, but got %g.", ids->data[i]);
        else if (ids->data[i] >= TN_EXACT) return TN_NONE("row %.9g may be the wrong one: a tensor holds whole numbers exactly only up to 16777216.", ids->data[i]);
    memcpy(shape, ids->shape, sizeof ids->shape);
    shape[ids->nd] = table->shape[1];
    Tensor *t = tn_new(ids->nd + 1, shape);
    if (!t) return 0;
    int64_t wide = table->shape[1];
    for (int64_t i = 0; i < ids->n; i++) memcpy(t->data + i * wide, table->data + (int64_t)ids->data[i] * wide, wide * 4);
    return tn_made(t, TN_LOOKUP, table, ids, 0);
}

typedef struct {
    const Tensor *x, *gain, *shift;
    Tensor *t;
    int64_t size, lines;
} TnNorm;

#define TN_NORM_LINES 128 /* for one turn */

static void tn_norm_turn(void *what, int64_t turn) {
    TnNorm *w = what;
    int64_t size = w->size, end = TN_MIN((turn + 1) * TN_NORM_LINES, w->lines);
    for (int64_t i = turn * TN_NORM_LINES; i < end; i++)
        tn_do.norm(w->x->data + i * size, w->gain->data, w->shift->data, w->t->data + i * size, size, w->t->extra + 2 * i, w->t->extra + 2 * i + 1);
}

/* Each line of the last dimension shifted and scaled to mean 0 and spread
 * 1, then times gain, plus shift (which are weights): layer norm. */
static Tensor *tn_norm(Tensor *x, Tensor *gain, Tensor *shift) {
    int64_t size = x->nd ? x->shape[x->nd - 1] : 0;
    if (!size || gain->n != size || shift->n != size) return TN_NONE("a gain and a shift of shape [%lld] are needed for the shape %s.", (long long)size, tn_shape_text(x));
    Tensor *t = tn_new(x->nd, x->shape);
    if (!t) return 0;
    int64_t lines = x->n / size;
    if (!(t->extra = tn_floats(2 * lines))) { tn_let_go(t); return 0; }
    t->b = 2 * lines;
    TnNorm w = {x, gain, shift, t, size, lines};
    tn_share((lines + TN_NORM_LINES - 1) / TN_NORM_LINES, true, tn_norm_turn, &w);
    return tn_made(t, TN_NORM, x, gain, shift);
}

typedef struct {
    Tensor *t, *x, *gain, *shift;
    float *sums; /* for each turn: its part of gain's gradient, then shift's */
    int64_t size, lines;
} TnNormBack;

static void tn_norm_back_turn(void *what, int64_t turn) {
    TnNormBack *w = what;
    Tensor *t = w->t, *x = w->x;
    int64_t size = w->size, end = TN_MIN((turn + 1) * TN_NORM_LINES, w->lines);
    float *ggain = w->gain->needs ? w->sums + 2 * turn * size : 0, *gshift = w->shift->needs ? w->sums + (2 * turn + 1) * size : 0;
    if (ggain) memset(ggain, 0, size * 4);
    if (gshift) memset(gshift, 0, size * 4);
    for (int64_t i = turn * TN_NORM_LINES; i < end; i++)
        tn_do.norm_back(x->data + i * size, w->gain->data, t->grad + i * size, x->needs ? x->grad + i * size : 0,
                        ggain, gshift, size, t->extra[2 * i], t->extra[2 * i + 1]);
}

static bool tn_norm_back(Tensor *t, Tensor *x, Tensor *gain, Tensor *shift) {
    int64_t size = gain->n, lines = t->n / size, turns = (lines + TN_NORM_LINES - 1) / TN_NORM_LINES;
    TnNormBack w = {t, x, gain, shift, tn_floats(2 * turns * size), size, lines};
    if (!w.sums) return false;
    tn_share(turns, true, tn_norm_back_turn, &w);
    for (int64_t i = 0; i < turns; i++) {
        if (gain->needs) tn_do.add(w.sums + 2 * i * size, gain->grad, size);
        if (shift->needs) tn_do.add(w.sums + (2 * i + 1) * size, shift->grad, size);
    }
    tn_drop(&w.sums, 2 * turns * size);
    return true;
}

/* How surprised the scores are by the right answers, on average: softmax
 * and cross entropy in one. An answer of -1 is skipped. */
static Tensor *tn_loss(Tensor *x, Tensor *answers) {
    int64_t size = x->nd ? x->shape[x->nd - 1] : 0;
    if (!size || answers->n != x->n / size) return TN_NONE("the scores have the shape %s, so there must be one answer for each line of %lld scores, but the answers have the shape %s.", tn_shape_text(x), (long long)size, tn_shape_text(answers));
    bool fits = true; /* answers in a grid must be the same way up as the scores */
    if (answers->nd == x->nd - 1) for (int i = 0; i < answers->nd; i++) fits = fits && answers->shape[i] == x->shape[i];
    if (!fits) return TN_NONE("the scores have the shape %s, but the answers have %s. The answers need the same sizes, without the last one.", tn_shape_text(x), tn_shape_text(answers));
    for (int64_t i = 0; i < answers->n; i++)
        if (!(answers->data[i] >= -1 && answers->data[i] < size && answers->data[i] == floorf(answers->data[i]))) return TN_NONE("the answer %g isn't one of the %lld choices.", answers->data[i], (long long)size);
    Tensor *t = tn_new(0, 0);
    if (!t) return 0;
    if (!(t->extra = tn_floats(x->n))) { tn_let_go(t); return 0; }
    t->b = x->n;
    TnLines w = {x->data, t->extra, size, 0, 1, 0};
    tn_share(x->n / size, x->n > 20000, tn_softmax_turn, &w);
    double sum = 0;
    int64_t counted = 0;
    for (int64_t i = 0; i < answers->n; i++) {
        if (answers->data[i] < 0) continue;
        const float *line = x->data + i * size;
        int64_t right = (int64_t)answers->data[i];
        float p = t->extra[i * size + right];
        if (p > 1e-30f || p != p) sum -= log(p);
        else { /* too small for a float: from the scores themselves */
            float top = line[0];
            double all = 0;
            for (int64_t j = 1; j < size; j++) top = line[j] > top ? line[j] : top;
            for (int64_t j = 0; j < size; j++) all += exp((double)line[j] - top);
            sum += log(all) - ((double)line[right] - top);
        }
        counted++;
    }
    t->data[0] = (float)(counted ? sum / counted : 0);
    t->a = counted;
    return tn_made(t, TN_LOSS, x, answers, 0);
}

/* Some numbers, chosen at random, become 0, and the rest grow to make up.
 * Only while learning: inside tensor.fixed, all of them stay. */
static Tensor *tn_dropout(Tensor *x, double chance, int64_t seed) {
    if (!(chance >= 0 && chance < 1)) return TN_NONE("it needs a chance from 0 up to (not including) 1, but got %g.", chance);
    if (!tn_recording) chance = 0;
    Tensor *t = tn_new(x->nd, x->shape);
    if (!t) return 0;
    if (!(t->extra = tn_floats(x->n))) { tn_let_go(t); return 0; }
    t->b = x->n;
    tn_random_state = (uint64_t)seed;
    for (int64_t i = 0; i < x->n; i++) {
        t->extra[i] = tn_random_unit() < chance ? 0 : (float)(1 / (1 - chance));
        t->data[i] = x->data[i] * t->extra[i];
    }
    return tn_made(t, TN_DROPOUT, x, 0, 0);
}

/* ---- Attention, in one piece ---- */

/* Each place's query against every key, as chances, times the values:
 * softmax(q k' * scale) v, for each head. The last size of q, k and v is
 * cut into `heads` parts that attend on their own, and the answers are put
 * side by side again, so there's no reshaping or swapping around it. The
 * chances are kept for backward. */
typedef struct {
    Tensor *q, *k, *v, *t;
    int64_t heads, tq, tk, c, cv, d, dv, turns;
    int64_t key_heads, ck; /* keys and values can have fewer heads, each shared by several query heads */
    float scale;
    bool causal, failed;
} TnAttend;

/* A buffer for this thread, kept for next time. */
static float *tn_scratch(int which, int64_t n) {
    static __thread float *kept[2];
    static __thread int64_t room[2];
    if (n > room[which]) {
        free(kept[which]);
        room[which] = 0;
        if (posix_memalign((void **)&kept[which], 64, n * 4)) return kept[which] = 0;
        room[which] = n;
    }
    return kept[which];
}

static void tn_attend_one(TnAttend *w, int64_t turn) {
    int64_t g = turn / w->heads, h = turn % w->heads, tq = w->tq, tk = w->tk, kh = h / (w->heads / w->key_heads);
    int64_t ov = w->dv * w->heads; /* the answer's last size */
    const float *q = w->q->data + g * tq * w->c + h * w->d;
    const float *k = w->k->data + g * tk * w->ck + kh * w->d;
    const float *v = w->v->data + g * tk * w->cv + kh * w->dv;
    float *chances = w->t->extra + turn * tq * tk;
    float *out = w->t->data + g * tq * ov + h * w->dv;
    if (!tn_multiply((TnGrid){q, w->c, 1}, (TnGrid){k, 1, w->ck}, chances, tq, w->d, tk, true, 0)) { w->failed = true; return; }
    for (int64_t i = 0; i < tq; i++) {
        float *line = chances + i * tk;
        int64_t seen = w->causal ? TN_MAX(0, TN_MIN(tk, i + 1 + tk - tq)) : tk;
        for (int64_t j = 0; j < seen; j++) line[j] *= w->scale;
        tn_do.softmax(line, line, seen);
        memset(line + seen, 0, (tk - seen) * 4);
    }
    if (!tn_multiply_into((TnGrid){chances, tk, 1}, (TnGrid){v, w->cv, 1}, out, ov, tq, tk, w->dv, true, 0)) w->failed = true;
}

/* A turn is one grid and one head of keys and values, with every query
 * head that shares it, so two turns never add to the same gradients. */
static void tn_attend_turn(void *what, int64_t turn) {
    TnAttend *w = what;
    int64_t group = w->heads / w->key_heads, g = turn / w->key_heads, kh = turn % w->key_heads;
    for (int64_t h = kh * group; h < (kh + 1) * group; h++) tn_attend_one(w, g * w->heads + h);
}

static void tn_attend_back_one(TnAttend *w, int64_t turn) {
    Tensor *t = w->t;
    int64_t g = turn / w->heads, h = turn % w->heads, tq = w->tq, tk = w->tk, c = w->c, ck = w->ck, cv = w->cv;
    int64_t kh = h / (w->heads / w->key_heads), ov = w->dv * w->heads;
    int64_t at_q = g * tq * c + h * w->d, at_k = g * tk * ck + kh * w->d, at_v = g * tk * cv + kh * w->dv;
    const float *chances = t->extra + turn * tq * tk, *gout = t->grad + g * tq * ov + h * w->dv;
    float *gchances = tn_scratch(0, tq * tk), *gscores = tn_scratch(1, tq * tk);
    if (!gchances || !gscores) { w->failed = true; return; }
    bool fine = true;
    /* the values: chances on their side times the answer's gradient */
    if (w->v->needs) fine = fine && tn_multiply_into((TnGrid){chances, 1, tk}, (TnGrid){gout, ov, 1}, w->v->grad + at_v, cv, tk, tq, w->dv, false, 0);
    /* the chances: the answer's gradient times the values on their side */
    fine = fine && tn_multiply((TnGrid){gout, ov, 1}, (TnGrid){w->v->data + at_v, 1, cv}, gchances, tq, w->dv, tk, true, 0);
    memset(gscores, 0, tq * tk * 4);
    for (int64_t i = 0; i < tq; i++) {
        int64_t seen = w->causal ? TN_MAX(0, TN_MIN(tk, i + 1 + tk - tq)) : tk;
        tn_do.softmax_back(chances + i * tk, gchances + i * tk, gscores + i * tk, seen, w->scale);
    }
    /* the queries and keys, from the scores' gradient */
    if (w->q->needs) fine = fine && tn_multiply_into((TnGrid){gscores, tk, 1}, (TnGrid){w->k->data + at_k, ck, 1}, w->q->grad + at_q, c, tq, tk, w->d, false, 0);
    if (w->k->needs) fine = fine && tn_multiply_into((TnGrid){gscores, 1, tk}, (TnGrid){w->q->data + at_q, c, 1}, w->k->grad + at_k, ck, tk, tq, w->d, false, 0);
    if (!fine) w->failed = true;
}

static void tn_attend_back_turn(void *what, int64_t turn) {
    TnAttend *w = what;
    int64_t group = w->heads / w->key_heads, g = turn / w->key_heads, kh = turn % w->key_heads;
    for (int64_t h = kh * group; h < (kh + 1) * group; h++) tn_attend_back_one(w, g * w->heads + h);
}

/* Turns for every grid and head: shared out when there are enough of them
 * to go round, and otherwise one after another, so each multiply inside
 * can be shared out instead. */
static bool tn_attend_all(TnAttend *w, void (*work)(void *, int64_t)) {
    int64_t turns = w->turns / w->heads * w->key_heads;
    if (turns >= tn_threads()) tn_share(turns, true, work, w);
    else for (int64_t i = 0; i < turns; i++) work(w, i);
    return !w->failed || TN_FAIL("there isn't enough memory for attention here.");
}

static Tensor *tn_attend(Tensor *q, Tensor *k, Tensor *v, int64_t heads, int64_t key_heads, bool causal) {
    int nd = q->nd;
    bool fits = nd >= 2 && k->nd == nd && v->nd == nd && heads >= 1 && key_heads >= 1;
    for (int i = 0; fits && i < nd - 2; i++) fits = q->shape[i] == k->shape[i] && q->shape[i] == v->shape[i];
    fits = fits && k->shape[nd - 2] == v->shape[nd - 2];
    if (!fits) return TN_NONE("the queries, keys and values need shapes like [..., places, size], with the same sizes in front, and as many places in keys as in values, but got %s, %s and %s.", tn_shape_text(q), tn_shape_text(k), tn_shape_text(v));
    if (heads % key_heads) return TN_NONE("%lld heads can't share %lld heads of keys and values evenly.", (long long)heads, (long long)key_heads);
    int64_t c = q->shape[nd - 1], ck = k->shape[nd - 1], cv = v->shape[nd - 1];
    if (c % heads || ck % key_heads || cv % key_heads || c / heads != ck / key_heads)
        return TN_NONE("the queries' last size, %lld, must divide into %lld heads, and the keys' and values', %lld and %lld, into %lld heads, with heads of queries and keys the same size.", (long long)c, (long long)heads, (long long)ck, (long long)cv, (long long)key_heads);
    int64_t shape[TN_DIMS], count = 1;
    memcpy(shape, q->shape, sizeof shape);
    shape[nd - 1] = cv / key_heads * heads;
    for (int i = 0; i < nd - 2; i++) count *= q->shape[i];
    Tensor *t = tn_new(nd, shape);
    if (!t) return 0;
    TnAttend w = {q, k, v, t, heads, q->shape[nd - 2], k->shape[nd - 2], c, cv};
    w.d = c / heads, w.dv = cv / key_heads, w.turns = count * heads, w.key_heads = key_heads, w.ck = ck;
    w.scale = w.d ? (float)(1 / sqrt((double)w.d)) : 1, w.causal = causal;
    t->b = w.turns * w.tq * w.tk;
    if (t->n && !(t->extra = tn_floats(t->b))) { tn_let_go(t); return 0; }
    if (t->n && !tn_attend_all(&w, tn_attend_turn)) { tn_let_go(t); return 0; }
    t->a = heads << 16 | key_heads;
    t->start = causal;
    return tn_made(t, TN_ATTEND, q, k, v);
}

static bool tn_attend_back(Tensor *t, Tensor *q, Tensor *k, Tensor *v) {
    int nd = t->nd;
    TnAttend w = {q, k, v, t, t->a >> 16, q->shape[nd - 2], k->shape[nd - 2], q->shape[nd - 1], v->shape[nd - 1]};
    w.key_heads = t->a & 0xffff, w.ck = k->shape[nd - 1];
    w.d = w.c / w.heads, w.dv = w.cv / w.key_heads, w.turns = t->b / (w.tq * w.tk ? w.tq * w.tk : 1);
    w.scale = w.d ? (float)(1 / sqrt((double)w.d)) : 1, w.causal = t->start;
    return !t->n || tn_attend_all(&w, tn_attend_back_turn);
}

/* ---- More for modern models ---- */

/* Where test isn't 0, yes; elsewhere, no. All three have the same shape
 * (tensor.rv stretches them to fit first). */
static Tensor *tn_choose(Tensor *test, Tensor *yes, Tensor *no) {
    if (test->n != yes->n || test->n != no->n || test->nd != yes->nd || test->nd != no->nd)
        return TN_NONE("the shapes %s, %s and %s must be the same.", tn_shape_text(test), tn_shape_text(yes), tn_shape_text(no));
    Tensor *t = tn_new(test->nd, test->shape);
    if (!t) return 0;
    for (int64_t i = 0; i < t->n; i++) t->data[i] = test->data[i] != 0 ? yes->data[i] : no->data[i];
    return tn_made(t, TN_CHOOSE, test, yes, no);
}

static void tn_choose_back(Tensor *t, Tensor *test, Tensor *yes, Tensor *no) {
    for (int64_t i = 0; i < t->n; i++) {
        Tensor *to = test->data[i] != 0 ? yes : no;
        if (to->needs) to->grad[i] += t->grad[i];
    }
}

/* The largest number along one dimension, which stays with size 1. Where
 * it was is kept for backward. */
static Tensor *tn_largest_axis(Tensor *x, int64_t axis) {
    int64_t shape[TN_DIMS], outer = 1, inner = 1;
    if (!tn_axis(x, &axis)) return 0;
    if (!x->shape[axis]) return TN_NONE("dimension %lld of the shape %s is empty.", (long long)axis, tn_shape_text(x));
    memcpy(shape, x->shape, sizeof shape);
    int64_t size = shape[axis];
    shape[axis] = 1;
    for (int i = 0; i < axis; i++) outer *= shape[i];
    for (int i = (int)axis + 1; i < x->nd; i++) inner *= shape[i];
    Tensor *t = tn_new(x->nd, shape);
    if (!t) return 0;
    if (!(t->extra = tn_floats(t->n))) { tn_let_go(t); return 0; }
    t->b = t->n;
    for (int64_t o = 0; o < outer; o++)
        for (int64_t j = 0; j < inner; j++) {
            const float *p = x->data + o * size * inner + j;
            int64_t best = 0;
            for (int64_t i = 1; i < size; i++) if (tn_tops(p[i * inner], p[best * inner])) best = i;
            t->data[o * inner + j] = p[best * inner];
            t->extra[o * inner + j] = (float)best;
        }
    t->a = axis;
    return tn_made(t, TN_LARGEST_AXIS, x, 0, 0);
}

static void tn_largest_axis_back(Tensor *t, Tensor *x) {
    int64_t outer = 1, inner = 1, size = x->shape[t->a];
    for (int i = 0; i < t->a; i++) outer *= x->shape[i];
    for (int i = (int)t->a + 1; i < x->nd; i++) inner *= x->shape[i];
    for (int64_t o = 0; o < outer; o++)
        for (int64_t j = 0; j < inner; j++)
            x->grad[(o * size + (int64_t)t->extra[o * inner + j]) * inner + j] += t->grad[o * inner + j];
}

/* RMS norm, as Llama uses: each line of the last dimension divided by the
 * square root of its average square (plus `tiny`), times gain. */
typedef struct {
    Tensor *x, *gain, *t;
    float *sums;
    int64_t size, lines;
    float tiny;
} TnRms;

static void tn_rms_turn(void *what, int64_t turn) {
    TnRms *w = what;
    int64_t size = w->size, end = TN_MIN((turn + 1) * TN_NORM_LINES, w->lines);
    for (int64_t i = turn * TN_NORM_LINES; i < end; i++) {
        const float *x = w->x->data + i * size;
        float *y = w->t->data + i * size;
        double square = 0;
        for (int64_t j = 0; j < size; j++) square += (double)x[j] * x[j];
        float scale = (float)(1 / sqrt(square / size + w->tiny));
        for (int64_t j = 0; j < size; j++) y[j] = x[j] * scale * w->gain->data[j];
        w->t->extra[i] = scale;
    }
}

static Tensor *tn_rms(Tensor *x, Tensor *gain, double tiny) {
    int64_t size = x->nd ? x->shape[x->nd - 1] : 0;
    if (!size || gain->n != size) return TN_NONE("a gain of shape [%lld] is needed for the shape %s.", (long long)size, tn_shape_text(x));
    Tensor *t = tn_new(x->nd, x->shape);
    if (!t) return 0;
    int64_t lines = x->n / size;
    if (!(t->extra = tn_floats(lines + 1))) { tn_let_go(t); return 0; }
    t->b = lines + 1;
    t->extra[lines] = (float)tiny;
    TnRms w = {x, gain, t, 0, size, lines, (float)tiny};
    tn_share((lines + TN_NORM_LINES - 1) / TN_NORM_LINES, x->n > 4 * TN_PIECE, tn_rms_turn, &w);
    return tn_made(t, TN_RMS, x, gain, 0);
}

static void tn_rms_back_turn(void *what, int64_t turn) {
    TnRms *w = what;
    Tensor *t = w->t, *x = w->x, *gain = w->gain;
    int64_t size = w->size, end = TN_MIN((turn + 1) * TN_NORM_LINES, w->lines);
    float *ggain = gain->needs ? w->sums + turn * size : 0;
    if (ggain) memset(ggain, 0, size * 4);
    for (int64_t i = turn * TN_NORM_LINES; i < end; i++) {
        const float *xi = x->data + i * size, *g = t->grad + i * size;
        float scale = t->extra[i];
        double along = 0;
        for (int64_t j = 0; j < size; j++) along += (double)g[j] * gain->data[j] * xi[j];
        float k = (float)(along * scale * scale * scale / size);
        if (x->needs) for (int64_t j = 0; j < size; j++) x->grad[i * size + j] += g[j] * gain->data[j] * scale - xi[j] * k;
        if (ggain) for (int64_t j = 0; j < size; j++) ggain[j] += g[j] * xi[j] * scale;
    }
}

static bool tn_rms_back(Tensor *t, Tensor *x, Tensor *gain) {
    int64_t size = gain->n, lines = t->n / size, turns = (lines + TN_NORM_LINES - 1) / TN_NORM_LINES;
    TnRms w = {x, gain, t, tn_floats(turns * size + 1), size, lines, 0};
    if (!w.sums) return false;
    tn_share(turns, t->n > 4 * TN_PIECE, tn_rms_back_turn, &w);
    if (gain->needs) for (int64_t i = 0; i < turns; i++) tn_do.add(w.sums + i * size, gain->grad, size);
    tn_drop(&w.sums, turns * size + 1);
    return true;
}

/* Rotary positions, as Llama uses: in each head, the first half of the
 * numbers and the second half are turned together, by an angle that grows
 * with the place in the text (from `start`), faster for the first pairs. */
typedef struct {
    const float *x;
    float *y;
    int64_t places, size, heads, start;
    double base;
    float sign; /* -1 turns back, for gradients */
    bool add;
    float *turns; /* cos and sin for each place and pair */
} TnRotary;

static void tn_rotary_turn(void *what, int64_t line) {
    TnRotary *w = what;
    int64_t d = w->size / w->heads, half = d / 2, place = line % w->places;
    const float *x = w->x + line * w->size;
    float *y = w->y + line * w->size;
    const float *turn = w->turns + place * 2 * half;
    for (int64_t i = 0; i < half; i++) {
        float c = turn[2 * i], s = w->sign * turn[2 * i + 1];
        for (int64_t h = 0; h < w->heads; h++) {
            float a = x[h * d + i], b = x[h * d + half + i];
            float ya = a * c - b * s, yb = b * c + a * s;
            if (w->add) y[h * d + i] += ya, y[h * d + half + i] += yb;
            else y[h * d + i] = ya, y[h * d + half + i] = yb;
        }
    }
}

/* The angles' cos and sin for every place and pair. Kept for next time,
 * since every layer asks for the same ones, for queries and for keys. */
static bool tn_rotary_all(TnRotary *w) {
    static __thread float *kept;
    static __thread int64_t kept_places, kept_start, kept_d;
    static __thread double kept_base;
    int64_t d = w->size / w->heads, half = d / 2;
    if (kept && kept_places >= w->places && kept_start == w->start && kept_d == d && kept_base == w->base) {
        w->turns = kept;
        return true;
    }
    float *turns = malloc((w->places * 2 * half + 1) * sizeof(float));
    if (!turns) return TN_FAIL("there isn't enough memory for that.");
    for (int64_t i = 0; i < half; i++) {
        double speed = pow(w->base, -2.0 * i / d);
        for (int64_t p = 0; p < w->places; p++) {
            double angle = (p + w->start) * speed;
            turns[(p * half + i) * 2] = (float)cos(angle);
            turns[(p * half + i) * 2 + 1] = (float)sin(angle);
        }
    }
    free(kept);
    kept = turns, kept_places = w->places, kept_start = w->start, kept_d = d, kept_base = w->base;
    w->turns = turns;
    return true;
}

static Tensor *tn_rotary(Tensor *x, int64_t heads, double base, int64_t start) {
    if (x->nd < 2 || heads < 1 || x->shape[x->nd - 1] % (2 * heads))
        return TN_NONE("it needs a shape like [..., places, size], where size divides into %lld heads of an even size, but got %s.", (long long)heads, tn_shape_text(x));
    Tensor *t = tn_new(x->nd, x->shape);
    if (!t) return 0;
    TnRotary w = {x->data, t->data, x->shape[x->nd - 2], x->shape[x->nd - 1], heads, start, base, 1, false, 0};
    int64_t lines = w.size ? x->n / w.size : 0;
    if (!tn_rotary_all(&w)) { tn_let_go(t); return 0; }
    tn_share(lines, x->n > 4 * TN_PIECE, tn_rotary_turn, &w);
    if (!(t->extra = tn_floats(1))) { tn_let_go(t); return 0; }
    t->b = 1;
    t->extra[0] = (float)base;
    t->a = heads;
    t->start = start;
    return tn_made(t, TN_ROTARY, x, 0, 0);
}

static bool tn_rotary_back(Tensor *t, Tensor *x) {
    TnRotary w = {t->grad, x->grad, x->shape[x->nd - 2], x->shape[x->nd - 1], t->a, t->start, t->extra[0], -1, true, 0};
    int64_t lines = w.size ? x->n / w.size : 0;
    if (!tn_rotary_all(&w)) return false;
    tn_share(lines, x->n > 4 * TN_PIECE, tn_rotary_turn, &w);
    return true;
}

/* ---- Gradients ---- */

static int tn_newest_first(const void *p, const void *q) {
    int64_t a = (*(Tensor *const *)p)->serial, b = (*(Tensor *const *)q)->serial;
    return a < b ? 1 : a > b ? -1 : 0;
}

/* Send the gradient of t back to what it was made from. */
static bool tn_step_back(Tensor *t) {
    Tensor **p = t->from;
    for (int i = 0; i < 3; i++)
        if (p[i] && p[i]->needs && ((t->op != TN_MATMUL && t->op != TN_LINEAR) || i == 2) && !tn_grad(p[i])) return false;
    Tensor *a = p[0], *b = p[1];
    const float *g = t->grad;
    switch (t->op) {
    case TN_LEAF: break;
    case TN_ADD: case TN_SUB: case TN_MUL: case TN_DIV: tn_pair_back(t, a, b); break;
    case TN_MATMUL: return tn_matmul_back(t, a, b, p[2]);
    case TN_LINEAR: return tn_linear_back(t, a, b, p[2]);
    case TN_SWAP:
        if (t->a >> 8 == (t->a & 255)) tn_do.add(g, a->grad, t->n);
        else tn_swap_into(g, a->grad, t->nd, t->shape, (int)(t->a >> 8), (int)(t->a & 255), true);
        break;
    case TN_RESHAPE: tn_over(tn_do.add, g, 0, a->grad, t->n); break;
    case TN_TOTAL: for (int64_t i = 0; i < a->n; i++) a->grad[i] += g[0]; break;
    case TN_TOTAL_AXIS: {
        int64_t inner = 1, size = a->shape[t->a];
        for (int i = (int)t->a + 1; i < a->nd; i++) inner *= a->shape[i];
        for (int64_t o = 0; inner && o < t->n / inner; o++)
            for (int64_t i = 0; i < size; i++) tn_do.add(g + o * inner, a->grad + (o * size + i) * inner, inner);
        break;
    }
    case TN_SOFTMAX: {
        TnLines w = {t->data, a->grad, t->shape[t->nd - 1], t->a, t->extra[0], g};
        if (w.size) tn_share(t->n / w.size, t->n > 20000, tn_softmax_back_turn, &w);
        break;
    }
    case TN_LOOKUP: {
        int64_t wide = a->shape[1];
        if (a->needs) for (int64_t i = 0; i < b->n; i++) tn_do.add(g + i * wide, a->grad + (int64_t)b->data[i] * wide, wide);
        break;
    }
    case TN_NORM: return tn_norm_back(t, a, b, p[2]);
    case TN_ATTEND: return tn_attend_back(t, a, b, p[2]);
    case TN_CHOOSE: tn_choose_back(t, a, b, p[2]); break;
    case TN_LARGEST_AXIS: tn_largest_axis_back(t, a); break;
    case TN_RMS: return tn_rms_back(t, a, b);
    case TN_ROTARY: return tn_rotary_back(t, a);
    case TN_LARGER: case TN_SMALLER: tn_pair_back(t, a, b); break;
    case TN_LOSS: {
        int64_t size = a->shape[a->nd - 1];
        float each = t->a ? g[0] / t->a : 0;
        for (int64_t i = 0; i < b->n; i++) {
            if (b->data[i] < 0) continue;
            for (int64_t j = 0; j < size; j++) a->grad[i * size + j] += each * t->extra[i * size + j];
            a->grad[i * size + (int64_t)b->data[i]] -= each;
        }
        break;
    }
    case TN_DROPOUT: for (int64_t i = 0; i < t->n; i++) a->grad[i] += g[i] * t->extra[i]; break;
    case TN_PART: {
        int64_t inner = 1, size = a->shape[t->a], here = t->shape[t->a], from = t->start;
        for (int i = (int)t->a + 1; i < a->nd; i++) inner *= a->shape[i];
        if (here * inner) {
            TnAddRuns w = {g, a->grad + from * inner, here * inner, here * inner, size * inner, t->n / (here * inner)};
            tn_share(w.count, t->n > 4 * TN_PIECE, tn_add_runs_turn, &w);
        }
        break;
    }
    case TN_STACK: {
        int64_t inner = 1, na = a->shape[t->a], nb = b->shape[t->a], both = na + nb;
        for (int i = (int)t->a + 1; i < a->nd; i++) inner *= a->shape[i];
        for (int64_t o = 0; both * inner && o < t->n / (both * inner); o++) {
            if (a->needs) tn_do.add(g + o * both * inner, a->grad + o * na * inner, na * inner);
            if (b->needs) tn_do.add(g + (o * both + na) * inner, b->grad + o * nb * inner, nb * inner);
        }
        break;
    }
    default: tn_each_back(t, a);
    }
    return true;
}

/* Everything t was made from that gradients flow through, and t itself, as a
 * list, or 0. Each one is held, so none is freed while the list is used. */
static Tensor **tn_history(Tensor *t, int64_t *count) {
    int64_t room = 256, n = 0;
    bool fine = true;
    Tensor **list = malloc(room * sizeof *list);
    if (!list) return TN_NONE("there isn't enough memory to work out the gradients.");
    list[n++] = t;
    t->seen = true;
    for (int64_t i = 0; fine && i < n; i++) {
        for (int j = 0; fine && j < 3; j++) {
            Tensor *p = list[i]->from[j];
            if (!p || !p->needs || p->seen) continue;
            if (n == room) {
                Tensor **more = realloc(list, 2 * room * sizeof *list);
                if (more) list = more, room *= 2;
                else fine = TN_FAIL("there isn't enough memory to work out the gradients.");
            }
            if (fine) p->seen = true, list[n++] = p;
        }
        if (fine && list[i]->used) fine = TN_FAIL("an earlier backward already went through part of this, and forgot how it was made to free memory. Work it out again first, or add the losses together and call backward once.");
    }
    for (int64_t i = 0; i < n; i++) list[i]->seen = false;
    if (!fine) {
        free(list);
        return 0;
    }
    for (int64_t i = 0; i < n; i++) list[i]->holders++;
    *count = n;
    return list;
}

static bool tn_backward(Tensor *t) {
    int64_t count = 0;
    if (t->n != 1) return TN_FAIL("it starts from a single number (a loss), but this has the shape %s. Use tensor.mean or tensor.total first.", tn_shape_text(t));
    if (!t->needs) return TN_FAIL("nothing here can learn: this wasn't made from any weights (tensor.weights, or tensor.learn on a tensor), or it was made inside tensor.fixed.");
    Tensor **list = tn_history(t, &count);
    if (!list) return false;
    qsort(list, count, sizeof *list, tn_newest_first);
    bool fine = tn_grad(t);
    if (fine) t->grad[0] += 1; /* a weight can have a gradient already */
    for (int64_t i = 0; i < count; i++) {
        Tensor *x = list[i];
        fine = fine && tn_step_back(x);
        if (x->weight) continue;
        /* Only weights keep their gradients. The rest is done with, so what
         * it was made from can go. */
        tn_drop(&x->grad, x->n);
        tn_forget(x);
        x->used = true;
    }
    for (int64_t i = 0; i < count; i++) tn_let_go(list[i]);
    free(list);
    return fine;
}

static Tensor *tn_gradient(Tensor *t) {
    if (!t->weight) return TN_NONE("only weights keep their gradients. Make it with tensor.weights, or tensor.learn on a tensor.");
    Tensor *g = tn_new(t->nd, t->shape);
    if (!g) return 0;
    if (t->grad) memcpy(g->data, t->grad, t->n * 4);
    else memset(g->data, 0, t->n * 4);
    return g;
}

/* ---- Learning: changing the weights ---- */

static int64_t tn_rounds;
static int64_t tn_new_round(void) { return ++tn_rounds; }

/* A weight that's in the list twice counts once in each round. */
static double tn_gradient_squares(Tensor *t, int64_t round) {
    double sum = 0;
    if (t->round == round) return 0;
    t->round = round;
    if (t->grad) for (int64_t i = 0; i < t->n; i++) sum += (double)t->grad[i] * t->grad[i];
    return sum;
}

typedef struct {
    Tensor *t;
    float rate, shrink, scale, size, size2;
} TnAdam;

static void tn_adam_turn(void *what, int64_t i) {
    TnAdam *w = what;
    Tensor *t = w->t;
    int64_t at = i * TN_PIECE, n = TN_MIN(TN_PIECE, t->n - at);
    tn_do.adam(t->data + at, t->grad + at, t->m + at, t->v + at, n, w->rate, w->shrink, w->scale, w->size, w->size2);
}

/* One step for one weight, which uses up its gradient. */
static bool tn_improve(Tensor *t, bool adam, double rate, double decay, double scale) {
    if (!t->weight) return TN_FAIL("this tensor isn't a weight. Make it with tensor.weights, or tensor.learn on a tensor.");
    if (!t->grad) return true;
    float shrink = (float)(1 - rate * decay);
    if (adam) {
        if (!t->m) {
            if (!(t->m = tn_floats(t->n)) || !(t->v = tn_floats(t->n))) return false;
            memset(t->m, 0, t->n * 4);
            memset(t->v, 0, t->n * 4);
        }
        t->steps++;
        TnAdam w = {t, (float)rate, shrink, (float)scale, (float)(1 / (1 - pow(0.9, t->steps))), (float)(1 / (1 - pow(0.999, t->steps)))};
        tn_share((t->n + TN_PIECE - 1) / TN_PIECE, true, tn_adam_turn, &w);
    } else {
        float step = (float)(rate * scale);
        for (int64_t i = 0; i < t->n; i++) t->data[i] = t->data[i] * shrink - step * t->grad[i];
    }
    /* Gone, not 0: a weight the next loss doesn't use must stay as it is. */
    tn_drop(&t->grad, t->n);
    return true;
}

/* ---- Batches of text to learn from ---- */

/* `count` runs of `length` numbers, each starting at a random place in a
 * long flat tensor, or 1 further on if `shift` is 1. The same seed picks the same
 * places, so a second call with shift 1 gives the numbers that come next. */
static Tensor *tn_runs(Tensor *x, int64_t count, int64_t length, int64_t shift, int64_t seed) {
    if (x->nd != 1 || count < 0 || length < 0 || shift < 0 || shift > 1) return TN_NONE("it needs a flat tensor (1 dimension), but got the shape %s.", tn_shape_text(x));
    int64_t room = x->n - length, shape[2] = {count, length};
    if (room < 1) return TN_NONE("%lld numbers aren't enough for a run of %lld and the one that comes next.", (long long)x->n, (long long)length);
    Tensor *t = tn_new(2, shape);
    if (!t) return 0;
    tn_random_state = (uint64_t)seed;
    for (int64_t i = 0; i < count; i++)
        memcpy(t->data + i * length, x->data + shift + (int64_t)(tn_random_unit() * room), length * 4);
    return t;
}

/* ---- Model files: safetensors, which other tools read too ---- */

static FILE *tn_file;

static bool tn_file_create(const char *path, const char *header) {
    if (tn_file) fclose(tn_file);
    if (!(tn_file = fopen(path, "wb"))) return TN_FAIL("couldn't write to %s.", path);
    uint64_t length = strlen(header), padded = (length + 7) / 8 * 8;
    fwrite(&padded, 8, 1, tn_file);
    fwrite(header, 1, length, tn_file);
    for (; length < padded; length++) fputc(' ', tn_file);
    return true;
}

static bool tn_file_add(Tensor *t) {
    if (!tn_file) return false;
    return fwrite(t->data, 4, t->n, tn_file) == (size_t)t->n || TN_FAIL("the disk is full, or can't be written to.");
}

static bool tn_file_finish(void) {
    if (!tn_file) return false;
    bool fine = !ferror(tn_file);
    fine = !fclose(tn_file) && fine;
    tn_file = 0;
    return fine || TN_FAIL("the disk is full, or can't be written to.");
}

static uint64_t tn_file_start, tn_file_size;

/* Opens a file to read, and gives back its header (JSON text), or nothing. */
static const char *tn_file_open(const char *path) {
    static char *header;
    uint64_t length = 0;
    if (tn_file) fclose(tn_file);
    if (!(tn_file = fopen(path, "rb"))) return (const char *)(intptr_t)TN_FAIL("couldn't open %s.", path);
    fseeko(tn_file, 0, SEEK_END);
    tn_file_size = (uint64_t)ftello(tn_file);
    rewind(tn_file);
    if (fread(&length, 8, 1, tn_file) != 1 || length > 100000000 || length > tn_file_size - 8) return (const char *)(intptr_t)TN_FAIL("%s isn't a safetensors file.", path);
    free(header);
    header = malloc(length + 1);
    if (!header || fread(header, 1, length, tn_file) != length) return (const char *)(intptr_t)TN_FAIL("%s couldn't be read.", path);
    header[length] = 0;
    tn_file_start = 8 + length;
    return header;
}

/* Opens a NumPy .npy file to read, and gives back its header (a Python
 * dictionary, as text), or nothing. */
static const char *tn_npy_open(const char *path) {
    static char header[65536 + 1];
    unsigned char start[12];
    if (tn_file) fclose(tn_file);
    if (!(tn_file = fopen(path, "rb"))) return (const char *)(intptr_t)TN_FAIL("couldn't open %s.", path);
    fseeko(tn_file, 0, SEEK_END);
    tn_file_size = (uint64_t)ftello(tn_file);
    rewind(tn_file);
    if (fread(start, 1, 10, tn_file) != 10 || memcmp(start, "\x93NUMPY", 6)) return (const char *)(intptr_t)TN_FAIL("%s isn't a NumPy .npy file.", path);
    uint64_t length = start[8] | start[9] << 8, at = 10;
    if (start[6] >= 2) {
        if (fread(start + 10, 1, 2, tn_file) != 2) return (const char *)(intptr_t)TN_FAIL("%s is cut short.", path);
        length |= (uint64_t)start[10] << 16 | (uint64_t)start[11] << 24;
        at = 12;
    }
    if (length > 65536 || fread(header, 1, length, tn_file) != length) return (const char *)(intptr_t)TN_FAIL("%s couldn't be read.", path);
    header[length] = 0;
    tn_file_start = at + length;
    return header;
}

/* Starts writing a NumPy .npy file, with this header. */
static bool tn_npy_create(const char *path, const char *header) {
    if (tn_file) fclose(tn_file);
    if (!(tn_file = fopen(path, "wb"))) return TN_FAIL("couldn't write to %s.", path);
    uint64_t length = strlen(header), padded = (10 + length + 1 + 63) / 64 * 64 - 10;
    if (padded > 65535) return TN_FAIL("the shape is too long for a .npy file.");
    unsigned char start[10] = {0x93, 'N', 'U', 'M', 'P', 'Y', 1, 0, (unsigned char)padded, (unsigned char)(padded >> 8)};
    fwrite(start, 1, 10, tn_file);
    fwrite(header, 1, length, tn_file);
    for (; length < padded - 1; length++) fputc(' ', tn_file);
    fputc('\n', tn_file);
    return true;
}

/* The next tensor from the open file, in the shape given by tn_shape_add.
 * It starts at `offset` and ends at `end` (-1 if the file doesn't say).
 * `kind` is how each number is stored, in safetensors' names: F64, F32,
 * F16, BF16, I64, I32, I16, I8, U8 or BOOL. */
static Tensor *tn_file_read(int64_t offset, int64_t end, const char *kind) {
    static const char *kinds[] = {"F64", "F32", "F16", "BF16", "I64", "I32", "I16", "I8", "U8", "BOOL"};
    static const int sizes[] = {8, 4, 2, 2, 8, 4, 2, 1, 1, 1};
    int which = -1, size = 0;
    for (int i = 0; i < 10; i++) if (!strcmp(kind, kinds[i])) which = i, size = sizes[i];
    if (!tn_file) return TN_NONE("no file is open.");
    if (which < 0) return TN_NONE("it stores numbers as %s, which tensor can't read (it reads F64, F32, F16, BF16, I64, I32, I16, I8, U8 and BOOL).", kind);
    Tensor *t = tn_new(tn_shape_count, tn_shape_now);
    if (!t) return 0;
    uint64_t room = tn_file_size - tn_file_start;
    if (offset < 0 || (uint64_t)offset > room || (uint64_t)t->n > (room - offset) / size || fseeko(tn_file, (off_t)(tn_file_start + offset), SEEK_SET)) {
        tn_let_go(t);
        return TN_NONE("the file is cut short.");
    }
    if (end != -1 && end - offset != t->n * size) {
        const char *shape = tn_shape_text(t);
        tn_let_go(t);
        return TN_NONE("the shape %s doesn't fit the %lld bytes the file has for it.", shape, (long long)(end - offset));
    }
    bool fine = true;
    if (which == 1) fine = fread(t->data, 4, t->n, tn_file) == (size_t)t->n;
    else for (int64_t i = 0; fine && i < t->n; i++) {
        uint16_t h = 0;
        double d = 0;
        unsigned char raw[8] = {0};
        if (which != 0 && which != 2 && which != 3) {
            fine = fread(raw, size, 1, tn_file) == 1;
            int64_t whole = 0;
            if (which == 4) memcpy(&whole, raw, 8);
            else if (which == 5) { int32_t x; memcpy(&x, raw, 4); whole = x; }
            else if (which == 6) { int16_t x; memcpy(&x, raw, 2); whole = x; }
            else if (which == 7) whole = (int8_t)raw[0];
            else whole = raw[0];
            t->data[i] = (float)whole;
            continue;
        }
        fine = fread(size == 8 ? (void *)&d : (void *)&h, size, 1, tn_file) == 1;
        if (size == 8) t->data[i] = (float)d;
        else if (which == 3) {
            uint32_t bits = (uint32_t)h << 16;
            memcpy(&t->data[i], &bits, 4);
        } else {
            int power = h >> 10 & 31, part = h & 1023;
            float x = power == 31 ? (part ? NAN : INFINITY) : power ? ldexpf(1024 + part, power - 25) : ldexpf(part, -24);
            t->data[i] = h >> 15 ? -x : x;
        }
    }
    if (!fine) {
        tn_let_go(t);
        return TN_NONE("the file couldn't be read.");
    }
    return t;
}

static void tn_file_close(void) {
    if (tn_file) fclose(tn_file);
    tn_file = 0;
}

#endif
