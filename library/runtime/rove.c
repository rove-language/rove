/*
 * The Rove runtime: the C code every translated Rove program runs on.
 *
 * The translator pastes this file in front of each program it writes, so a
 * Rove program compiles to one self-contained C file.
 *
 * Values
 *   Every Rove value is an RV: a small tagged union. Numbers, true/false and
 *   nothing live inside it; text, lists and functions point to the heap.
 *   Numbers are whole (int64) until a calculation needs a decimal point.
 *
 * Errors
 *   Anything that goes wrong while running calls rv_stop(), which prints a
 *   "Stopped:" report in the same style as the checker's "Error:" reports,
 *   pointing at the line of Rove code, and exits with status 1.
 *
 * Memory
 *   For now memory is never handed back while the program runs; it is all
 *   returned when the program ends. Fine for scripts and tools, but long
 *   running programs will want the memory setting (auto/owned/manual) from
 *   the design, which is still to come.
 */

#include <ctype.h>
#include <errno.h>
#include <inttypes.h>
#include <math.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifndef _WIN32
#include <pthread.h>
#endif

/* ---------------------------------------------------------------- values */

typedef enum {
    RV_UNSET = 0, /* a name that hasn't been given its value yet */
    RV_NOTHING,
    RV_BOOL,
    RV_WHOLE,
    RV_DECIMAL,
    RV_TEXT,
    RV_LIST,
    RV_FUNC,
} RvKind;

typedef struct RvText RvText;
typedef struct RvList RvList;
typedef struct RvFunc RvFunc;

typedef struct {
    RvKind kind;
    union {
        bool b;
        int64_t i;
        double d;
        RvText *t;
        RvList *l;
        RvFunc *f;
    } as;
} RV;

struct RvText {
    int64_t len; /* in bytes; text is UTF-8 */
    char data[];
};

struct RvList {
    int64_t len, cap;
    RV *items;
};

/* Every function, written in Rove or built in, is called the same way.
 * `settings` is NULL when the caller didn't pass any (the function then
 * uses its defaults). */
typedef RV (*RvCode)(RvFunc *self, int argc, RV *argv, const RV *settings);

struct RvFunc {
    RvCode code;
    const char *name;
    const char *param_names; /* "width, height", for messages */
    int nparams;             /* -1: any number */
    int nrequired;
    bool builtin;
    int ncells;
    RV **cells; /* the variables it captured from around it */
};

/* Where in the Rove file something happened, for error reports. */
typedef struct {
    int line, col, len;
} RvWhere;
#define RW(l, c, n) ((RvWhere){(l), (c), (n)})
static const RvWhere RV_NOWHERE = {0, 0, 0};

static inline RV rv_nothing(void) { RV v; v.kind = RV_NOTHING; v.as.i = 0; return v; }
static inline RV rv_bool(bool b) { RV v; v.kind = RV_BOOL; v.as.i = 0; v.as.b = b; return v; }
static inline RV rv_whole(int64_t i) { RV v; v.kind = RV_WHOLE; v.as.i = i; return v; }
static inline RV rv_decimal(double d) { RV v; v.kind = RV_DECIMAL; v.as.d = d; return v; }
static inline RV rv_list_value(RvList *l) { RV v; v.kind = RV_LIST; v.as.l = l; return v; }
static inline RV rv_func_value(RvFunc *f) { RV v; v.kind = RV_FUNC; v.as.f = f; return v; }
static inline RV rv_unset(void) { RV v; v.kind = RV_UNSET; v.as.i = 0; return v; }

static inline bool rv_is_number(RV v) { return v.kind == RV_WHOLE || v.kind == RV_DECIMAL; }
static inline double rv_as_double(RV v) { return v.kind == RV_WHOLE ? (double)v.as.i : v.as.d; }

/* ---------------------------------------------------------------- memory */

static void rv_out_of_memory(void);

static void *rv_alloc(size_t size) {
    void *p = malloc(size ? size : 1);
    if (!p) rv_out_of_memory();
    return p;
}

static void *rv_realloc(void *old, size_t size) {
    void *p = realloc(old, size ? size : 1);
    if (!p) rv_out_of_memory();
    return p;
}

/* A heap cell holding one value, for variables that a function with no name
 * (or a nested function) captures. */
static RV *rv_cell(RV v) {
    RV *cell = rv_alloc(sizeof(RV));
    *cell = v;
    return cell;
}

/* ------------------------------------------------------- the source file */

static const char *rv_filename = "program.rv";
static const char *const *rv_source_lines = NULL;
static int rv_source_count = 0;
static int rv_depth = 0;
#define RV_MAX_DEPTH 100000

/* ---------------------------------------------------------------- errors */

static void rv_report(const char *label, RvWhere w, const char *message, const char *pointer, const char *fix) {
    fflush(stdout);
    fprintf(stderr, "%s: %s\n", label, message);
    if (w.line > 0) {
        fprintf(stderr, "  --> %s, line %d\n", rv_filename, w.line);
        if (w.line <= rv_source_count) {
            char num[32];
            snprintf(num, sizeof num, "%d", w.line);
            int pad = (int)strlen(num);
            const char *code = rv_source_lines[w.line - 1];
            int end = (int)strlen(code);
            while (end > 0 && (code[end - 1] == ' ' || code[end - 1] == '\t' || code[end - 1] == '\r')) end--;
            fprintf(stderr, " %*s |\n", pad, "");
            fprintf(stderr, " %s | %.*s\n", num, end, code);
            fprintf(stderr, " %*s | %*s", pad, "", w.col - 1, "");
            for (int i = 0; i < (w.len > 0 ? w.len : 1); i++) fputc('^', stderr);
            if (pointer) fprintf(stderr, " %s", pointer);
            fputc('\n', stderr);
        }
    }
    if (fix) {
        fprintf(stderr, "\n  Fix: ");
        for (const char *p = fix; *p; p++) {
            fputc(*p, stderr);
            if (*p == '\n') fputs("       ", stderr);
        }
        fputc('\n', stderr);
    }
    fflush(stderr);
}

/* Stop the program with a report. `fix` may be NULL. */
static void rv_stop(RvWhere w, const char *fix, const char *fmt, ...) {
    char message[1024];
    va_list args;
    va_start(args, fmt);
    vsnprintf(message, sizeof message, fmt, args);
    va_end(args);
    rv_report("Stopped", w, message, NULL, fix);
    exit(1);
}

static void rv_out_of_memory(void) {
    rv_report("Stopped", RV_NOWHERE, "the computer ran out of memory.", NULL, NULL);
    exit(1);
}

static const char *rv_type_name(RV v) {
    switch (v.kind) {
    case RV_BOOL: return "a true/false value";
    case RV_WHOLE:
    case RV_DECIMAL: return "a number";
    case RV_TEXT: return "text";
    case RV_LIST: return "a list";
    case RV_NOTHING: return "nothing";
    case RV_FUNC: return "a function";
    default: return "a value";
    }
}

/* Reading a name before the line that makes it has run. */
static inline RV rv_read(RV v, const char *name, RvWhere w) {
    if (__builtin_expect(v.kind == RV_UNSET, 0)) {
        char fix[256];
        snprintf(fix, sizeof fix, "make sure the line that makes \"%s\" runs before this one.", name);
        rv_stop(w, fix, "\"%s\" hasn't been given a value yet when this line runs.", name);
    }
    return v;
}

static inline void rv_enter(void) {
    if (__builtin_expect(++rv_depth > RV_MAX_DEPTH, 0)) {
        rv_report("Stopped", RV_NOWHERE, "a function kept calling itself and never stopped.", NULL, NULL);
        exit(1);
    }
}
static inline void rv_leave(void) { rv_depth--; }

/* ------------------------------------------------------------------ text */

static RV rv_text_n(const char *data, int64_t len) {
    RvText *t = rv_alloc(sizeof(RvText) + (size_t)len + 1);
    t->len = len;
    memcpy(t->data, data, (size_t)len);
    t->data[len] = 0;
    RV v;
    v.kind = RV_TEXT;
    v.as.t = t;
    return v;
}

static RV rv_text(const char *s) { return rv_text_n(s, (int64_t)strlen(s)); }

/* A growing buffer for building text. */
typedef struct {
    char *data;
    int64_t len, cap;
} RvBuf;

static void rv_buf_init(RvBuf *b) {
    b->cap = 64;
    b->len = 0;
    b->data = rv_alloc((size_t)b->cap);
}

static void rv_buf_add(RvBuf *b, const char *s, int64_t n) {
    if (b->len + n + 1 > b->cap) {
        while (b->len + n + 1 > b->cap) b->cap *= 2;
        b->data = rv_realloc(b->data, (size_t)b->cap);
    }
    memcpy(b->data + b->len, s, (size_t)n);
    b->len += n;
    b->data[b->len] = 0;
}

static void rv_buf_cstr(RvBuf *b, const char *s) { rv_buf_add(b, s, (int64_t)strlen(s)); }

static RV rv_buf_done(RvBuf *b) {
    RV v = rv_text_n(b->data, b->len);
    free(b->data);
    return v;
}

/* Characters, not bytes: "héllo" has 5. */
static int64_t rv_utf8_count(const char *s, int64_t n) {
    int64_t count = 0;
    for (int64_t i = 0; i < n; i++)
        if (((unsigned char)s[i] & 0xC0) != 0x80) count++;
    return count;
}

/* The byte where character number `index` starts (index <= count). */
static int64_t rv_utf8_offset(const char *s, int64_t n, int64_t index) {
    int64_t seen = 0;
    for (int64_t i = 0; i < n; i++) {
        if (((unsigned char)s[i] & 0xC0) != 0x80) {
            if (seen == index) return i;
            seen++;
        }
    }
    return n;
}

/* --------------------------------------------------------------- numbers */

/* The shortest digits that read back as exactly `d` (d >= 0). Fills
 * `digits` (no point, no trailing zeros) and sets exp10 so the value is
 * 0.DIGITS x 10^exp10. */
static void rv_decimal_digits(double d, char *digits, int *exp10) {
    char buf[64];
    for (int precision = 1; precision <= 17; precision++) {
        snprintf(buf, sizeof buf, "%.*e", precision - 1, d);
        if (strtod(buf, NULL) == d) break;
    }
    int n = 0;
    char *p = buf;
    for (; *p && *p != 'e'; p++)
        if (isdigit((unsigned char)*p)) digits[n++] = *p;
    digits[n] = 0;
    *exp10 = atoi(p + 1) + 1;
    while (n > 1 && digits[n - 1] == '0') digits[--n] = 0;
}

/* `x` written with exactly `places` digits after the point, rounding half
 * up the way people do (2.675 -> 2.68). The rounding works on the shortest
 * digits that stand for x, so it matches what people see, not the tiny
 * binary error underneath. */
static void rv_fixed(RV x, int64_t places, RvBuf *out) {
    char digits[400];
    int exp10;
    bool negative;
    if (places > 300) places = 300;
    if (x.kind == RV_WHOLE) {
        negative = x.as.i < 0;
        snprintf(digits, sizeof digits, "%" PRIu64, negative ? (uint64_t)0 - (uint64_t)x.as.i : (uint64_t)x.as.i);
        exp10 = (int)strlen(digits);
    } else {
        double d = x.as.d;
        if (isnan(d)) { rv_buf_cstr(out, "nan"); return; }
        if (isinf(d)) { rv_buf_cstr(out, d < 0 ? "-infinity" : "infinity"); return; }
        negative = d < 0;
        rv_decimal_digits(fabs(d), digits, &exp10);
        if (strcmp(digits, "0") == 0) exp10 = 1;
    }
    int n = (int)strlen(digits);
    /* The kept digits: `int_len` before the point, `places` after. A
     * leading spare '0' leaves room for a carry (9.99 -> 10.0). */
    int int_len = exp10 > 0 ? exp10 : 1;
    int total = int_len + (int)places;
    int offset = exp10 - int_len; /* kept digit i is digits[i + offset] */
    char *kept = rv_alloc((size_t)total + 2);
    kept[0] = '0';
    for (int i = 0; i < total; i++) {
        int src = i + offset;
        kept[i + 1] = (src >= 0 && src < n) ? digits[src] : '0';
    }
    int next = total + offset;
    if (next >= 0 && next < n && digits[next] >= '5') {
        for (int i = total; i >= 0; i--) {
            if (kept[i] == '9') kept[i] = '0';
            else { kept[i]++; break; }
        }
    }
    int whole_len = int_len + 1;
    int skip = 0;
    while (skip < whole_len - 1 && kept[skip] == '0') skip++;
    bool all_zero = true;
    for (int i = 0; i < total + 1; i++)
        if (kept[i] != '0') all_zero = false;
    if (negative && !all_zero) rv_buf_cstr(out, "-");
    rv_buf_add(out, kept + skip, whole_len - skip);
    if (places > 0) {
        rv_buf_cstr(out, ".");
        rv_buf_add(out, kept + whole_len, places);
    }
    free(kept);
}

static void rv_show_number(RV v, RvBuf *b) {
    char buf[64];
    if (v.kind == RV_WHOLE) {
        snprintf(buf, sizeof buf, "%" PRId64, v.as.i);
        rv_buf_cstr(b, buf);
        return;
    }
    double d = v.as.d;
    if (isnan(d)) { rv_buf_cstr(b, "nan"); return; }
    if (isinf(d)) { rv_buf_cstr(b, d < 0 ? "-infinity" : "infinity"); return; }
    if (d == floor(d) && fabs(d) < 1e15) {
        snprintf(buf, sizeof buf, "%" PRId64, (int64_t)d);
        rv_buf_cstr(b, buf);
        return;
    }
    if (fabs(d) >= 1e15) {
        snprintf(buf, sizeof buf, "%.17g", d);
        rv_buf_cstr(b, buf);
        return;
    }
    /* Up to 10 digits after the point, which hides tiny errors like
     * 0.30000000000000004. */
    snprintf(buf, sizeof buf, "%.10f", d);
    int n = (int)strlen(buf);
    while (n > 0 && buf[n - 1] == '0') n--;
    if (n > 0 && buf[n - 1] == '.') n--;
    buf[n] = 0;
    if (strcmp(buf, "-0") == 0) strcpy(buf, "0");
    rv_buf_cstr(b, buf);
}

/* ---------------------------------------------------------------- lists */

static RvList *rv_list_new(int64_t cap) {
    RvList *l = rv_alloc(sizeof(RvList));
    l->len = 0;
    l->cap = cap < 4 ? 4 : cap;
    l->items = rv_alloc(sizeof(RV) * (size_t)l->cap);
    return l;
}

static void rv_list_push(RvList *l, RV v) {
    if (l->len == l->cap) {
        l->cap *= 2;
        l->items = rv_realloc(l->items, sizeof(RV) * (size_t)l->cap);
    }
    l->items[l->len++] = v;
}

static RV rv_list_of(int64_t n, const RV *items) {
    RvList *l = rv_list_new(n);
    if (n) memcpy(l->items, items, sizeof(RV) * (size_t)n);
    l->len = n;
    return rv_list_value(l);
}

static inline RV rv_list_at(RV list, int64_t i) { return list.as.l->items[i]; }

/* ---------------------------------------------------------------- showing */

static void rv_show_into(RvBuf *b, RV v, bool inside) {
    switch (v.kind) {
    case RV_UNSET:
    case RV_NOTHING: rv_buf_cstr(b, "nothing"); break;
    case RV_BOOL: rv_buf_cstr(b, v.as.b ? "true" : "false"); break;
    case RV_WHOLE:
    case RV_DECIMAL: rv_show_number(v, b); break;
    case RV_TEXT:
        if (inside) rv_buf_cstr(b, "\"");
        rv_buf_add(b, v.as.t->data, v.as.t->len);
        if (inside) rv_buf_cstr(b, "\"");
        break;
    case RV_LIST:
        rv_buf_cstr(b, "[");
        for (int64_t i = 0; i < v.as.l->len; i++) {
            if (i) rv_buf_cstr(b, ", ");
            rv_show_into(b, v.as.l->items[i], true);
        }
        rv_buf_cstr(b, "]");
        break;
    case RV_FUNC:
        rv_buf_cstr(b, v.as.f->builtin ? "<built-in " : "<fn ");
        rv_buf_cstr(b, v.as.f->name);
        rv_buf_cstr(b, ">");
        break;
    }
}

static RV rv_show(RV v, bool inside) {
    if (v.kind == RV_TEXT && !inside) return v;
    RvBuf b;
    rv_buf_init(&b);
    rv_show_into(&b, v, inside);
    return rv_buf_done(&b);
}

/* A short C string for messages: the value as it would be shown inside a
 * list, cut short if it's long. */
static const char *rv_brief(RV v) {
    RV t = rv_show(v, true);
    if (t.as.t->len > 60) strcpy(t.as.t->data + 57, "...");
    return t.as.t->data;
}

/* ------------------------------------------------------------ arithmetic */

static inline bool rv_truthy(RV v) {
    switch (v.kind) {
    case RV_BOOL: return v.as.b;
    case RV_WHOLE: return v.as.i != 0;
    case RV_DECIMAL: return v.as.d != 0;
    case RV_TEXT: return v.as.t->len != 0;
    case RV_LIST: return v.as.l->len != 0;
    case RV_FUNC: return true;
    default: return false;
    }
}

static void rv_too_big(RvWhere w) {
    rv_stop(w, "if you need bigger numbers, use a decimal, like 1.0 * x.",
            "this number got too big for a whole number (the most is 9223372036854775807).");
}

static void rv_cant_do(const char *op, RV a, RV b, RvWhere w) {
    const char *words = strcmp(op, "-") == 0   ? "subtract"
                        : strcmp(op, "*") == 0 ? "multiply"
                        : strcmp(op, "/") == 0 ? "divide"
                                               : "find the remainder of";
    rv_stop(w, NULL, "I can only %s numbers, but got %s and %s.", words, rv_type_name(a), rv_type_name(b));
}

static RV rv_add_slow(RV a, RV b, RvWhere w) {
    if (rv_is_number(a) && rv_is_number(b)) return rv_decimal(rv_as_double(a) + rv_as_double(b));
    if (a.kind == RV_TEXT && b.kind == RV_TEXT) {
        RvBuf buf;
        rv_buf_init(&buf);
        rv_buf_add(&buf, a.as.t->data, a.as.t->len);
        rv_buf_add(&buf, b.as.t->data, b.as.t->len);
        return rv_buf_done(&buf);
    }
    if (a.kind == RV_LIST && b.kind == RV_LIST) {
        RvList *l = rv_list_new(a.as.l->len + b.as.l->len);
        for (int64_t i = 0; i < a.as.l->len; i++) rv_list_push(l, a.as.l->items[i]);
        for (int64_t i = 0; i < b.as.l->len; i++) rv_list_push(l, b.as.l->items[i]);
        return rv_list_value(l);
    }
    if (a.kind == RV_TEXT || b.kind == RV_TEXT)
        rv_stop(w, "put the value inside the text with curly braces, like \"Total: {total}\"",
                "I can't add %s and %s.", rv_type_name(a), rv_type_name(b));
    rv_stop(w, NULL, "I can't add %s and %s.", rv_type_name(a), rv_type_name(b));
    return rv_nothing();
}

static inline RV rv_add(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        int64_t r;
        if (__builtin_add_overflow(a.as.i, b.as.i, &r)) rv_too_big(w);
        return rv_whole(r);
    }
    return rv_add_slow(a, b, w);
}

static inline RV rv_sub(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        int64_t r;
        if (__builtin_sub_overflow(a.as.i, b.as.i, &r)) rv_too_big(w);
        return rv_whole(r);
    }
    if (!rv_is_number(a) || !rv_is_number(b)) rv_cant_do("-", a, b, w);
    return rv_decimal(rv_as_double(a) - rv_as_double(b));
}

static inline RV rv_mul(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        int64_t r;
        if (__builtin_mul_overflow(a.as.i, b.as.i, &r)) rv_too_big(w);
        return rv_whole(r);
    }
    if (!rv_is_number(a) || !rv_is_number(b)) rv_cant_do("*", a, b, w);
    return rv_decimal(rv_as_double(a) * rv_as_double(b));
}

/* 7 / 2 is 3.5, and 6 / 2 is the whole number 3. */
static RV rv_div(RV a, RV b, RvWhere w) {
    if (!rv_is_number(a) || !rv_is_number(b)) rv_cant_do("/", a, b, w);
    if (rv_as_double(b) == 0) rv_stop(w, NULL, "I can't divide by zero.");
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        if (b.as.i == -1 && a.as.i == INT64_MIN) rv_too_big(w);
        if (a.as.i % b.as.i == 0) return rv_whole(a.as.i / b.as.i);
        return rv_decimal((double)a.as.i / (double)b.as.i);
    }
    return rv_decimal(rv_as_double(a) / rv_as_double(b));
}

/* The remainder takes the sign of the divisor: -7 % 3 is 2. */
static RV rv_rem(RV a, RV b, RvWhere w) {
    if (!rv_is_number(a) || !rv_is_number(b)) rv_cant_do("%", a, b, w);
    if (rv_as_double(b) == 0) rv_stop(w, NULL, "I can't divide by zero.");
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        if (b.as.i == -1) return rv_whole(0);
        int64_t r = a.as.i % b.as.i;
        if (r != 0 && ((r < 0) != (b.as.i < 0))) r += b.as.i;
        return rv_whole(r);
    }
    double x = rv_as_double(a), y = rv_as_double(b);
    double r = fmod(x, y);
    if (r != 0 && ((r < 0) != (y < 0))) r += y;
    return rv_decimal(r);
}

static RV rv_neg(RV a, RvWhere w) {
    if (a.kind == RV_WHOLE) {
        if (a.as.i == INT64_MIN) rv_too_big(w);
        return rv_whole(-a.as.i);
    }
    if (a.kind == RV_DECIMAL) return rv_decimal(-a.as.d);
    rv_stop(w, NULL, "I can't make %s negative.", rv_type_name(a));
    return rv_nothing();
}

static bool rv_equal(RV a, RV b) {
    if (rv_is_number(a) && rv_is_number(b)) {
        if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return a.as.i == b.as.i;
        return rv_as_double(a) == rv_as_double(b);
    }
    if (a.kind != b.kind) return false;
    switch (a.kind) {
    case RV_BOOL: return a.as.b == b.as.b;
    case RV_TEXT: return a.as.t->len == b.as.t->len && memcmp(a.as.t->data, b.as.t->data, (size_t)a.as.t->len) == 0;
    case RV_LIST:
        if (a.as.l->len != b.as.l->len) return false;
        for (int64_t i = 0; i < a.as.l->len; i++)
            if (!rv_equal(a.as.l->items[i], b.as.l->items[i])) return false;
        return true;
    case RV_FUNC: return a.as.f == b.as.f;
    default: return true;
    }
}

/* Compare two values for ordering. Sets *ok to false if they can't be
 * compared (different kinds, or kinds without an order). */
static int rv_order(RV a, RV b, bool *ok) {
    *ok = true;
    if (rv_is_number(a) && rv_is_number(b)) {
        if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return (a.as.i > b.as.i) - (a.as.i < b.as.i);
        double x = rv_as_double(a), y = rv_as_double(b);
        return (x > y) - (x < y);
    }
    if (a.kind == RV_TEXT && b.kind == RV_TEXT) {
        int64_t n = a.as.t->len < b.as.t->len ? a.as.t->len : b.as.t->len;
        int c = memcmp(a.as.t->data, b.as.t->data, (size_t)n);
        if (c) return c < 0 ? -1 : 1;
        return (a.as.t->len > b.as.t->len) - (a.as.t->len < b.as.t->len);
    }
    if (a.kind == RV_LIST && b.kind == RV_LIST) {
        int64_t n = a.as.l->len < b.as.l->len ? a.as.l->len : b.as.l->len;
        for (int64_t i = 0; i < n; i++) {
            if (rv_equal(a.as.l->items[i], b.as.l->items[i])) continue;
            return rv_order(a.as.l->items[i], b.as.l->items[i], ok);
        }
        return (a.as.l->len > b.as.l->len) - (a.as.l->len < b.as.l->len);
    }
    *ok = false;
    return 0;
}

static int rv_compare(RV a, RV b, const char *op, RvWhere w) {
    bool ok;
    int c = rv_order(a, b, &ok);
    if (!ok) rv_stop(w, NULL, "I can't compare %s with %s using %s.", rv_type_name(a), rv_type_name(b), op);
    return c;
}

static inline RV rv_less(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i < b.as.i);
    return rv_bool(rv_compare(a, b, "<", w) < 0);
}
static inline RV rv_less_eq(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i <= b.as.i);
    return rv_bool(rv_compare(a, b, "<=", w) <= 0);
}
static inline RV rv_greater(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i > b.as.i);
    return rv_bool(rv_compare(a, b, ">", w) > 0);
}
static inline RV rv_greater_eq(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i >= b.as.i);
    return rv_bool(rv_compare(a, b, ">=", w) >= 0);
}
static inline RV rv_eq(RV a, RV b) { return rv_bool(rv_equal(a, b)); }
static inline RV rv_not_eq(RV a, RV b) { return rv_bool(!rv_equal(a, b)); }

/* A whole number from a number value, or stop with `message` (which gets
 * the value shown in place of its %s). */
static int64_t rv_whole_of(RV v, RvWhere w, const char *message) {
    if (v.kind == RV_WHOLE) return v.as.i;
    if (v.kind == RV_DECIMAL && v.as.d == floor(v.as.d) && fabs(v.as.d) < 9.2e18) return (int64_t)v.as.d;
    rv_stop(w, NULL, message, rv_brief(v));
    return 0;
}

/* -------------------------------------------------------- lists and text */

static const char RV_RANGE_MESSAGE[] = "a range like 1...5 needs whole numbers, but got %s.";

static RV rv_range(RV start, RV end, RvWhere w) {
    int64_t s = rv_whole_of(start, w, RV_RANGE_MESSAGE);
    int64_t e = rv_whole_of(end, w, RV_RANGE_MESSAGE);
    int64_t step = e >= s ? 1 : -1;
    uint64_t count = (e >= s ? (uint64_t)e - (uint64_t)s : (uint64_t)s - (uint64_t)e) + 1;
    if (count > 1000000000ULL) rv_stop(w, NULL, "this range has more than a billion numbers in it.");
    RvList *l = rv_list_new((int64_t)count);
    for (int64_t i = s;; i += step) {
        rv_list_push(l, rv_whole(i));
        if (i == e) break;
    }
    return rv_list_value(l);
}

/* How many numbers `for i in s...e` walks through, and in which direction. */
static uint64_t rv_range_count(RV start, RV end, RvWhere w, int64_t *s, int64_t *step) {
    *s = rv_whole_of(start, w, RV_RANGE_MESSAGE);
    int64_t e = rv_whole_of(end, w, RV_RANGE_MESSAGE);
    *step = e >= *s ? 1 : -1;
    return (e >= *s ? (uint64_t)e - (uint64_t)*s : (uint64_t)*s - (uint64_t)e) + 1;
}

static RV rv_text_chars(RV t) {
    RvList *l = rv_list_new(t.as.t->len);
    const char *s = t.as.t->data;
    int64_t n = t.as.t->len;
    for (int64_t i = 0; i < n;) {
        int64_t j = i + 1;
        while (j < n && ((unsigned char)s[j] & 0xC0) == 0x80) j++;
        rv_list_push(l, rv_text_n(s + i, j - i));
        i = j;
    }
    return rv_list_value(l);
}

/* What `for x in items` walks through: a copy of a list, so changing the
 * list inside the loop doesn't trip it up, or the letters of some text. */
static RvList *rv_iterate(RV items, RvWhere w) {
    if (items.kind == RV_LIST) return rv_list_of(items.as.l->len, items.as.l->items).as.l;
    if (items.kind == RV_TEXT) return rv_text_chars(items).as.l;
    rv_stop(w, NULL, "for can only walk through a list, a range or text, not %s.", rv_type_name(items));
    return NULL;
}

static int64_t rv_position(RV items, RV index, RvWhere w, int64_t length) {
    if (items.kind != RV_LIST && items.kind != RV_TEXT)
        rv_stop(w, NULL, "only lists and text have positions [ ], but this is %s.", rv_type_name(items));
    int64_t i = 0;
    if (index.kind == RV_WHOLE) i = index.as.i;
    else if (index.kind == RV_DECIMAL && index.as.d == floor(index.as.d) && fabs(index.as.d) < 9.2e18) i = (int64_t)index.as.d;
    else rv_stop(w, NULL, "a position in [ ] must be a whole number, not %s.", rv_brief(index));
    if (i < -length || i >= length) {
        if (length == 0) rv_stop(w, NULL, "there's no item at position %" PRId64 ", because it's empty.", i);
        rv_stop(w, "positions start at 0, so the last one is length - 1.",
                "there's no item at position %" PRId64 ". It has %" PRId64 " items, at positions 0 to %" PRId64 ".", i,
                length, length - 1);
    }
    return i < 0 ? i + length : i;
}

static RV rv_index(RV items, RV index, RvWhere w) {
    if (items.kind == RV_LIST) {
        if (index.kind == RV_WHOLE && index.as.i >= 0 && index.as.i < items.as.l->len) return items.as.l->items[index.as.i];
        return items.as.l->items[rv_position(items, index, w, items.as.l->len)];
    }
    if (items.kind == RV_TEXT) {
        const char *s = items.as.t->data;
        int64_t n = items.as.t->len;
        int64_t i = rv_position(items, index, w, rv_utf8_count(s, n));
        int64_t start = rv_utf8_offset(s, n, i), end = rv_utf8_offset(s, n, i + 1);
        return rv_text_n(s + start, end - start);
    }
    rv_position(items, index, w, 0);
    return rv_nothing();
}

static void rv_set_index(RV items, RV index, RV value, RvWhere w) {
    if (items.kind == RV_TEXT)
        rv_stop(w, "build new text instead, with + or {}", "text can't be changed one letter at a time.");
    if (items.kind != RV_LIST) rv_position(items, index, w, 0);
    items.as.l->items[rv_position(items, index, w, items.as.l->len)] = value;
}

static RV rv_length(RV v, RvWhere w) {
    if (v.kind == RV_LIST) return rv_whole(v.as.l->len);
    if (v.kind == RV_TEXT) return rv_whole(rv_utf8_count(v.as.t->data, v.as.t->len));
    rv_stop(w, NULL, "%s doesn't have anything called \".length\".", rv_type_name(v));
    return rv_nothing();
}

/* ------------------------------------------------------------- methods */

static RV rv_m_add(RV target, RV value, RvWhere w) {
    if (target.kind != RV_LIST)
        rv_stop(w, NULL, "%s doesn't have an action called \".add()\".", rv_type_name(target));
    rv_list_push(target.as.l, value);
    return rv_nothing();
}

static RV rv_m_contains(RV target, RV value, RvWhere w) {
    if (target.kind == RV_LIST) {
        for (int64_t i = 0; i < target.as.l->len; i++)
            if (rv_equal(target.as.l->items[i], value)) return rv_bool(true);
        return rv_bool(false);
    }
    if (target.kind == RV_TEXT) {
        if (value.kind != RV_TEXT) rv_stop(w, NULL, "text can only contain other text.");
        if (value.as.t->len == 0) return rv_bool(true);
        for (int64_t i = 0; i + value.as.t->len <= target.as.t->len; i++)
            if (memcmp(target.as.t->data + i, value.as.t->data, (size_t)value.as.t->len) == 0) return rv_bool(true);
        return rv_bool(false);
    }
    rv_stop(w, NULL, "%s doesn't have an action called \".contains()\".", rv_type_name(target));
    return rv_nothing();
}

static RV rv_m_case(RV target, bool upper, RvWhere w) {
    if (target.kind != RV_TEXT)
        rv_stop(w, NULL, "%s doesn't have an action called \".%s()\".", rv_type_name(target), upper ? "upper" : "lower");
    RV out = rv_text_n(target.as.t->data, target.as.t->len);
    for (int64_t i = 0; i < out.as.t->len; i++) {
        unsigned char c = (unsigned char)out.as.t->data[i];
        if (c < 128) out.as.t->data[i] = (char)(upper ? toupper(c) : tolower(c));
    }
    return out;
}

static RV rv_m_upper(RV target, RvWhere w) { return rv_m_case(target, true, w); }
static RV rv_m_lower(RV target, RvWhere w) { return rv_m_case(target, false, w); }

/* ------------------------------------------------------------ functions */

static RV rv_closure(RvCode code, const char *name, const char *param_names, int nparams, int nrequired, int ncells,
                     RV **cells) {
    RvFunc *f = rv_alloc(sizeof(RvFunc));
    f->code = code;
    f->name = name;
    f->param_names = param_names;
    f->nparams = nparams;
    f->nrequired = nrequired;
    f->builtin = false;
    f->ncells = ncells;
    f->cells = NULL;
    if (ncells) {
        f->cells = rv_alloc(sizeof(RV *) * (size_t)ncells);
        memcpy(f->cells, cells, sizeof(RV *) * (size_t)ncells);
    }
    return rv_func_value(f);
}

/* Call a function value, checking first that it is one and that it takes
 * this many values. `settings` is NULL for the function's defaults. */
static RV rv_call_with(RV f, int argc, RV *argv, const RV *settings, RvWhere w) {
    if (f.kind != RV_FUNC)
        rv_stop(w, NULL, "%s is %s, not a function, so it can't be called.", rv_brief(f), rv_type_name(f));
    RvFunc *fn = f.as.f;
    if (fn->nparams >= 0 && (argc < fn->nrequired || argc > fn->nparams)) {
        char wanted[64];
        if (fn->nrequired == fn->nparams) snprintf(wanted, sizeof wanted, "%d", fn->nparams);
        else snprintf(wanted, sizeof wanted, "%d to %d", fn->nrequired, fn->nparams);
        rv_stop(w, NULL, "%s needs %s value(s) (%s), but got %d.", fn->name, wanted, fn->param_names, argc);
    }
    return fn->code(fn, argc, argv, settings);
}

static RV rv_call(RV f, int argc, RV *argv, RvWhere w) { return rv_call_with(f, argc, argv, NULL, w); }
static RV rv_call1(RV f, RV x, RvWhere w) { return rv_call(f, 1, &x, w); }

/* ------------------------------------------------------------ built-ins */

static RV rv_need_list(RV v, const char *fn, RvWhere w) {
    if (v.kind != RV_LIST) rv_stop(w, NULL, "%s needs a list, but got %s.", fn, rv_type_name(v));
    return v;
}

static void rv_need_numbers(RV list, const char *fn, RvWhere w) {
    for (int64_t i = 0; i < list.as.l->len; i++)
        if (!rv_is_number(list.as.l->items[i]))
            rv_stop(w, NULL, "%s only works on numbers, but the list has %s in it.", fn, rv_brief(list.as.l->items[i]));
}

/* print: end is 0 new_line, 1 space, 2 nothing */
static RV rv_print(int argc, const RV *argv, int end) {
    for (int i = 0; i < argc; i++) {
        if (i) fputc(' ', stdout);
        RV v = argv[i];
        if (v.kind == RV_TEXT) {
            fwrite(v.as.t->data, 1, (size_t)v.as.t->len, stdout);
        } else {
            RvBuf b;
            rv_buf_init(&b);
            rv_show_into(&b, v, false);
            fwrite(b.data, 1, (size_t)b.len, stdout);
            free(b.data);
        }
    }
    if (end == 0) fputc('\n', stdout);
    else if (end == 1) fputc(' ', stdout);
    return rv_nothing();
}

/* --- sorting: every method sorts (key, item) pairs --- */

typedef struct {
    RV key, item;
} RvPair;

typedef struct {
    bool high_first;
    RvWhere where;
} RvSortHow;

static int rv_sort_cmp(const RvPair *a, const RvPair *b, const RvSortHow *how) {
    bool ok;
    int c = rv_order(a->key, b->key, &ok);
    if (!ok)
        rv_stop(how->where, NULL, "I can't sort this list, because it mixes kinds of values (like text and numbers).");
    return how->high_first ? -c : c;
}

static void rv_insertion_sort(RvPair *items, int64_t n, const RvSortHow *how) {
    for (int64_t i = 1; i < n; i++) {
        RvPair p = items[i];
        int64_t j = i;
        while (j > 0 && rv_sort_cmp(&p, &items[j - 1], how) < 0) {
            items[j] = items[j - 1];
            j--;
        }
        items[j] = p;
    }
}

static void rv_merge_sort(RvPair *items, RvPair *scratch, int64_t n, const RvSortHow *how) {
    if (n <= 16) {
        rv_insertion_sort(items, n, how); /* small runs; still stable */
        return;
    }
    int64_t mid = n / 2;
    rv_merge_sort(items, scratch, mid, how);
    rv_merge_sort(items + mid, scratch, n - mid, how);
    int64_t i = 0, j = mid, k = 0;
    while (i < mid && j < n) scratch[k++] = rv_sort_cmp(&items[j], &items[i], how) < 0 ? items[j++] : items[i++];
    while (i < mid) scratch[k++] = items[i++];
    while (j < n) scratch[k++] = items[j++];
    memcpy(items, scratch, sizeof(RvPair) * (size_t)n);
}

/* Three-way quicksort. When `stable`, each pass copies the smaller, equal
 * and bigger items out in their original order; otherwise it swaps in
 * place, which is faster but may reorder ties. */
static void rv_quick_sort(RvPair *items, int64_t n, const RvSortHow *how, bool stable) {
    while (n > 1) {
        RvPair pivot = items[n / 2];
        int64_t lo, hi_start, hi;
        if (stable) {
            RvPair *parts = rv_alloc(sizeof(RvPair) * (size_t)n);
            int64_t a = 0, same = 0, b = 0;
            signed char *side = rv_alloc((size_t)n);
            for (int64_t i = 0; i < n; i++) {
                int c = rv_sort_cmp(&items[i], &pivot, how);
                side[i] = (signed char)c;
                if (c < 0) a++;
                else if (c == 0) same++;
            }
            int64_t ia = 0, is = a, ib = a + same;
            for (int64_t i = 0; i < n; i++) {
                if (side[i] < 0) parts[ia++] = items[i];
                else if (side[i] == 0) parts[is++] = items[i];
                else parts[ib++] = items[i];
            }
            b = n - a - same;
            memcpy(items, parts, sizeof(RvPair) * (size_t)n);
            free(parts);
            free(side);
            lo = a;
            hi_start = a + same;
            hi = b;
        } else {
            int64_t lt = 0, i = 0, gt = n - 1;
            while (i <= gt) {
                int c = rv_sort_cmp(&items[i], &pivot, how);
                if (c < 0) { RvPair t = items[lt]; items[lt++] = items[i]; items[i++] = t; }
                else if (c > 0) { RvPair t = items[gt]; items[gt--] = items[i]; items[i] = t; }
                else i++;
            }
            lo = lt;
            hi_start = gt + 1;
            hi = n - gt - 1;
        }
        /* Recurse into the smaller side and loop on the bigger one. */
        if (lo < hi) {
            rv_quick_sort(items, lo, how, stable);
            items += hi_start;
            n = hi;
        } else {
            rv_quick_sort(items + hi_start, hi, how, stable);
            n = lo;
        }
    }
}

/* Radix sort on whole-number keys, 8 bits at a time. Always stable. */
static void rv_radix_sort(RvPair *items, int64_t n, const RvSortHow *how) {
    for (int64_t i = 0; i < n; i++)
        if (items[i].key.kind != RV_WHOLE)
            rv_stop(how->where, "use method quick or merge for other values.",
                    "radix sort only works on whole numbers, but the list has %s in it.", rv_brief(items[i].key));
    RvPair *scratch = rv_alloc(sizeof(RvPair) * (size_t)(n ? n : 1));
    for (int shift = 0; shift < 64; shift += 8) {
        int64_t count[257] = {0};
        for (int64_t i = 0; i < n; i++) {
            uint64_t k = (uint64_t)items[i].key.as.i ^ (1ULL << 63);
            if (how->high_first) k = ~k;
            count[((k >> shift) & 0xFF) + 1]++;
        }
        for (int b = 0; b < 256; b++) count[b + 1] += count[b];
        for (int64_t i = 0; i < n; i++) {
            uint64_t k = (uint64_t)items[i].key.as.i ^ (1ULL << 63);
            if (how->high_first) k = ~k;
            scratch[count[(k >> shift) & 0xFF]++] = items[i];
        }
        memcpy(items, scratch, sizeof(RvPair) * (size_t)n);
    }
    free(scratch);
}

/* sort. method: 0 auto, 1 quick, 2 merge, 3 insertion, 4 radix.
 * stable: 0 yes, 1 no. Sorts the list in place and gives it back. */
static RV rv_sort(RV list, int high_first, int method, int stable, RV by, RvWhere w) {
    rv_need_list(list, "sort", w);
    if (by.kind != RV_NOTHING && by.kind != RV_FUNC)
        rv_stop(w, NULL, "the by setting needs a function, like <by: fn(x) = x * 2>.");
    RvList *l = list.as.l;
    int64_t n = l->len;
    RvPair *pairs = rv_alloc(sizeof(RvPair) * (size_t)(n ? n : 1));
    for (int64_t i = 0; i < n; i++) {
        pairs[i].item = l->items[i];
        pairs[i].key = by.kind == RV_FUNC ? rv_call1(by, l->items[i], w) : l->items[i];
    }
    RvSortHow how = {high_first != 0, w};
    if (method == 0) method = stable == 1 ? 1 : 2;
    switch (method) {
    case 1: rv_quick_sort(pairs, n, &how, stable == 0); break;
    case 3: rv_insertion_sort(pairs, n, &how); break;
    case 4: rv_radix_sort(pairs, n, &how); break;
    default: {
        RvPair *scratch = rv_alloc(sizeof(RvPair) * (size_t)(n ? n : 1));
        rv_merge_sort(pairs, scratch, n, &how);
        free(scratch);
    }
    }
    for (int64_t i = 0; i < n; i++) l->items[i] = pairs[i].item;
    free(pairs);
    return list;
}

static RV rv_sum_of(RV list, RvWhere w) {
    int64_t whole = 0;
    double decimal = 0;
    bool is_decimal = false;
    for (int64_t i = 0; i < list.as.l->len; i++) {
        RV v = list.as.l->items[i];
        if (v.kind == RV_WHOLE && !is_decimal) {
            if (__builtin_add_overflow(whole, v.as.i, &whole)) rv_too_big(w);
        } else {
            if (!is_decimal) {
                decimal = (double)whole;
                is_decimal = true;
            }
            decimal += rv_as_double(v);
        }
    }
    return is_decimal ? rv_decimal(decimal) : rv_whole(whole);
}

static RV rv_sum(RV list, RvWhere w) {
    rv_need_list(list, "sum", w);
    rv_need_numbers(list, "sum", w);
    return rv_sum_of(list, w);
}

static RV rv_average(RV list, RvWhere w) {
    rv_need_list(list, "average", w);
    if (list.as.l->len == 0) rv_stop(w, NULL, "I can't take the average of an empty list.");
    rv_need_numbers(list, "average", w);
    return rv_decimal(rv_as_double(rv_sum_of(list, w)) / (double)list.as.l->len);
}

static RV rv_extreme(RV list, bool biggest, RvWhere w) {
    const char *fn = biggest ? "max" : "min";
    rv_need_list(list, fn, w);
    if (list.as.l->len == 0) rv_stop(w, NULL, "an empty list has no %s item.", biggest ? "biggest" : "smallest");
    RV best = list.as.l->items[0];
    for (int64_t i = 1; i < list.as.l->len; i++) {
        bool ok;
        int c = rv_order(list.as.l->items[i], best, &ok);
        if (!ok)
            rv_stop(w, NULL, "%s can't compare the items in this list, because they are different kinds of values.", fn);
        if (biggest ? c > 0 : c < 0) best = list.as.l->items[i];
    }
    return best;
}

static RV rv_min(RV list, RvWhere w) { return rv_extreme(list, false, w); }
static RV rv_max(RV list, RvWhere w) { return rv_extreme(list, true, w); }

/* A number setting like digits or width: whole, and 0 or more. */
static int64_t rv_places(RV v, const char *setting, RvWhere w) {
    if (!rv_is_number(v) || (v.kind == RV_DECIMAL && v.as.d != floor(v.as.d)) || rv_as_double(v) < 0)
        rv_stop(w, NULL, "the %s setting needs a whole number that is 0 or more, like <%s: 2>.", setting, setting);
    return v.kind == RV_WHOLE ? v.as.i : (int64_t)v.as.d;
}

static RV rv_round(RV x, RV digits, RvWhere w) {
    if (!rv_is_number(x)) rv_stop(w, NULL, "round needs a number, but got %s.", rv_type_name(x));
    int64_t places = rv_places(digits, "digits", w);
    if (x.kind == RV_WHOLE) return places == 0 ? x : rv_decimal((double)x.as.i);
    if (isnan(x.as.d) || isinf(x.as.d)) return x;
    RvBuf b;
    rv_buf_init(&b);
    rv_fixed(x, places, &b);
    RV result = rv_decimal(strtod(b.data, NULL));
    if (places == 0) {
        errno = 0;
        long long whole = strtoll(b.data, NULL, 10);
        if (errno != ERANGE) result = rv_whole(whole);
    }
    free(b.data);
    return result;
}

static RV rv_filter(RV list, RV f, RvWhere w) {
    rv_need_list(list, "filter", w);
    RvList *src = list.as.l;
    RvList *out = rv_list_new(src->len);
    for (int64_t i = 0; i < src->len; i++)
        if (rv_truthy(rv_call1(f, src->items[i], w))) rv_list_push(out, src->items[i]);
    return rv_list_value(out);
}

static RV rv_map(RV list, RV f, RvWhere w) {
    rv_need_list(list, "map", w);
    RvList *src = list.as.l;
    RvList *out = rv_list_new(src->len);
    for (int64_t i = 0; i < src->len; i++) rv_list_push(out, rv_call1(f, src->items[i], w));
    return rv_list_value(out);
}

/* take: from_end is 0 for start, 1 for end */
static RV rv_take(RV list, RV count, int from_end, RvWhere w) {
    rv_need_list(list, "take", w);
    if (!rv_is_number(count) || rv_as_double(count) < 0) rv_stop(w, NULL, "take needs a count that is 0 or more.");
    int64_t n = count.kind == RV_WHOLE ? count.as.i : (int64_t)count.as.d;
    RvList *src = list.as.l;
    if (n > src->len) n = src->len;
    return rv_list_of(n, src->items + (from_end ? src->len - n : 0));
}

static RV rv_join(RV list, RV with, RvWhere w) {
    rv_need_list(list, "join", w);
    if (with.kind != RV_TEXT) rv_stop(w, NULL, "the with setting needs text in quotes, like <with: \", \">.");
    RvBuf b;
    rv_buf_init(&b);
    for (int64_t i = 0; i < list.as.l->len; i++) {
        if (i) rv_buf_add(&b, with.as.t->data, with.as.t->len);
        rv_show_into(&b, list.as.l->items[i], false);
    }
    return rv_buf_done(&b);
}

static RV rv_to_text(RV v) { return rv_show(v, false); }

static RV rv_to_number(RV v, RvWhere w) {
    if (rv_is_number(v)) return v;
    if (v.kind == RV_TEXT) {
        const char *s = v.as.t->data;
        while (isspace((unsigned char)*s)) s++;
        const char *digits = (*s == '-' || *s == '+') ? s + 1 : s;
        if (isdigit((unsigned char)*digits) || (*digits == '.' && isdigit((unsigned char)digits[1]))) {
            char *end;
            errno = 0;
            long long whole = strtoll(s, &end, 10);
            const char *rest = end;
            while (isspace((unsigned char)*rest)) rest++;
            if (*rest == 0 && errno == 0) return rv_whole(whole);
            double d = strtod(s, &end);
            while (isspace((unsigned char)*end)) end++;
            if (*end == 0) return rv_decimal(d);
        }
    }
    rv_stop(w, NULL, "%s is not a number.", rv_brief(v));
    return rv_nothing();
}

static RV rv_input(int argc, RV prompt) {
    if (argc > 0) {
        RV shown = rv_show(prompt, false);
        fwrite(shown.as.t->data, 1, (size_t)shown.as.t->len, stdout);
    }
    fflush(stdout);
    RvBuf b;
    rv_buf_init(&b);
    int c;
    while ((c = fgetc(stdin)) != EOF && c != '\n') {
        char ch = (char)c;
        rv_buf_add(&b, &ch, 1);
    }
    if (b.len > 0 && b.data[b.len - 1] == '\r') b.len--;
    return rv_buf_done(&b);
}

/* A value inside { } in text, with its digits, width and align settings.
 * digits is nothing for "as many as needed". */
static void rv_buf_slot(RvBuf *b, RV v, RV digits, RV width, int align_right, RvWhere w) {
    if (digits.kind == RV_NOTHING && width.kind == RV_WHOLE && width.as.i == 0) {
        rv_show_into(b, v, false);
        return;
    }
    RvBuf piece;
    rv_buf_init(&piece);
    if (digits.kind != RV_NOTHING) {
        int64_t places = rv_places(digits, "digits", w);
        if (!rv_is_number(v)) rv_stop(w, NULL, "<digits: ...> only works on numbers, but this is %s.", rv_type_name(v));
        rv_fixed(v, places, &piece);
    } else {
        rv_show_into(&piece, v, false);
    }
    int64_t wanted = rv_places(width, "width", w);
    int64_t have = rv_utf8_count(piece.data, piece.len);
    int64_t pad = wanted > have ? wanted - have : 0;
    if (align_right)
        for (int64_t i = 0; i < pad; i++) rv_buf_add(b, " ", 1);
    rv_buf_add(b, piece.data, piece.len);
    if (!align_right)
        for (int64_t i = 0; i < pad; i++) rv_buf_add(b, " ", 1);
    free(piece.data);
}

/* --- built-ins used as values, like map(xs, text) or <by: round> --- */

#define RV_UNUSED (void)self, (void)argc, (void)s
static RV rvb_print(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_print(argc, argv, 0); }
static RV rvb_sort(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_sort(argv[0], 0, 0, 0, rv_nothing(), RV_NOWHERE); }
static RV rvb_average(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_average(argv[0], RV_NOWHERE); }
static RV rvb_sum(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_sum(argv[0], RV_NOWHERE); }
static RV rvb_min(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_min(argv[0], RV_NOWHERE); }
static RV rvb_max(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_max(argv[0], RV_NOWHERE); }
static RV rvb_round(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_round(argv[0], rv_whole(0), RV_NOWHERE); }
static RV rvb_filter(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_filter(argv[0], argv[1], RV_NOWHERE); }
static RV rvb_map(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_map(argv[0], argv[1], RV_NOWHERE); }
static RV rvb_take(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_take(argv[0], argv[1], 0, RV_NOWHERE); }
static RV rvb_join(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_join(argv[0], rv_text(", "), RV_NOWHERE); }
static RV rvb_text(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_to_text(argv[0]); }
static RV rvb_number(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_to_number(argv[0], RV_NOWHERE); }
static RV rvb_input(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_input(argc, argc ? argv[0] : rv_nothing()); }

static RV rv_builtin(RvCode code, const char *name, const char *params, int nparams, int nrequired) {
    RV f = rv_closure(code, name, params, nparams, nrequired, 0, NULL);
    f.as.f->builtin = true;
    return f;
}

/* -------------------------------------------------------------- startup */

static void rv_setup(const char *filename, const char *const *lines, int count) {
    rv_filename = filename;
    rv_source_lines = lines;
    rv_source_count = count;
    static char out_buffer[1 << 16];
    setvbuf(stdout, out_buffer, _IOFBF, sizeof out_buffer);
}

static void *rv_thread_main(void *program) {
    ((void (*)(void))program)();
    return NULL;
}

/* Run the program on a thread with a big stack, so deep recursion stops
 * with a clear message instead of crashing. */
static int rv_run(void (*program)(void)) {
#ifndef _WIN32
    pthread_attr_t attr;
    pthread_t thread;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, (size_t)1 << 30);
    if (pthread_create(&thread, &attr, rv_thread_main, (void *)program) == 0) pthread_join(thread, NULL);
    else program();
#else
    program();
#endif
    fflush(stdout);
    return 0;
}
