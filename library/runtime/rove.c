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
 *   A garbage collector hands back memory nothing uses any more (see the
 *   memory section below).
 */

#define _USE_MATH_DEFINES
#define _CRT_RAND_S
#define _GNU_SOURCE /* the POSIX and Linux extras: pseudo-terminals, mkdtemp, wait4 */
#include <ctype.h>
#include <errno.h>
#include <inttypes.h>
#include <math.h>
#include <stddef.h>
#include <stdarg.h>
#include <stdbool.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
/* RV_BOARD: built for a microcontroller board, like an ESP32 or a Raspberry
 * Pi Pico, as part of an Arduino sketch (rove build --board). There's no
 * operating system there: no files, folders, other programs, terminal or
 * network sockets. Printing goes to the board's serial port, the time comes
 * from the board's clock, and memory is counted in kilobytes, not
 * gigabytes. The sketch gives the runtime those few things, as the
 * rv_hw_ functions below. */
#ifdef RV_BOARD
void rv_hw_write(const char *bytes, size_t n, int to); /* to: 1 output, 2 errors */
int rv_hw_read(void);                                  /* a byte from the serial port, or -1 */
uint32_t rv_hw_millis(void);
uint32_t rv_hw_micros(void);
void rv_hw_delay(uint32_t ms);
void rv_hw_stopped(void) __attribute__((noreturn));
size_t rv_hw_random(unsigned char *bytes, size_t n); /* from the board's hardware, or 0 */
#else
#include <dirent.h>
#endif
/* RV_WEB: built for a web browser, as WebAssembly (rove build --web). There
 * are no other programs, terminals or network sockets there; the `js`
 * library reaches the page instead. */
#if defined(__wasi__)
#define RV_WEB 1
#include <fcntl.h>
#include <unistd.h>
#elif defined(RV_BOARD)
/* only the C library */
#elif !defined(_WIN32)
#include <fcntl.h>
#include <poll.h>
#include <strings.h>
#include <sys/mman.h>
#include <signal.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/time.h>
#include <termios.h>
#include <sys/wait.h>
#include <unistd.h>
#ifdef __linux__
#include <sys/prctl.h>
#include <sys/syscall.h>
#endif
#else
#include <direct.h>
#include <fcntl.h>
#include <io.h>
#include <malloc.h>
#include <process.h>
#include <unistd.h>
#endif
#include <sys/stat.h>
#include <time.h>
#include <locale.h>
#include <wctype.h>

#ifdef _WIN32
/* What Windows' C library leaves out or calls something else. There, links
 * are followed, as if they were the file. */
#define O_CLOEXEC (_O_NOINHERIT | _O_BINARY)
#define mkdir(path, mode) _mkdir(path)
#define lstat(path, info) stat(path, info)
#define S_ISLNK(mode) 0
#define readlink(path, out, size) (-1)
#define symlink(target, path) (-1)
#define getpid() _getpid()
#define realpath(path, out) _fullpath(NULL, path, 0)
static int posix_memalign(void **out, size_t align, size_t bytes) {
    *out = _aligned_malloc(bytes, align);
    return *out ? 0 : 1;
}
static ssize_t pread(int file, void *out, size_t bytes, int64_t from) {
    if (_lseeki64(file, from, SEEK_SET) < 0) return -1;
    return _read(file, out, bytes > 1 << 30 ? 1 << 30 : (unsigned)bytes);
}
#endif

/* A long program's top-level code runs once, and gcc takes many seconds to
   optimize thousands of lines of it fully, so it gets the light setting. */
#if defined(__GNUC__) && !defined(__clang__)
#define RV_LONG_TOP __attribute__((optimize("Og")))
#else
#define RV_LONG_TOP
#endif

#ifdef RV_BOARD
/* On a board, everything printed goes out of the serial port, through the
 * sketch. These stand in for the C library's printing, which on a board
 * may go nowhere. Every system header is already in, so they can't change
 * what one declares. */
static int rv_hw_vprintf(int to, const char *format, va_list args) {
    char small[160];
    va_list again;
    va_copy(again, args);
    int n = vsnprintf(small, sizeof small, format, args);
    if (n >= 0 && (size_t)n < sizeof small) {
        rv_hw_write(small, (size_t)n, to);
    } else if (n > 0) {
        char *big = malloc((size_t)n + 1);
        if (big) {
            vsnprintf(big, (size_t)n + 1, format, again);
            rv_hw_write(big, (size_t)n, to);
            free(big);
        }
    }
    va_end(again);
    return n;
}
static int rv_hw_printf(int to, const char *format, ...) {
    va_list args;
    va_start(args, format);
    int n = rv_hw_vprintf(to, format, args);
    va_end(args);
    return n;
}
static int rv_hw_putc(int c, int to) {
    char ch = (char)c;
    rv_hw_write(&ch, 1, to);
    return c;
}
#define RV_BOARD_TO(f) ((f) == stderr ? 2 : 1)
#define printf(...) rv_hw_printf(1, __VA_ARGS__)
#define fprintf(f, ...) rv_hw_printf(RV_BOARD_TO(f), __VA_ARGS__)
#define vfprintf(f, format, args) rv_hw_vprintf(RV_BOARD_TO(f), (format), (args))
#define fputs(s, f) (rv_hw_write((s), strlen(s), RV_BOARD_TO(f)), 0)
#define fwrite(p, size, n, f) (rv_hw_write((const char *)(p), (size_t)(size) * (size_t)(n), RV_BOARD_TO(f)), (n))
#define fputc(c, f) rv_hw_putc((c), RV_BOARD_TO(f))
#define putc(c, f) rv_hw_putc((c), RV_BOARD_TO(f))
#define fflush(f) 0
#define exit(code) rv_hw_stopped()
#define RV_MAX_DEPTH 200 /* a board's stack is a few kilobytes */
/* Some boards' C libraries leave these out. */
#ifndef PRId64
#define PRId64 "lld"
#endif
#ifndef PRIu64
#define PRIu64 "llu"
#endif
#endif
#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
#include <pthread.h>
#endif
#ifdef RV_WEB
/* What the browser page gives a Rove program: functions written in
 * JavaScript, in rove-web.js. */
#define RV_WEB_IMPORT(name) __attribute__((import_module("rove"), import_name(name))) extern
#define RV_WEB_EXPORT(name) __attribute__((export_name(name)))
/* A stop inside attempt(...) can't jump back with longjmp in WebAssembly
 * without extra compiler support, so the page does it: it throws, which
 * unwinds the Rove code back to where attempt called in (rv_attempt).
 * Test blocks don't run in a browser, so their jumps only need to stop. */
RV_WEB_IMPORT("throw") void rv_web_throw(void) __attribute__((noreturn));
typedef int jmp_buf[1];
#define setjmp(buffer) 0
#define longjmp(buffer, value) rv_web_throw()
#else
#include <setjmp.h>
#endif
/* A stop ends the program. In a browser the page shows the report and the
 * page keeps going, so one mistake in a button's code doesn't end it all. */
#ifdef RV_WEB
RV_WEB_IMPORT("stopped") void rv_web_stopped(void) __attribute__((noreturn));
#define RV_STOPPED() (fflush(stdout), fflush(stderr), rv_web_stopped())
#elif defined(RV_BOARD)
#define RV_STOPPED() rv_hw_stopped() /* the sketch blinks the light, and waits */
#else
#define RV_STOPPED() exit(1)
#endif
/* For reports about the parts of Rove a computer doesn't have yet. */
#ifdef RV_WEB
#define RV_NOT_HERE "in a web browser"
#elif defined(RV_BOARD)
#define RV_NOT_HERE "on a board"
#else
#define RV_NOT_HERE "on Windows"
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
    RV_DICT,
    RV_RESULT, /* ok(value) or err(message) */
    RV_FUNC,
    RV_RECORD,
    RV_POINTER, /* something a C function gave back, kept for passing to C again */
    RV_OWNED,   /* the same, and Rove frees it: see rv_from_c_owned */
    RV_TASK,    /* what spawn gives back, for await: see "tasks" */
} RvKind;

typedef struct RvText RvText;
typedef struct RvList RvList;
typedef struct RvDict RvDict;
typedef struct RvResult RvResult;
typedef struct RvFunc RvFunc;
typedef struct RvRecord RvRecord;
typedef struct RvType RvType;
typedef struct RvOwned RvOwned;
typedef struct RvTask RvTask;

typedef struct {
    /* An RvKind, as wide as the value beside it: with four unused bytes in
     * between, the C compiler spends time keeping them when it copies one. */
    int64_t kind;
    union {
        bool b;
        int64_t i;
        double d;
        RvText *t;
        RvList *l;
        RvDict *dict;
        RvResult *res;
        RvFunc *f;
        RvRecord *r;
        void *p;
        RvOwned *own;
        RvTask *task;
    } as;
} RV;

struct RvText {
    int64_t len;  /* in bytes; text is UTF-8 */
    int64_t room; /* spare bytes after the end that `name += ...` may fill in
                     place; 0 once anything else could see this text */
    char data[];
};

/* What `locked` says about a list, dictionary or record. It was made with
 * let, so it can't change: */
#define RV_LOCKED 1
/* Or a `let` took a copy of it, which is used again for the next `let` as
 * long as nothing in it changes. `copied` is when that was. See RvCopies. */
#define RV_COPIED 2

/* A long list of only whole numbers, only decimals or only true/false keeps
 * just the numbers, in half the memory or less, and the garbage collector
 * needn't look through it. `packed` is then the kind of every item
 * (RV_WHOLE, RV_DECIMAL or RV_BOOL), RV_NUMBERS when both kinds of number
 * are in it (dividing often gives both: 5 / 10 is 0.5, and 10 / 10 is 1),
 * and otherwise 0. See rv_item. */
#define RV_NUMBERS 255
typedef union { int64_t i; double d; } RvNumber;
struct RvList {
    int64_t len, cap;
    union {
        RV *any;
        RvNumber *number;
        bool *yes;
    } at;
    uint8_t locked; /* RV_LOCKED or RV_COPIED, or 0 */
    uint8_t packed;
    bool mixed; /* it was packed and got another kind of item: leave it */
    bool own;   /* made by +=, for one variable alone: see rv_add_to */
    uint32_t copied; /* see RV_COPIED */
};

/* A dictionary: keys and their values, kept in the order they were added.
 * `slots` finds a key quickly: each slot holds a position in keys/values
 * plus one, or 0 for an empty slot. A small dictionary has no slots:
 * looking through a few keys is quicker than making and filling them. */
#define RV_SMALL_DICT 8
struct RvDict {
    int64_t len, cap;
    RV *keys, *values;
    int64_t *slots, nslots; /* nslots is a power of two, at least 2 * cap; NULL and 0 up to RV_SMALL_DICT */
    int64_t dead;           /* removed keys still in keys/values, whose value is RV_UNSET (see rv_tidy) */
    int64_t front;          /* how many of those come before every other key */
    int64_t gone;           /* places left behind before keys[0]; slots count them too */
    bool lent;              /* a loop is reading keys: they can only be added to */
    bool own;               /* made by +=, for one variable alone: see rv_add_to */
    uint8_t locked;         /* RV_LOCKED or RV_COPIED, or 0 */
    uint32_t copied;        /* see RV_COPIED */
};

/* What a function that can fail gives back: ok(value) when it worked, or
 * err(message) when it didn't. */
struct RvResult {
    bool ok;
    RV value;
};

/* What kind of value a field holds, from `score: number`. */
typedef enum { RVK_ANY, RVK_NUMBER, RVK_TEXT, RVK_BOOL, RVK_LIST, RVK_DICT, RVK_FUNCTION, RVK_TYPE } RvFieldKindTag;
typedef struct RvFieldKind {
    RvFieldKindTag tag;
    const RvType *type; /* for RVK_TYPE */
    bool or_nothing;    /* it starts as nothing, so it can be that too */
    const char *words;  /* for RVK_TEXT: the only ones it can be, each ended by a zero, or NULL */
    const struct RvFieldKind *of; /* for RVK_LIST in a `type` or a `dict`: what is in it, or NULL */
} RvFieldKind;

/* Every function, written in Rove or built in, is called the same way.
 * `settings` is NULL when the caller didn't pass any (the function then
 * uses its defaults). */
typedef RV (*RvCode)(RvFunc *self, int argc, RV *argv, const RV *settings);

/* Where in the Rove file something happened, for error reports. */
typedef struct {
    int file, line, col, len; /* file is a position in rv_files */
} RvWhere;

/* A `type` written in Rove. */
struct RvType {
    const char *name;
    const char *described; /* "a Player", for messages */
    int nfields;
    const char *const *fields;
    const RvFieldKind *kinds;
    const RvCode *operators; /* what + - * / % call, or NULL: see rv_by_type */
    bool is_dict;            /* made with `dict`: `fields` are keys that a dictionary has */
    const char *defaults;    /* "011" when the second and third field have a default, or NULL */
    RV (*make)(RV *argv, RvWhere w); /* makes one, with the defaults for what isn't given */
};

/* A value made from a type, like Player(name: "Zed"). */
struct RvRecord {
    const RvType *type;
    uint8_t locked; /* RV_LOCKED or RV_COPIED, or 0 */
    uint32_t copied; /* see RV_COPIED */
    RV fields[];
};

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

#define RW(f, l, c, n) ((RvWhere){(f), (l), (c), (n)})
static const RvWhere RV_NOWHERE = {0, 0, 0, 0};

static inline RV rv_nothing(void) { RV v; v.kind = RV_NOTHING; v.as.i = 0; return v; }
static inline RV rv_bool(bool b) { RV v; v.kind = RV_BOOL; v.as.i = 0; v.as.b = b; return v; }
static inline RV rv_whole(int64_t i) { RV v; v.kind = RV_WHOLE; v.as.i = i; return v; }
static inline RV rv_decimal(double d) { RV v; v.kind = RV_DECIMAL; v.as.d = d; return v; }
static inline RV rv_list_value(RvList *l) { RV v; v.kind = RV_LIST; v.as.l = l; return v; }
static inline RV rv_func_value(RvFunc *f) { RV v; v.kind = RV_FUNC; v.as.f = f; return v; }
static inline RV rv_unset(void) { RV v; v.kind = RV_UNSET; v.as.i = 0; return v; }


/* Whether lines of sums on decimals are also written the quick way, with
 * plain C numbers. That takes room, which a board has little of. */
#ifndef RV_QUICK
#ifdef RV_BOARD
#define RV_QUICK 0
#else
#define RV_QUICK 1
#endif
#endif

static inline bool rv_is_number(RV v) { return v.kind == RV_WHOLE || v.kind == RV_DECIMAL; }
static inline double rv_as_double(RV v) { return v.kind == RV_WHOLE ? (double)v.as.i : v.as.d; }

/* One more than the biggest whole number, as a decimal. */
#define RV_PAST_WHOLE 9223372036854775808.0

/* A whole number against a decimal that it turns into, exactly: past 2^53
 * several whole numbers turn into the same decimal. */
static inline int rv_whole_order(int64_t i, double d) {
    if (d >= RV_PAST_WHOLE) return -1;
    return (i > (int64_t)d) - (i < (int64_t)d);
}
static inline bool rv_same_number(int64_t i, double d) { return (double)i == d && rv_whole_order(i, d) == 0; }
/* The same, for where it's nearly always a decimal. */
static inline double rv_mostly_double(RV v) {
    return __builtin_expect(v.kind == RV_DECIMAL, 1) ? v.as.d : (double)v.as.i;
}

/* How likely a check is to be true, and functions to keep out of the way of
 * the short ones that call them. */
#if defined(__GNUC__)
#define RV_LIKELY(x) __builtin_expect(!!(x), 1)
#define RV_RARE __attribute__((noinline, cold))
#define RV_SLOW __attribute__((noinline)) /* out of the way, but not rare */
#else
#define RV_LIKELY(x) (x)
#define RV_RARE
#define RV_SLOW
#endif

/* ---------------------------------------------------------------- memory */

/*
 * Memory is cleaned up automatically by a garbage collector, the design's
 * `memory: auto`.
 *
 * It is a "conservative" mark-and-sweep collector: when enough has been
 * allocated, it looks through the program's stack, its globals, and every
 * object still in use for anything that looks like a pointer into the heap.
 * Whatever no one points to is reused. Because it doesn't need to know
 * where pointers are, the C code the translator writes needs no
 * bookkeeping at all.
 *
 * Objects live in 64 KB pages, each holding objects of one size. Big
 * objects get pages of their own. A page table (a hash map from page
 * address to page) tells whether an address is inside the heap, and a
 * pointer anywhere inside an object keeps that object alive.
 *
 * Text is "atomic": it holds no pointers, so it isn't looked through.
 *
 * With a lot in use, looking through it all takes a while, and the program
 * would stand still for that long. So on Linux a copy of the program can do
 * the looking beside it: see rv_shot_start.
 */
#if defined(__linux__) && UINTPTR_MAX > 0xFFFFFFFF && defined(__GNUC__) && !defined(RV_BOARD) && !defined(RV_WEB) && \
    !defined(RV_LIBRARY) && !defined(__SANITIZE_ADDRESS__) && defined(SYS_clone)
/* Asked for with -DRV_BESIDE (see docs/compiler.md), until it has been used for longer. */
#if defined(RV_BESIDE) || defined(RV_CHECK_SHOTS)
#define RV_SHOTS
#endif
#endif

static void rv_out_of_memory(void);

static void *rv_malloc(size_t size) {
    void *p = malloc(size ? size : 1);
    if (!p) rv_out_of_memory();
    return p;
}

static void *rv_malloc_realloc(void *old, size_t size) {
    void *p = realloc(old, size ? size : 1);
    if (!p) rv_out_of_memory();
    return p;
}

#ifdef RV_BOARD
/* A board has a few hundred kilobytes in all, so pages are small too. */
#define RV_PAGE ((size_t)1 << 12)
static const size_t rv_size_classes[] = {16, 32, 48, 64, 96, 128, 192, 256, 384, 512, 1024, 2048};
#define RV_FIRST_TRIGGER ((size_t)24 << 10)
#define RV_MOST_OUTSIDE ((size_t)24 << 10)
#define RV_FIRST_MAP 64
#define RV_FIRST_MARKS 256
#else
#define RV_PAGE ((size_t)1 << 16)
#ifdef RV_CHECK_SHOTS
/* For tests: the program is always copied, and what the copy found is checked. */
#define RV_SHOT_FROM ((size_t)0)
#define RV_ROOM_FROM ((size_t)0)
#else
#define RV_SHOT_FROM ((size_t)48 << 20) /* bytes in use; with less, stopping is quicker */
#define RV_ROOM_FROM ((size_t)16 << 20) /* bytes in small pages; see rv_page_memory */
#endif
/* Lists and text grow to 64, 128, 256... bytes, and an object has one byte
 * more than was asked for. So there are sizes just above those numbers: a
 * list of 512 numbers takes 4160 bytes instead of 8192. */
static const size_t rv_size_classes[] = {16,  32,   48,   64,   80,   96,   128,  144,  192,   272,   384,  528,
                                         768, 1040, 1536, 2112, 3072, 4160, 5456, 9360, 13104, 21840, 32768};
#ifdef RV_CHECK_SHOTS
#define RV_FIRST_TRIGGER ((size_t)256 << 10)
#else
#define RV_FIRST_TRIGGER ((size_t)8 << 20)
#endif
#define RV_MOST_OUTSIDE ((size_t)256 << 20) /* of garbage outside the heap, before collecting */
#define RV_FIRST_MAP 1024
#define RV_FIRST_MARKS 4096
#endif
#define RV_PAGE_MASK (~(uintptr_t)(RV_PAGE - 1))
#define RV_CLASSES (sizeof rv_size_classes / sizeof rv_size_classes[0])

typedef struct RvPage {
    char *start;
    size_t obj_size; /* for a big object: its whole size */
    int nobj;        /* 0 for a big object */
    uint32_t one_over; /* 2^32 / obj_size, rounded up */
    int cls;
    uint8_t *state; /* for each object, any of the three below */
    struct RvPage *next; /* every page, for sweeping */
#ifdef RV_SHOTS
    uint32_t swept;      /* after which shot: see rv_shot_start */
#endif
} RvPage;

#define RV_USED 1   /* handed out, and not known to be garbage */
#define RV_ATOMIC 2 /* holds no pointers, so it isn't looked through */
#define RV_MARKED 4 /* found by the collection that's going on */
#define RV_NEW 8    /* made while a copy of the program looks for what's in use */

#ifdef RV_SHOTS
static uint8_t rv_new_state = 0; /* RV_NEW, during that time */
static uint32_t rv_shot_number = 0;
static bool rv_shot_sweeping = false;
static size_t rv_small_pages = 0, rv_big_pages = 0;
static void rv_shot_step(void);
static bool rv_shot_needs(int cls);
static void rv_shot_reclaim(size_t bytes);
#else
#define rv_new_state 0
#endif

typedef struct RvFree {
    struct RvFree *next;
} RvFree;

static RvPage *rv_pages = NULL;
/* Pages with nothing in them. They wait here for whichever size needs one
 * next, and a collection doesn't have to go through them. */
static RvPage *rv_empty_pages = NULL;
static RvFree *rv_free_lists[RV_CLASSES];
/* The page each size's last object came from. Pages for small objects are
 * never given back, so these always point at one. */
static RvPage *rv_last_page[RV_CLASSES];
/* For a size up to 1024 bytes, in steps of 16: a size class at or before
 * the one it needs. Filled in by the first page. */
static uint8_t rv_class_for[65];

/* The lowest and highest page ever used. Most words the collector looks at
 * are small numbers, and one comparison is enough to pass over those. */
static uintptr_t rv_heap_low = UINTPTR_MAX, rv_heap_high = 0;

static inline void rv_heap_reaches(uintptr_t k) {
    if (k < rv_heap_low) rv_heap_low = k;
    if (k > rv_heap_high) rv_heap_high = k;
}

#if UINTPTR_MAX > 0xFFFFFFFF && !defined(RV_BOARD)
/* Page address -> page. The collector asks this for every pointer it sees,
 * so it's two plain steps: the first 16 bits of the address say which part
 * of the map, and the next 16 which page in it. A part is for 4 GB, and the
 * system only gives the pieces of it that are used, so nearly every program
 * needs one or two parts and a few KB of each. */
#define RV_MAP_PART ((size_t)1 << 16)
static RvPage **rv_page_map[RV_MAP_PART];

static void rv_map_put(uintptr_t k, RvPage *v) {
    if (k >> 48) rv_out_of_memory(); /* no system gives such an address without being asked to */
    rv_heap_reaches(k);
    RvPage ***part = &rv_page_map[k >> 32];
    if (!*part) *part = calloc(RV_MAP_PART, sizeof(RvPage *));
    if (!*part) rv_out_of_memory();
    (*part)[k >> 16 & (RV_MAP_PART - 1)] = v;
}

/* Only for an address from rv_heap_low to the end of rv_heap_high's page. */
static inline RvPage *rv_map_get(uintptr_t k) {
    RvPage **part = rv_page_map[k >> 32];
    return part ? part[k >> 16 & (RV_MAP_PART - 1)] : NULL;
}

static void rv_map_remove(uintptr_t k) { rv_page_map[k >> 32][k >> 16 & (RV_MAP_PART - 1)] = NULL; }
#else
/* Page address -> page, open addressing. */
static uintptr_t *rv_map_keys = NULL;
static RvPage **rv_map_vals = NULL;
static size_t rv_map_cap = 0, rv_map_count = 0;

static size_t rv_hash(uintptr_t k) { return (size_t)((k / RV_PAGE) * 0x9E3779B97F4A7C15ULL); }

static void rv_map_put(uintptr_t k, RvPage *v);

static void rv_map_grow(void) {
    uintptr_t *keys = rv_map_keys;
    RvPage **vals = rv_map_vals;
    size_t cap = rv_map_cap;
    rv_map_cap = cap ? cap * 2 : RV_FIRST_MAP;
    rv_map_keys = calloc(rv_map_cap, sizeof(uintptr_t));
    rv_map_vals = calloc(rv_map_cap, sizeof(RvPage *));
    if (!rv_map_keys || !rv_map_vals) rv_out_of_memory();
    rv_map_count = 0;
    for (size_t i = 0; i < cap; i++)
        if (keys[i] && vals[i]) rv_map_put(keys[i], vals[i]);
    free(keys);
    free(vals);
}

static void rv_map_put(uintptr_t k, RvPage *v) {
    rv_heap_reaches(k);
    if ((rv_map_count + 1) * 2 > rv_map_cap) rv_map_grow();
    size_t i = rv_hash(k) & (rv_map_cap - 1);
    while (rv_map_keys[i] && rv_map_keys[i] != k) i = (i + 1) & (rv_map_cap - 1);
    if (!rv_map_keys[i]) rv_map_count++;
    rv_map_keys[i] = k;
    rv_map_vals[i] = v;
}

static RvPage *rv_map_get(uintptr_t k) {
    if (!rv_map_cap) return NULL;
    size_t i = rv_hash(k) & (rv_map_cap - 1);
    while (rv_map_keys[i]) {
        if (rv_map_keys[i] == k) return rv_map_vals[i];
        i = (i + 1) & (rv_map_cap - 1);
    }
    return NULL;
}

/* Removed pages keep their key with a NULL value, so lookups still probe
 * past them. */
static void rv_map_remove(uintptr_t k) {
    if (!rv_map_cap) return;
    size_t i = rv_hash(k) & (rv_map_cap - 1);
    while (rv_map_keys[i]) {
        if (rv_map_keys[i] == k) {
            rv_map_vals[i] = NULL;
            return;
        }
        i = (i + 1) & (rv_map_cap - 1);
    }
}
#endif

/* What the collector looks through for pointers, besides the heap. */
typedef struct {
    void *start;
    size_t bytes;
} RvRoot;
static RvRoot *rv_roots = NULL;
static size_t rv_root_count = 0, rv_root_cap = 0;
static char *rv_stack_top = NULL;

static void rv_add_root(void *start, size_t bytes) {
    if (rv_root_count == rv_root_cap) {
        rv_root_cap = rv_root_cap ? rv_root_cap * 2 : 64;
        rv_roots = rv_malloc_realloc(rv_roots, rv_root_cap * sizeof(RvRoot));
    }
    rv_roots[rv_root_count].start = start;
    rv_roots[rv_root_count].bytes = bytes;
    rv_root_count++;
}

static size_t rv_heap_live = 0;     /* bytes in use after the last collection */
static size_t rv_heap_since = 0;    /* bytes handed out since then */
static size_t rv_heap_trigger = RV_FIRST_TRIGGER;
static size_t rv_heap_hurry = 0;    /* how much of rv_heap_since is only there to collect sooner */

static void *rv_page_memory(size_t bytes, bool stays) {
    void *p = NULL;
    (void)stays;
#ifdef RV_SHOTS
    /* A program with a lot in use is copied again and again, and with 2 MB
     * at a time that takes a tenth of the time. Small pages are never given
     * back (`stays`), so many of them can share what the system gave. */
    static char *room = NULL;
    static size_t left = 0;
    if (stays && rv_small_pages * RV_PAGE >= RV_ROOM_FROM) {
        if (!left) {
            size_t part = (size_t)32 << 20, huge_page = (size_t)2 << 20;
            char *got = mmap(NULL, part + huge_page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (got == MAP_FAILED) rv_out_of_memory();
            room = (char *)(((uintptr_t)got + huge_page - 1) & ~(uintptr_t)(huge_page - 1));
            left = part;
#ifdef MADV_HUGEPAGE
            madvise(room, part, MADV_HUGEPAGE);
#endif
        }
        p = room;
        room += RV_PAGE;
        left -= RV_PAGE;
        return p;
    }
#endif
#ifdef RV_BOARD
    p = aligned_alloc(RV_PAGE, bytes);
    if (!p) rv_out_of_memory();
#else
    /* Getting memory 4 KB at a time is most of the cost of a very long
     * list, so Linux is asked for it 2 MB at a time. */
    size_t huge = (size_t)2 << 20;
    if (posix_memalign(&p, bytes >= 2 * huge ? huge : RV_PAGE, bytes) != 0 || !p) rv_out_of_memory();
#ifdef MADV_HUGEPAGE
    if (bytes >= 2 * huge) madvise(p, bytes & ~(huge - 1), MADV_HUGEPAGE);
#endif
#endif
    return p;
}

/* Big objects (bigger than the biggest size class) get memory of their own. When one is no
 * longer used, its memory waits here for the next big object of the same
 * size instead of going back to the system: a program that builds one
 * long text a piece at a time makes thousands of these, and asking the
 * system each time was most of its run time. */
#define RV_SPARE_MAX 8
static struct {
    char *start;
    size_t bytes;
} rv_spare[RV_SPARE_MAX];
static int rv_spare_count = 0;

static char *rv_big_memory(size_t bytes) {
    for (int i = 0; i < rv_spare_count; i++) {
        if (rv_spare[i].bytes == bytes) {
            char *p = rv_spare[i].start;
            rv_spare[i] = rv_spare[--rv_spare_count];
            return p;
        }
    }
    return rv_page_memory(bytes, false);
}

#ifdef _WIN32
#define rv_page_free(p) _aligned_free(p)
#else
#define rv_page_free(p) free(p)
#endif
static void rv_big_memory_done(char *start, size_t bytes) {
#ifdef RV_BOARD
    /* A board has too little memory to keep any waiting. */
    (void)bytes;
    free(start);
    return;
#endif
    if (rv_spare_count == RV_SPARE_MAX) {
        /* Full: let the oldest one go. */
        rv_page_free(rv_spare[0].start);
        memmove(rv_spare, rv_spare + 1, sizeof rv_spare[0] * (RV_SPARE_MAX - 1));
        rv_spare_count--;
    }
    rv_spare[rv_spare_count].start = start;
    rv_spare[rv_spare_count].bytes = bytes;
    rv_spare_count++;
}

static RvPage *rv_new_page(int cls) {
    if (!rv_class_for[64])
        for (int step = 0, c = 0; step <= 64; step++) {
            while (rv_size_classes[c] < (size_t)step * 16) c++;
            rv_class_for[step] = (uint8_t)c;
        }
    RvPage *page = rv_empty_pages;
    if (page) {
        rv_empty_pages = page->next;
    } else {
        page = rv_malloc(sizeof(RvPage));
        page->start = rv_page_memory(RV_PAGE, true);
        page->cls = -1;
        page->state = NULL;
        rv_map_put((uintptr_t)page->start, page);
#ifdef RV_SHOTS
        rv_small_pages++;
#endif
    }
#ifdef RV_SHOTS
    page->swept = rv_shot_number;
#endif
    if (page->cls != cls) {
        free(page->state);
        page->obj_size = rv_size_classes[cls];
        page->nobj = (int)(RV_PAGE / page->obj_size);
        page->one_over = (uint32_t)(((UINT64_C(1) << 32) + page->obj_size - 1) / page->obj_size);
        page->cls = cls;
        page->state = calloc((size_t)page->nobj, 1);
        if (!page->state) rv_out_of_memory();
    }
    page->next = rv_pages;
    rv_pages = page;
    /* Thread the new objects onto the free list, lowest address first. */
    for (int i = page->nobj - 1; i >= 0; i--) {
        RvFree *f = (RvFree *)(page->start + (size_t)i * page->obj_size);
        f->next = rv_free_lists[cls];
        rv_free_lists[cls] = f;
    }
    return page;
}

/* Which object on its page an address is in: the position divided by the
 * size, as a multiplication, which is much quicker. It's exact for every
 * position on a page, not only where an object starts, because no size is
 * near 65,536: see one_over. */
static inline uint32_t rv_index_of(const RvPage *page, uintptr_t p) {
    return (uint32_t)(((uint64_t)(p - (uintptr_t)page->start) * page->one_over) >> 32);
}

/* The object an address points into, or NULL. The address has to be on one
 * of the heap's pages or between them. */
static inline char *rv_object_of(uintptr_t p, RvPage **page_out, uint32_t *index_out) {
    RvPage *page = rv_map_get(p & RV_PAGE_MASK);
    if (!page) return NULL;
    *page_out = page;
    if (page->nobj == 0) {
        *index_out = 0;
        return p < (uintptr_t)page->start + page->obj_size ? page->start : NULL;
    }
    uint32_t index = *index_out = rv_index_of(page, p);
    if (index >= (uint32_t)page->nobj || !(page->state[index] & RV_USED)) return NULL;
    return page->start + index * page->obj_size;
}

static void rv_collect(void);

/* zero: whether to fill the object with zeros. Every object that can hold
 * pointers is zeroed, so the collector never follows old bytes; text fills
 * all its bytes itself, so it skips this. */
static __attribute__((noinline)) void *rv_gc_alloc_slow(size_t size, bool atomic, bool zero) {
#ifdef RV_SHOTS
    rv_shot_step();
#endif
    if (rv_heap_since > rv_heap_trigger) rv_collect();
    if (size > rv_size_classes[RV_CLASSES - 1]) {
        size_t bytes = (size + RV_PAGE - 1) & ~(RV_PAGE - 1);
#ifdef RV_SHOTS
        rv_big_pages++;
        if (rv_shot_sweeping) rv_shot_reclaim(bytes);
#endif
        RvPage *page = rv_malloc(sizeof(RvPage));
        page->start = rv_big_memory(bytes);
        page->obj_size = bytes;
        page->nobj = 0;
        page->cls = -1;
        page->state = rv_malloc(1);
        page->state[0] = (atomic ? RV_USED | RV_ATOMIC : RV_USED) | rv_new_state;
#ifdef RV_SHOTS
        page->swept = rv_shot_number;
#endif
        page->next = rv_pages;
        rv_pages = page;
        for (size_t off = 0; off < bytes; off += RV_PAGE) rv_map_put((uintptr_t)page->start + off, page);
        rv_heap_since += bytes;
        if (zero) memset(page->start, 0, bytes);
        return page->start;
    }
    int cls = size <= 1024 ? rv_class_for[(size + 15) >> 4] : 0;
    while (rv_size_classes[cls] < size) cls++;
#ifdef RV_SHOTS
    if (!rv_free_lists[cls] && !(rv_shot_sweeping && rv_shot_needs(cls))) rv_new_page(cls);
#else
    if (!rv_free_lists[cls]) rv_new_page(cls);
#endif
    RvFree *f = rv_free_lists[cls];
    rv_free_lists[cls] = f->next;
    /* Objects of one size mostly come from the same page as the last one. */
    RvPage *page = rv_last_page[cls];
    if (!page || (uintptr_t)page->start != ((uintptr_t)f & RV_PAGE_MASK))
        rv_last_page[cls] = page = rv_map_get((uintptr_t)f & RV_PAGE_MASK);
    page->state[rv_index_of(page, (uintptr_t)f)] = (atomic ? RV_USED | RV_ATOMIC : RV_USED) | rv_new_state;
    rv_heap_since += page->obj_size;
    if (zero) memset(f, 0, page->obj_size);
    return f;
}

/* Nearly every object: there's one free, on the same page as the last one. */
static void *rv_gc_alloc_zero(size_t size, bool atomic, bool zero) {
    size += 1; /* so a pointer just past the end still counts as inside */
    if (size > 1024 || rv_heap_since > rv_heap_trigger) return rv_gc_alloc_slow(size, atomic, zero);
    int cls = rv_class_for[(size + 15) >> 4];
    RvFree *f = rv_free_lists[cls];
    RvPage *page = rv_last_page[cls];
    if (!f || !page || (uintptr_t)page->start != ((uintptr_t)f & RV_PAGE_MASK)) return rv_gc_alloc_slow(size, atomic, zero);
    rv_free_lists[cls] = f->next;
    page->state[rv_index_of(page, (uintptr_t)f)] = (atomic ? RV_USED | RV_ATOMIC : RV_USED) | rv_new_state;
    rv_heap_since += page->obj_size;
    if (zero) memset(f, 0, page->obj_size);
    return f;
}

static void *rv_gc_alloc(size_t size, bool atomic) { return rv_gc_alloc_zero(size, atomic, true); }
static void *rv_alloc(size_t size) { return rv_gc_alloc(size, false); }
static void *rv_alloc_atomic(size_t size) { return rv_gc_alloc(size, true); }

static size_t rv_size_of(void *p) {
    RvPage *page;
    uint32_t index;
    if (!rv_object_of((uintptr_t)p, &page, &index)) return 0;
    return page->obj_size - 1;
}

static void *rv_realloc(void *old, size_t size) {
    if (!old) return rv_alloc(size);
    /* Copy the old bytes, and fill only the rest with zeros. */
    size_t have = rv_size_of(old);
    if (have > size) have = size;
    char *p = rv_gc_alloc_zero(size, false, false);
    memcpy(p, old, have);
    memset(p + have, 0, rv_size_of(p) + 1 - have);
    return p;
}

/* Hand back an object we know nobody else points to. */
static void rv_free(void *p) {
    RvPage *page;
    uint32_t index;
    char *obj = p ? rv_object_of((uintptr_t)p, &page, &index) : NULL;
    if (!obj || obj != p || page->nobj == 0) return; /* big objects wait for the collector */
    page->state[index] = 0;
#ifdef RV_SHOTS
    if (rv_shot_sweeping && page->swept != rv_shot_number) return; /* its page is still to be swept */
#endif
    RvFree *f = (RvFree *)obj;
    f->next = rv_free_lists[page->cls];
    rv_free_lists[page->cls] = f;
}

/* --- the collector --- */

static uintptr_t *rv_mark_stack = NULL;
static size_t rv_mark_count = 0, rv_mark_cap = 0;

static inline void rv_mark_word(uintptr_t p) {
    if (p < rv_heap_low || p - rv_heap_low > rv_heap_high - rv_heap_low + (RV_PAGE - 1)) return;
    RvPage *page;
    uint32_t index;
    char *obj = rv_object_of(p, &page, &index);
    if (!obj || page->state[index] & RV_MARKED) return;
    page->state[index] |= RV_MARKED;
    if (page->state[index] & RV_ATOMIC) return;
    if (rv_mark_count == rv_mark_cap) {
        rv_mark_cap = rv_mark_cap ? rv_mark_cap * 2 : RV_FIRST_MARKS;
        rv_mark_stack = rv_malloc_realloc(rv_mark_stack, rv_mark_cap * sizeof(uintptr_t));
    }
    rv_mark_stack[rv_mark_count++] = (uintptr_t)obj;
}

/* The collector reads every word of the stack, including bytes no C
 * variable owns. That's on purpose, so a memory checker (AddressSanitizer,
 * which `tests/memory_check.sh` builds programs with) is told not to watch
 * these reads. */
#if defined(__SANITIZE_ADDRESS__)
#define RV_SCANS_ANYWHERE __attribute__((no_sanitize_address))
#elif defined(__has_feature)
#if __has_feature(address_sanitizer)
#define RV_SCANS_ANYWHERE __attribute__((no_sanitize_address))
#endif
#endif
#ifndef RV_SCANS_ANYWHERE
#define RV_SCANS_ANYWHERE
#else
/* The checker can also move local variables off the stack, to catch their
 * use after a function returns; the collector would then miss them and
 * hand back memory still in use. Keep them on the stack. */
const char *__asan_default_options(void) { return "detect_stack_use_after_return=0"; }
#endif

static RV_SCANS_ANYWHERE void rv_mark_range(const void *start, const void *end) {
    uintptr_t from = ((uintptr_t)start + sizeof(void *) - 1) & ~(uintptr_t)(sizeof(void *) - 1);
    for (uintptr_t p = from; p + sizeof(void *) <= (uintptr_t)end; p += sizeof(void *))
        rv_mark_word(*(const uintptr_t *)p);
}

/* Most of the time goes into waiting for memory. So a few objects wait in
 * line, and each is asked for when it joins: by its turn it's there. */
#define RV_MARK_LINE 8
static void rv_mark_everything(void) {
    uintptr_t line[RV_MARK_LINE] = {0};
    size_t waiting = 0;
    for (size_t turn = 0; rv_mark_count || waiting; turn = (turn + 1) % RV_MARK_LINE) {
        uintptr_t obj = line[turn];
        line[turn] = 0;
        if (rv_mark_count) {
            line[turn] = rv_mark_stack[--rv_mark_count];
            __builtin_prefetch((void *)line[turn]);
            __builtin_prefetch((char *)line[turn] + 64); /* most take 64 bytes or a little more */
            waiting++;
        }
        if (!obj) continue;
        waiting--;
        rv_mark_range((void *)obj, (char *)obj + rv_map_get(obj & RV_PAGE_MASK)->obj_size);
    }
}

/* Memory outside the heap that values keep in use: a C library's arrays
 * or pictures, held by a pointer that Rove frees. The collector can't see
 * how big those are, so C code that Rove calls can say so with
 * rove_memory(bytes) when it takes some, and rove_memory(-bytes) when it
 * gives it back. Garbage is then collected in time. */
static int64_t rv_outside = 0;
static size_t rv_outside_since = 0; /* taken since the last collection */
static size_t rv_outside_trigger = RV_FIRST_TRIGGER;
static inline void rove_memory(int64_t bytes) {
    rv_outside += bytes;
    if (bytes <= 0) return;
    rv_outside_since += (size_t)bytes;
    /* C code may be in the middle of something, so the next time Rove makes
     * a value is when it collects. */
    if (rv_outside_since > rv_outside_trigger && rv_heap_since <= rv_heap_trigger) {
        rv_heap_hurry += rv_heap_trigger + 1 - rv_heap_since;
        rv_heap_since = rv_heap_trigger + 1;
    }
}

/* A pointer that C code made and Rove frees, once nothing holds it. */
struct RvOwned {
    void *p; /* NULL once it's freed */
    void (*free_it)(void *);
};
/* Every one there is. This isn't looked through, so being listed here
 * doesn't keep a pointer in use. */
static RvOwned **rv_owned_all = NULL;
static size_t rv_owned_count = 0, rv_owned_cap = 0;

static RvOwned *rv_own(void *p, void (*free_it)(void *)) {
    RvOwned *own = rv_alloc_atomic(sizeof(RvOwned));
    own->p = p;
    own->free_it = free_it;
    if (rv_owned_count == rv_owned_cap) {
        rv_owned_cap = rv_owned_cap ? rv_owned_cap * 2 : 64;
        rv_owned_all = rv_malloc_realloc(rv_owned_all, rv_owned_cap * sizeof(RvOwned *));
    }
    rv_owned_all[rv_owned_count++] = own;
    return own;
}

/* After marking: free every pointer nothing holds. The C function that
 * does it must not call back into Rove, and has no way to. */
static void rv_free_owned(void) {
    size_t kept = 0;
    for (size_t i = 0; i < rv_owned_count; i++) {
        RvOwned *own = rv_owned_all[i];
        RvPage *page;
        uint32_t index;
        rv_object_of((uintptr_t)own, &page, &index);
        if (page->state[index] & RV_MARKED) rv_owned_all[kept++] = own;
        else if (own->p) own->free_it(own->p);
    }
    rv_owned_count = kept;
}

static bool rv_any_marked(const RvPage *page) {
    uint8_t any = 0;
    for (int i = 0; i < page->nobj; i++) any |= page->state[i];
    return any & RV_MARKED;
}

/* When to look again, now that this much is in use. */
static void rv_next_collection(size_t live) {
    rv_heap_live = live;
    rv_heap_since = rv_heap_hurry = 0;
    rv_heap_trigger = live > RV_FIRST_TRIGGER ? live : RV_FIRST_TRIGGER;
    /* Memory outside isn't looked through; what a collection costs is
     * looking through the heap. So the bigger the heap, the more garbage
     * there may be outside before it's worth it. */
    size_t outside = live * 16 + (size_t)(rv_outside > 0 ? rv_outside / 2 : 0);
    rv_outside_trigger = RV_FIRST_TRIGGER + (outside < RV_MOST_OUTSIDE ? outside : RV_MOST_OUTSIDE);
    rv_outside_since = 0;
}

static void rv_sweep(void) {
    size_t live = 0;
    for (int c = 0; c < (int)RV_CLASSES; c++) rv_free_lists[c] = NULL;
    RvPage **link = &rv_pages;
    while (*link) {
        RvPage *page = *link;
        if (page->nobj == 0) {
            if (!(page->state[0] & RV_MARKED)) {
                for (size_t off = 0; off < page->obj_size; off += RV_PAGE)
                    rv_map_remove((uintptr_t)page->start + off);
                *link = page->next;
                rv_big_memory_done(page->start, page->obj_size);
#ifdef RV_SHOTS
                rv_big_pages--;
#endif
                free(page->state);
                free(page);
                continue;
            }
            page->state[0] &= ~(RV_MARKED | RV_NEW);
            live += page->obj_size;
        } else if (!rv_any_marked(page)) {
            memset(page->state, 0, (size_t)page->nobj);
            *link = page->next;
            page->next = rv_empty_pages;
            rv_empty_pages = page;
            continue;
        } else {
            for (int i = page->nobj - 1; i >= 0; i--) {
                if (page->state[i] & RV_MARKED) {
                    page->state[i] &= ~(RV_MARKED | RV_NEW);
                    live += page->obj_size;
                } else {
                    page->state[i] = 0;
                    RvFree *f = (RvFree *)(page->start + (size_t)i * page->obj_size);
                    f->next = rv_free_lists[page->cls];
                    rv_free_lists[page->cls] = f;
                }
            }
        }
        link = &page->next;
    }
    rv_next_collection(live);
}

#if defined(RV_BOARD) && defined(__XTENSA__)
/* An ESP32's Xtensa CPU keeps callers' values in a ring of registers, not
 * yet on the stack; this pushes them there, so the collector sees them. */
extern void xthal_window_spill(void);
#endif

/* ------------------------------------------------- copies made for let */

/* What was copied, and into what. A list inside another is copied once,
 * even when a list holds itself.
 *
 * `let checked = file.checked` takes a copy, so that nothing can change it.
 * A loop often does that again and again, so the copies are remembered in
 * rv_let_copies: until something they were made of changes, the next `let`
 * gets the same one. What was copied is marked with RV_COPIED for that, and
 * rv_may_change is asked before anything changes. A collection forgets the
 * copies too, so remembering them keeps nothing in use. */
typedef struct {
    void *from, *to;
    uint32_t when; /* a slot is in use when this is `now` */
} RvCopy;
typedef struct {
    RvCopy *slots;
    size_t cap, used; /* cap is a power of two */
    size_t most;      /* what the biggest value copied into it took */
    uint32_t now;
} RvCopies;

static RvCopies rv_let_copies = {NULL, 0, 0, 0, 1};
static RvCopies rv_var_copies = {NULL, 0, 0, 0, 1};
static RvCopies *rv_copying = NULL; /* being filled right now */

/* Most copies are never asked for again, so only so many are remembered: a
 * small table is quicker to look in. One big value gets the room it needs. */
#ifdef RV_BOARD
#define RV_MOST_COPIES ((size_t)16)
#else
#define RV_MOST_COPIES ((size_t)1024)
#endif

static void rv_copies_forget(RvCopies *copies) {
    copies->used = copies->most = 0;
    if (copies->cap > RV_MOST_COPIES * 4 || copies->now == UINT32_MAX) {
        free(copies->slots);
        copies->slots = NULL;
        copies->cap = 0;
    }
    copies->now = copies->now == UINT32_MAX ? 1 : copies->now + 1;
}

/* May this change? Not when it's locked. When a let has a copy of it, the
 * next one needs a new copy. */
static inline bool rv_may_change(uint8_t *locked, uint32_t copied) {
    if (RV_LIKELY(!*locked)) return true;
    if (*locked == RV_LOCKED) return false;
    if (copied == rv_let_copies.now) rv_copies_forget(&rv_let_copies);
    *locked = 0;
    return true;
}

/* Where to start looking for `old`. Values made one after another are the
 * same distance apart, so they're spread out: side by side they'd all be
 * in each other's way. */
static inline size_t rv_copies_start(const void *old, size_t cap) {
    uint32_t mixed = (uint32_t)((uintptr_t)old >> 4) * UINT32_C(2654435761);
    return (mixed ^ mixed >> 15) & (cap - 1);
}

/* Where `old` is in the table, or the free slot where it can go. */
static size_t rv_copies_find(RvCopies *copies, void *old) {
    if (copies->used * 2 >= copies->cap) {
        RvCopies bigger = {NULL, copies->cap ? copies->cap * 2 : 32, copies->used, copies->most, copies->now};
        bigger.slots = rv_malloc_realloc(NULL, bigger.cap * sizeof(RvCopy));
        memset(bigger.slots, 0, bigger.cap * sizeof(RvCopy));
        for (size_t i = 0; i < copies->cap; i++) {
            if (copies->slots[i].when != copies->now) continue;
            size_t h = rv_copies_start(copies->slots[i].from, bigger.cap);
            while (bigger.slots[h].when == bigger.now) h = (h + 1) & (bigger.cap - 1);
            bigger.slots[h] = copies->slots[i];
        }
        free(copies->slots);
        *copies = bigger;
    }
    size_t h = rv_copies_start(old, copies->cap);
    while (copies->slots[h].when == copies->now && copies->slots[h].from != old) h = (h + 1) & (copies->cap - 1);
    return h;
}

static void rv_copies_add(RvCopies *copies, size_t h, void *from, void *to) {
    copies->slots[h] = (RvCopy){from, to, copies->now};
    copies->used++;
}

/* A collection in the middle of a copy keeps what's been copied so far. */
static void rv_mark_copies(void) {
    if (!rv_copying) {
        rv_copies_forget(&rv_let_copies);
        rv_copies_forget(&rv_var_copies);
        return;
    }
    if (rv_copying != &rv_let_copies) rv_copies_forget(&rv_let_copies);
    for (size_t i = 0; i < rv_copying->cap; i++)
        if (rv_copying->slots[i].when == rv_copying->now) {
            rv_mark_word((uintptr_t)rv_copying->slots[i].from);
            rv_mark_word((uintptr_t)rv_copying->slots[i].to);
        }
}

/* ---- Tasks: what the collector has to know ----
 *
 * `spawn fetch(url)` runs a call as a task, and `await` waits for what it
 * gives back. Each task has a thread of its own, but only one thread at a
 * time runs Rove code: the one that has the turn. It hands the turn on only
 * where it waits for something (a website, a program, time.sleep, another
 * task), so two tasks can never change a list at the same moment, and
 * everything else in this file can go on as if there were one thread. */
#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
#define RV_TASKS
#endif

struct RvTask {
    RV f, value;
    bool done;      /* it gave something back, stopped or was cancelled */
    bool stopped;   /* and `message` says why */
    bool cancelled;
    RvTask *by;     /* the task that started it, or NULL for the program */
    bool ending;    /* it was cancelled, and counts in rv_tasks_ending */
    bool looked;    /* something waited for it, so it's that one's to handle */
    int64_t number; /* counts up: later ones were started later */
    const char *message, *fix;
    RvWhere where, from; /* of the stop, and of the spawn */
    struct RvRunner *runner;
};

/* What runs Rove code: the program itself, or a task. */
typedef struct RvRunner {
    RvTask *task;               /* NULL for the program */
#ifdef RV_TASKS
    pthread_t thread;           /* of a task */
    bool outside;               /* it waits in rv_wait_time or rv_wait_poll, and rv_task_cancel may wake it */
#endif
    RvTask **started;           /* the tasks it started that need looking after */
    size_t started_count, started_cap;
    struct RvRunner *next;      /* of all of them */
#ifdef RV_TASKS
    struct RvRunner *after;     /* in line for the turn */
    pthread_cond_t my_turn;
    bool waiting;               /* for a task: waiting_for, or any if NULL */
    RvTask *waiting_for;
    char *stack_top, *stack_bottom; /* while it hasn't got the turn */
    jmp_buf registers;
    void *frame;                /* one register that setjmp may hide */
    /* What these were when it handed the turn on. */
    int depth, library_depth, set_aside_count;
    RvWhere *library_calls;
    int library_cap;
    int *set_aside;
    int set_aside_cap;
    struct RvSection **section_stack;
    size_t section_depth, section_cap;
    struct RvAttempt *attempts;
    struct RvLines *open_lines;
    RvWhere called_from;
    bool in_test;
#endif
} RvRunner;

#ifdef RV_TASKS
/* All zeros would do on Linux, but on macOS waiting on that fails at once. */
static RvRunner rv_program_runner = {.my_turn = PTHREAD_COND_INITIALIZER};
#else
static RvRunner rv_program_runner;
#endif
static RvRunner *rv_runner = &rv_program_runner;  /* the one with the turn */
static RvRunner *rv_runners = &rv_program_runner; /* all of them */
static int64_t rv_task_number = 0;
static int rv_tasks_alive = 0; /* threads besides the program's own */

static void rv_tasks_cancel(int64_t mark);
static void rv_tasks_end(int64_t mark);
/* Tasks started from here on have a higher number than this. */
static inline int64_t rv_task_mark(void) { return rv_task_number; }

static void rv_mark_runners(void) {
    for (RvRunner *r = rv_runners; r; r = r->next) {
        rv_mark_word((uintptr_t)r->task);
        for (size_t i = 0; i < r->started_count; i++) rv_mark_word((uintptr_t)r->started[i]);
#ifdef RV_TASKS
        if (r == rv_runner) continue; /* its stack is looked through as always */
        rv_mark_word((uintptr_t)r->frame);
        rv_mark_range(&r->registers, &r->registers + 1);
        if (r->stack_bottom) rv_mark_range(r->stack_bottom, r->stack_top);
#endif
    }
}

static void rv_forget_counted(void);

/* setjmp scrambles one register of an x86-64 processor, and a value can be
 * in that one alone. */
static inline void *rv_hidden_register(void) {
    void *held = NULL;
#if defined(__x86_64__) && defined(__GNUC__)
    __asm__ volatile("movq %%rbp, %0" : "=r"(held));
#endif
    return held;
}

/* Mark everything in use, starting from the stack at `bottom`. */
static void rv_mark_all(char *bottom) {
    if (bottom && rv_stack_top) rv_mark_range(bottom, rv_stack_top);
    /* In a browser, WebAssembly keeps its own stack where the collector
     * can't look, so it only runs when no Rove code is running at all (see
     * rv_web_idle), and the roots are everything there is. */
    for (size_t i = 0; i < rv_root_count; i++)
        rv_mark_range(rv_roots[i].start, (char *)rv_roots[i].start + rv_roots[i].bytes);
    rv_mark_copies();
    rv_mark_runners();
    rv_mark_everything();
}

#ifdef RV_SHOTS
/* ---- Looking without stopping ----
 *
 * A "shot" is a copy of the whole program, made with clone() as fork() does
 * it: the system copies only what either of the two changes afterwards, so
 * it takes a millisecond or a few. The copy finds what was in use at that
 * moment, as above, writes it where both can read it, and ends. The program
 * runs on beside it.
 *
 * What nothing held at that moment, nothing can get hold of later. So when
 * the copy is done, all it didn't find is garbage, apart from what was made
 * in the meantime: that is marked RV_NEW, and kept until next time.
 *
 * The pages aren't swept at once either, but a few at a time, as the
 * program makes values. Until a page's turn comes, `swept` isn't
 * rv_shot_number. */
typedef struct {
    int done;
    size_t live;
} RvShot;

#ifdef RV_CHECK_SHOTS
static char *rv_shot_bottom;
static RvRunner *rv_shot_runner;
#endif
static RvShot *rv_shot = NULL; /* and then a byte for every object in rv_shot_pages, and for every RvOwned */
static size_t rv_shot_bytes = 0;
static RvPage *rv_shot_pages = NULL; /* rv_pages as it was; new pages go before it */
static size_t rv_shot_owned = 0;
static size_t rv_shot_since = 0; /* rv_heap_since as it was */
static pid_t rv_shot_by = 0;     /* the copy; 0 once it has ended */
static bool rv_shot_going = false;
/* Where the sweeping is. */
static RvPage **rv_shot_link = NULL;
static uint8_t *rv_shot_found = NULL; /* for *rv_shot_link, if rv_shot_reached */
static bool rv_shot_reached = false;  /* rv_shot_pages, the first page the copy knew */

static uint8_t *rv_shot_marks(void) { return (uint8_t *)(rv_shot + 1); }

/* What the copy does. It must not use malloc: a thread that isn't here any
 * more may have been in the middle of it. */
static void rv_shot_look(char *bottom, bool main_thread, size_t most) {
    /* It ends with the program. (With a task's thread it would be too soon.) */
    if (main_thread) prctl(PR_SET_PDEATHSIG, SIGKILL);
    /* Or a connection the program closes would stay open until this ends. */
#ifdef SYS_close_range
    if (syscall(SYS_close_range, 0u, ~0u, 0u) != 0)
#endif
        for (int fd = 0; fd < 4096; fd++) close(fd);
    rv_mark_cap = most + 1;
    rv_mark_stack = mmap(NULL, rv_mark_cap * sizeof(uintptr_t), PROT_READ | PROT_WRITE,
                         MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (rv_mark_stack == MAP_FAILED) return;
    rv_mark_all(bottom);
    size_t live = 0;
    uint8_t *out = rv_shot_marks();
    for (RvPage *page = rv_pages; page; page = page->next) {
        int n = page->nobj ? page->nobj : 1;
        for (int i = 0; i < n; i++) {
            bool found = page->state[i] & RV_MARKED;
            out[i] = found;
            live += found ? page->obj_size : 0;
        }
        out += n;
    }
    for (size_t i = 0; i < rv_owned_count; i++) {
        RvPage *page;
        uint32_t index;
        rv_object_of((uintptr_t)rv_owned_all[i], &page, &index);
        *out++ = (page->state[index] & RV_MARKED) != 0;
    }
    rv_shot->live = live;
    __atomic_store_n(&rv_shot->done, 1, __ATOMIC_RELEASE);
}

static void rv_shot_over(void) {
    if (rv_shot) munmap(rv_shot, rv_shot_bytes);
    rv_shot = NULL;
}

/* Has the copy ended? `wait`: until it has. */
static bool rv_shot_ended(bool wait) {
    if (!rv_shot_by) return true;
    pid_t got;
    do got = waitpid(rv_shot_by, NULL, __WALL | (wait ? 0 : WNOHANG));
    while (got < 0 && errno == EINTR);
    if (got == 0) return false;
    rv_shot_by = 0;
    return true;
}

static __attribute__((noinline)) void rv_shot_start(void) {
    /* A small page holds at most 4096 objects. */
    size_t most = rv_small_pages * (RV_PAGE / rv_size_classes[0]) + rv_big_pages;
    rv_shot_bytes = sizeof(RvShot) + most + rv_owned_count;
    rv_shot = mmap(NULL, rv_shot_bytes, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (rv_shot == MAP_FAILED) {
        rv_shot = NULL;
        return;
    }
    /* A copy that a let remembers may be garbage by the time it's asked for.
     * (The program's copy finds nothing left to forget, which takes free.) */
    if (!rv_copying) {
        rv_copies_forget(&rv_let_copies);
        rv_copies_forget(&rv_var_copies);
    } else if (rv_copying != &rv_let_copies) rv_copies_forget(&rv_let_copies);
#ifdef RV_CHECK_SHOTS
    /* So that old places in them aren't taken for values the program holds. */
    rv_forget_counted();
    for (int i = 0; i < 2; i++) {
        RvCopies *copies = i ? &rv_let_copies : &rv_var_copies;
        for (size_t k = 0; k < copies->cap; k++)
            if (copies != rv_copying || copies->slots[k].when != copies->now) copies->slots[k] = (RvCopy){0};
    }
#endif
    jmp_buf registers; /* see rv_collect_here */
    setjmp(registers);
    void *volatile here = rv_hidden_register();
    char *bottom = (char *)&here;
    if ((char *)&registers < bottom) bottom = (char *)&registers;
#ifdef RV_CHECK_SHOTS
    rv_shot_bottom = bottom;
    rv_shot_runner = rv_runner;
#endif
    rv_shot_pages = rv_pages;
    rv_shot_owned = rv_owned_count;
    rv_shot_since = rv_heap_since - rv_heap_hurry;
    /* No signal may run the program's own code for it in the copy. */
    sigset_t all, before;
    sigfillset(&all);
    pthread_sigmask(SIG_SETMASK, &all, &before);
    bool main_thread = !rv_runner->task;
    /* Without SIGCHLD, so nothing else waits for it by mistake. */
    long by = syscall(SYS_clone, 0L, 0L, 0L, 0L, 0L);
    if (by == 0) {
        rv_shot_look(bottom, main_thread, most);
        for (;;) syscall(SYS_exit_group, 0);
    }
    int saved = errno;
    pthread_sigmask(SIG_SETMASK, &before, NULL);
    errno = saved;
    if (by < 0) {
        rv_shot_over();
        return;
    }
    rv_shot_by = (pid_t)by;
    rv_shot_going = true;
    rv_new_state = RV_NEW;
    /* If the program makes values quicker than the copy can look, it waits
     * for it in the end: see rv_collect. */
    rv_heap_trigger += rv_heap_since;
}

#ifdef RV_CHECK_SHOTS
/* Who holds this value the copy didn't find? An old word on a part of the
 * stack that wasn't in use then is nobody. */
static RV_SCANS_ANYWHERE void rv_shot_lost(RvPage *page, int i) {
    uintptr_t from = (uintptr_t)page->start + (size_t)i * page->obj_size, to = from + page->obj_size;
    const char *by = NULL;
    for (size_t r = 0; r < rv_root_count; r++)
        for (uintptr_t *p = rv_roots[r].start; (char *)(p + 1) <= (char *)rv_roots[r].start + rv_roots[r].bytes; p++)
            if (*p >= from && *p < to) by = "a global";
    for (uintptr_t *p = (uintptr_t *)((uintptr_t)rv_shot_bottom & ~(uintptr_t)7); rv_shot_runner == rv_runner && (char *)(p + 1) <= rv_stack_top; p++)
        /* (Where a page starts is also what this file's own code for pages
         * works with. And a kind is one byte, often written over the last
         * byte of a pointer that's no longer used, which then seems to point
         * somewhere else: that's what a small last byte is.) */
        if (*p >= from && *p < to && *p != (uintptr_t)page->start && (*p & 255) > RV_TASK) by = "the stack";
    for (RvPage *other = rv_pages; other; other = other->next)
        for (int k = 0; k < (other->nobj ? other->nobj : 1); k++) {
            if (!(other->state[k] & RV_USED) || other->state[k] & RV_ATOMIC) continue;
            if (!(other->state[k] & RV_NEW) && other == page && k == i) continue;
            char *o = other->start + (size_t)k * other->obj_size;
            for (uintptr_t *p = (uintptr_t *)o; (char *)(p + 1) <= o + other->obj_size; p++)
                if (*p >= from && *p < to && other->state[k] & RV_NEW) by = "a new value";
        }
    if (!by) return;
    fprintf(stderr, "%s holds a value that was taken for garbage (size %zu)\n", by, page->obj_size);
    abort();
}
#endif

/* Sweep the next page. */
static void rv_shot_sweep(void) {
    RvPage *page = *rv_shot_link;
    if (!page) {
        rv_shot_sweeping = false;
        rv_shot_over();
        return;
    }
    if (page == rv_shot_pages) rv_shot_reached = true;
    if (page->swept == rv_shot_number) {
        /* It was made since, and there's nothing to do. */
        rv_shot_link = &page->next;
        return;
    }
    page->swept = rv_shot_number;
    const uint8_t *found = rv_shot_found;
    int n = page->nobj ? page->nobj : 1;
    if (rv_shot_reached) rv_shot_found += n;
    bool any = false;
    for (int i = 0; i < n; i++) {
        uint8_t state = page->state[i];
        bool keep = state & RV_USED && (state & RV_NEW || (rv_shot_reached && found[i]));
        page->state[i] = keep ? state & (RV_USED | RV_ATOMIC) : 0;
        any |= keep;
    }
    if (any) {
        for (int i = page->nobj - 1; i >= 0; i--)
            if (!page->state[i]) {
                RvFree *f = (RvFree *)(page->start + (size_t)i * page->obj_size);
                f->next = rv_free_lists[page->cls];
                rv_free_lists[page->cls] = f;
            }
        rv_shot_link = &page->next;
        return;
    }
    *rv_shot_link = page->next;
    if (page->nobj) {
        page->next = rv_empty_pages;
        rv_empty_pages = page;
        return;
    }
    for (size_t off = 0; off < page->obj_size; off += RV_PAGE) rv_map_remove((uintptr_t)page->start + off);
    rv_big_memory_done(page->start, page->obj_size);
    rv_big_pages--;
    free(page->state);
    free(page);
}

/* Is there room for this size on a page that was still to be swept? Only
 * so many are tried: a new page is quicker than a long search. */
static bool rv_shot_needs(int cls) {
    for (int i = 0; i < 16 && rv_shot_sweeping && !rv_free_lists[cls]; i++) rv_shot_sweep();
    return rv_free_lists[cls] != NULL;
}

/* A big value is about to be made: give back about as much first. */
static void rv_shot_reclaim(size_t bytes) {
    for (size_t i = 0; i < 64 && i * RV_PAGE < bytes && rv_shot_sweeping; i++) rv_shot_sweep();
}

/* The copy is done: what it didn't find is garbage. */
static void rv_shot_finish(void) {
#ifdef RV_CHECK_SHOTS
    {
        jmp_buf registers;
        setjmp(registers);
        rv_mark_all((char *)&registers);
        const uint8_t *found = rv_shot_marks();
        bool reached = false;
        for (RvPage *page = rv_pages; page; page = page->next) {
            reached |= page == rv_shot_pages;
            for (int i = 0; i < (page->nobj ? page->nobj : 1); i++) {
                uint8_t state = page->state[i];
                if (state & RV_MARKED && !(state & RV_NEW) && !(reached && found[i])) rv_shot_lost(page, i);
                page->state[i] = state & ~RV_MARKED;
            }
            if (reached) found += page->nobj ? page->nobj : 1;
        }
    }
#endif
    rv_shot_going = false;
    rv_new_state = 0;
    rv_shot_number++;
    for (int c = 0; c < (int)RV_CLASSES; c++) rv_free_lists[c] = NULL;
    rv_forget_counted();
    /* The pointers from C nothing holds. Later ones keep their place. */
    uint8_t *found = rv_shot_marks();
    for (RvPage *page = rv_shot_pages; rv_shot_owned && page; page = page->next) found += page->nobj ? page->nobj : 1;
    size_t kept = 0;
    for (size_t i = 0; i < rv_owned_count && rv_shot_owned; i++) {
        RvOwned *own = rv_owned_all[i];
        if (i >= rv_shot_owned || found[i]) rv_owned_all[kept++] = own;
        else if (own->p) own->free_it(own->p);
    }
    if (rv_shot_owned) rv_owned_count = kept;
    rv_shot_sweeping = true;
    rv_shot_reached = false;
    rv_shot_link = &rv_pages;
    rv_shot_found = rv_shot_marks();
    rv_next_collection(rv_shot->live + (rv_heap_since - rv_heap_hurry - rv_shot_since));
}

/* Called now and then, from where values are made. */
static void rv_shot_step(void) {
    if (rv_shot_going) {
#ifdef RV_CHECK_SHOTS
        /* The same every time. */
        static int turn = 0;
        if (++turn % 4) return;
        rv_shot_ended(true);
#endif
        if (__atomic_load_n(&rv_shot->done, __ATOMIC_ACQUIRE)) rv_shot_finish();
        else if (rv_shot_ended(false)) { /* something stopped it, so do it here */
            if (__atomic_load_n(&rv_shot->done, __ATOMIC_ACQUIRE)) {
                rv_shot_finish();
                return;
            }
            rv_shot_going = false;
            rv_new_state = 0;
            rv_shot_over();
            rv_heap_since = rv_heap_trigger + 1;
        }
    } else if (rv_shot_sweeping) {
        for (int i = 0; i < 4 && rv_shot_sweeping; i++) rv_shot_sweep();
    } else if (rv_heap_live >= RV_SHOT_FROM && rv_heap_since > rv_heap_trigger / 2 && rv_stack_top && rv_shot_ended(false)) {
        rv_shot_start();
    }
}

/* Before looking through everything here: wait for the copy, and sweep all
 * that's left. True if that gave room, and there's no need to look. */
static bool rv_shot_settle(void) {
    bool going = rv_shot_going;
    if (going) {
        rv_shot_ended(true);
        if (__atomic_load_n(&rv_shot->done, __ATOMIC_ACQUIRE)) rv_shot_finish();
        else {
            going = rv_shot_going = false;
            rv_new_state = 0;
            rv_shot_over();
        }
    }
    if (!going)
        while (rv_shot_sweeping) rv_shot_sweep();
    return going;
}
#endif

static void __attribute__((noinline)) rv_collect_here(void) {
#ifdef RV_SHOTS
    if (rv_shot_settle()) return;
#endif
    char *bottom = NULL;
#ifndef RV_WEB
#if defined(RV_BOARD) && defined(__XTENSA__)
    xthal_window_spill();
#endif
    jmp_buf registers; /* setjmp puts the CPU's registers where we can see them */
    setjmp(registers);
    void *volatile here = rv_hidden_register();
    bottom = (char *)&here;
    if ((char *)&registers < bottom) bottom = (char *)&registers;
#endif
    rv_mark_all(bottom);
    rv_free_owned();
    rv_forget_counted();
    rv_sweep();
}

#ifdef RV_WEB
static bool rv_web_want_collect = false;
#endif

static void rv_collect(void) {
#ifdef RV_WEB
    rv_web_want_collect = true; /* rv_web_idle collects, once Rove code has finished */
    rv_heap_since = 0;
    return;
#endif
    if (!rv_stack_top) { /* not running yet: nothing to look through */
        rv_heap_since = 0;
        return;
    }
    rv_collect_here();
}

/* A heap cell holding one value, for variables that a function with no name
 * (or a nested function) captures. */
static RV *rv_cell(RV v) {
    RV *cell = rv_alloc(sizeof(RV));
    *cell = v;
    return cell;
}

/* ------------------------------------------------------- the source file */

/* Every .rv file in the program (the program and its libraries), for
 * error reports. */
typedef struct {
    const char *name;
    const char *const *lines;
    int count;
} RvFile;
static const RvFile *rv_files = NULL;
static int rv_file_count = 0;
static int rv_depth = 0;
#ifdef RV_WEB
#define RV_MAX_DEPTH 8000 /* a browser gives WebAssembly a smaller stack */
#elif defined(RV_LIBRARY)
#define RV_MAX_DEPTH 4000 /* on the stack of the program that loaded it */
#elif !defined(RV_MAX_DEPTH)
#define RV_MAX_DEPTH 100000
#endif

/* ---------------------------------------------------------------- errors */

/* ------------------------------------------------------------- sections */

/* A named section, like <load_settings>: how long it took, for `rove
 * time`, and which one is running, for reports. */
typedef struct RvSection {
    const char *name;
    int file, line;
    double total, started;
    int64_t calls;
    int active; /* how many runs of it are going on right now */
    bool seen;
    struct RvSection *next;
} RvSection;

static RvSection *rv_sections_seen = NULL;
static RvSection **rv_section_stack = NULL;
static size_t rv_section_depth = 0, rv_section_cap = 0;

static double rv_now(void) {
#ifdef RV_BOARD
    /* The board's microsecond clock wraps around every 71 minutes, so
     * count the wraps. */
    static uint32_t last = 0, wraps = 0;
    uint32_t now = rv_hw_micros();
    if (now < last) wraps++;
    last = now;
    return ((double)wraps * 4294967296.0 + (double)now) * 1e-6;
#else
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
#endif
}

static void *rv_malloc_realloc(void *old, size_t size);

static void rv_section_enter(RvSection *s) {
    if (!s->seen) {
        s->seen = true;
        s->next = rv_sections_seen;
        rv_sections_seen = s;
    }
    s->calls++;
    if (s->active++ == 0) s->started = rv_now();
    if (rv_section_depth == rv_section_cap) {
        rv_section_cap = rv_section_cap ? rv_section_cap * 2 : 64;
        rv_section_stack = rv_malloc_realloc(rv_section_stack, rv_section_cap * sizeof *rv_section_stack);
    }
    rv_section_stack[rv_section_depth++] = s;
}

static void rv_section_leave(RvSection *s) {
    if (--s->active == 0) s->total += rv_now() - s->started;
    if (rv_section_depth) rv_section_depth--;
}

/* `rove time`: how long each section took, slowest first. */
static void rv_print_times(void) {
    fflush(stdout);
    int n = 0;
    for (RvSection *s = rv_sections_seen; s; s = s->next) {
        if (s->active) s->total += rv_now() - s->started; /* still running when it stopped */
        n++;
    }
    fprintf(stderr, "\nTime in each section:\n");
    if (!n) {
        fprintf(stderr, "  (no sections ran; name a part of the program like <setup>: to time it)\n");
        return;
    }
    RvSection **all = malloc(sizeof *all * (size_t)n);
    int i = 0;
    for (RvSection *s = rv_sections_seen; s; s = s->next) all[i++] = s;
    for (int a = 1; a < n; a++)
        for (int b = a; b > 0 && all[b]->total > all[b - 1]->total; b--) {
            RvSection *t = all[b];
            all[b] = all[b - 1];
            all[b - 1] = t;
        }
    for (i = 0; i < n; i++)
        fprintf(stderr, "  %-24s %10.3f ms  %8" PRId64 " run%s  (line %d)\n", all[i]->name, all[i]->total * 1000.0,
                all[i]->calls, all[i]->calls == 1 ? " " : "s", all[i]->line);
    free(all);
}

/* Where each call into a library was made, innermost last. */
#define RV_MAX_LIBRARY_CALLS 256
static RvWhere rv_library_calls[RV_MAX_LIBRARY_CALLS];
static int rv_library_depth = 0;

static inline void rv_library_call(RvWhere w) {
    if (rv_library_depth < RV_MAX_LIBRARY_CALLS) rv_library_calls[rv_library_depth] = w;
    rv_library_depth++;
}
static inline void rv_library_return(void) { rv_library_depth--; }

static bool rv_is_standard(RvWhere w) {
    return w.line > 0 && w.file < rv_file_count && strstr(rv_files[w.file].name, "(standard library)") != NULL;
}

/* A report about something inside the standard library points at the line
 * of your program that called it, which is the line you can change. */
static RvWhere rv_your_line(RvWhere w) {
    if (!rv_is_standard(w)) return w;
    int top = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
    for (int i = top - 1; i >= 0; i--)
        if (!rv_is_standard(rv_library_calls[i])) return rv_library_calls[i];
    return w;
}

static void rv_report(const char *label, RvWhere w, const char *message, const char *pointer, const char *fix) {
    fflush(stdout);
    fprintf(stderr, "%s: %s\n", label, message);
    RvWhere inside = w;
    w = rv_your_line(w);
    if (w.line > 0 && w.file < rv_file_count) {
        const RvFile *file = &rv_files[w.file];
        if (rv_section_depth)
            fprintf(stderr, "  --> %s, line %d, in %s\n", file->name, w.line,
                    rv_section_stack[rv_section_depth - 1]->name);
        else
            fprintf(stderr, "  --> %s, line %d\n", file->name, w.line);
        if (w.line <= file->count) {
            char num[32];
            snprintf(num, sizeof num, "%d", w.line);
            int pad = (int)strlen(num);
            const char *code = file->lines[w.line - 1];
            int end = (int)strlen(code);
            while (end > 0 && (code[end - 1] == ' ' || code[end - 1] == '\t' || code[end - 1] == '\r')) end--;
            fprintf(stderr, " %*s |\n", pad, "");
            fprintf(stderr, " %s | %.*s\n", num, end, code);
            fprintf(stderr, " %*s | %*s", pad, "", w.col - 1, "");
            for (int i = 0; i < (w.len > 0 ? w.len : 1); i++) fputc('^', stderr);
            if (pointer) fprintf(stderr, " %s", pointer);
            fputc('\n', stderr);
        }
        if (inside.file != w.file || inside.line != w.line) {
            fprintf(stderr, "  (it stopped inside %s, line %d)\n", rv_files[inside.file].name, inside.line);
        } else if (rv_library_depth > 0 && !rv_is_standard(w)) {
            /* Inside a library of your own: where it was called from. */
            int top = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
            for (int i = top - 1; i >= 0 && i >= top - 5; i--) {
                RvWhere from = rv_library_calls[i];
                if (!rv_is_standard(from) && from.file < rv_file_count)
                    fprintf(stderr, "  called from %s, line %d\n", rv_files[from.file].name, from.line);
            }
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
/* ---------------------------------------------------------------- tests */

/* `rove test` runs the program with ROVE_TESTING set. Then each `test`
 * block runs where it is written, what the program prints is held back
 * (and shown only for a test that fails), and a failed `expect`, or the
 * program stopping, ends that one test and the rest go on. */
static bool rv_testing = false;
static const char *rv_test_only = NULL; /* a test's name (part of it), or a <section> */
static bool rv_in_test = false;
/* A file being walked through by `for line in files.lines(path)`. See
 * rv_lines_open. */
typedef struct RvLines {
    char *data; /* what has been read and not handed out: from start to end */
    size_t start, end, cap;
    int fd; /* -1 once everything is in data */
    int64_t at, size; /* how much of the file has been read, and all of it */
    char *path;
    RvWhere where;
    struct RvLines *outer;
} RvLines;
static RvLines *rv_open_lines = NULL; /* the innermost such loop running now */

static void rv_lines_close_to(RvLines *keep);

static jmp_buf rv_test_jump;
static int rv_tests_passed = 0, rv_tests_failed = 0;
static int64_t rv_expects = 0; /* how many expect lines the test has reached */
static const char *rv_test_name = NULL;
static char *rv_test_held = NULL; /* what the program printed during this test */
static size_t rv_test_held_len = 0, rv_test_held_cap = 0;
static int rv_test_saved_depth;
static size_t rv_test_saved_sections;
static int rv_test_saved_library_depth;
static int64_t rv_test_saved_tasks;

/* `pretend files.read(path):` in a test. Each function that any test stands
 * in for has a number, and rv_stand_ins holds what stands in for it now.
 * While a stand-in runs, it is set aside, so it can call the real one;
 * rv_set_aside lists those, for a stop that jumps out of them. */
#define RV_MOST_STAND_INS 64
static bool rv_pretending[RV_MOST_STAND_INS];
static RV rv_stand_ins[RV_MOST_STAND_INS];
static const char *rv_stand_in_names[RV_MOST_STAND_INS];
static int rv_set_aside[RV_MOST_STAND_INS];
static int rv_set_aside_count = 0;
#define RV_RARELY(test) __builtin_expect(!!(test), 0)
static inline bool rv_pretends(int slot) { return RV_RARELY(rv_pretending[slot]); }

/* Back to how many were set aside before: those after it stand in again. */
static void rv_stand_ins_back_to(int count) {
    while (rv_set_aside_count > count) rv_pretending[rv_set_aside[--rv_set_aside_count]] = true;
}

/* A test's stand-ins end with it. */
static void rv_stop_pretending(void) {
    rv_set_aside_count = 0;
    memset(rv_pretending, 0, sizeof rv_pretending);
}

static void rv_test_hold(const char *data, size_t n) {
    if (!rv_in_test) return; /* printing outside tests is dropped */
    if (rv_test_held_len + n + 1 > rv_test_held_cap) {
        rv_test_held_cap = (rv_test_held_len + n + 1) * 2;
        rv_test_held = rv_malloc_realloc(rv_test_held, rv_test_held_cap);
    }
    memcpy(rv_test_held + rv_test_held_len, data, n);
    rv_test_held_len += n;
    rv_test_held[rv_test_held_len] = 0;
}

#ifndef RV_BOARD
static const char *rv_file_why(int error);
#endif

#ifdef RV_LIBRARY
/* A program built to be loaded by another one (`rove build --godot`) has no
 * main: the other program calls it, through rv_host_call. What it prints
 * goes to `print`, a line at a time, and what stops it to `stopped`. */
typedef struct {
    void (*print)(const char *line);
    void (*stopped)(const char *file, int line, const char *message, const char *fix);
} RvHost;
static RvHost rv_host;
static char *rv_host_line = NULL;
static size_t rv_host_line_len = 0, rv_host_line_cap = 0;

static void rv_host_flush(void) {
    if (!rv_host_line_len) return;
    rv_host_line[rv_host_line_len] = 0;
    rv_host_line_len = 0;
    if (rv_host.print) rv_host.print(rv_host_line);
    else fprintf(stdout, "%s\n", rv_host_line);
}

static void rv_host_out(const char *data, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (rv_host_line_len + 2 > rv_host_line_cap) {
            rv_host_line_cap = rv_host_line_cap ? rv_host_line_cap * 2 : 256;
            rv_host_line = rv_malloc_realloc(rv_host_line, rv_host_line_cap);
        }
        if (data[i] == '\n') {
            if (!rv_host_line_len) rv_host_line[rv_host_line_len++] = ' ';
            rv_host_flush();
        } else {
            rv_host_line[rv_host_line_len++] = data[i];
        }
    }
}
#endif

/* Everything the program writes goes through here. */
static int rv_out_failed = 0; /* why some of it couldn't be written, from errno */
static void rv_out(const char *data, size_t n) {
    if (rv_testing) {
        rv_test_hold(data, n);
        return;
    }
#ifdef RV_LIBRARY
    rv_host_out(data, n);
    return;
#endif
    fwrite(data, 1, n, stdout);
    if (!rv_out_failed && ferror(stdout)) rv_out_failed = errno ? errno : EIO;
}

/* The program is at its end, with this exit code. If what it printed
 * didn't all get where it should, as on a full disk, it says so, and its
 * code isn't 0. Nobody reading any more (`| head -1`) is fine. */
static int rv_out_end(int code) {
#ifndef RV_BOARD
    errno = 0;
    if ((fflush(stdout) != 0 || ferror(stdout)) && !rv_out_failed) rv_out_failed = errno ? errno : EIO;
    if (rv_out_failed && rv_out_failed != EPIPE) {
        fprintf(stderr, "Stopped: some of what was printed couldn't be written: %s.\n", rv_file_why(rv_out_failed));
        rv_out_failed = 0;
        if (code == 0) return 1;
    }
#endif
    return code;
}

/* Should the test called `name` run? */
static bool rv_test_begin(const char *name) {
    if (rv_test_only) {
        if (rv_test_only[0] == '<') {
            bool inside = false;
            for (size_t i = 0; i < rv_section_depth; i++)
                if (strcmp(rv_section_stack[i]->name, rv_test_only) == 0) inside = true;
            if (!inside) return false;
        } else if (!strstr(name, rv_test_only)) {
            return false;
        }
    }
    rv_in_test = true;
    rv_expects = 0;
    rv_test_name = name;
    rv_test_held_len = 0;
    rv_test_saved_depth = rv_depth;
    rv_test_saved_sections = rv_section_depth;
    rv_test_saved_library_depth = rv_library_depth;
    rv_test_saved_tasks = rv_task_mark();
    return true;
}

static void rv_test_pass(void) {
    rv_tasks_end(rv_test_saved_tasks); /* one that failed fails the test */
    rv_in_test = false;
    rv_stop_pretending();
    rv_tests_passed++;
    printf("ok      %s\n", rv_test_name);
}

/* A test for any values is tried by rv_try_promises, further down. */
static bool rv_try_rule = false;
static void rv_rule_broken(const char *why, RvWhere w);

/* The test failed: say why, show what it printed, and jump out of it. */
static void rv_test_fail(const char *why, RvWhere w) {
    if (rv_try_rule) rv_rule_broken(why, w);
    rv_in_test = false;
    rv_stop_pretending();
    rv_tests_failed++;
    printf("FAILED  %s\n", rv_test_name);
    for (const char *p = why; *p; p++) {
        if (p == why || p[-1] == '\n') fputs("        ", stdout);
        fputc(*p, stdout);
    }
    fputc('\n', stdout);
    w = rv_your_line(w);
    if (w.line > 0 && w.file < rv_file_count) printf("        --> %s, line %d\n", rv_files[w.file].name, w.line);
    if (rv_test_held_len) {
        printf("        It printed:\n");
        for (size_t i = 0; i < rv_test_held_len; i++) {
            if (i == 0 || rv_test_held[i - 1] == '\n') fputs("          ", stdout);
            fputc(rv_test_held[i], stdout);
        }
        if (rv_test_held[rv_test_held_len - 1] != '\n') fputc('\n', stdout);
    }
    rv_depth = rv_test_saved_depth;
    rv_section_depth = rv_test_saved_sections;
    rv_library_depth = rv_test_saved_library_depth;
    rv_lines_close_to(NULL);
    rv_tasks_cancel(rv_test_saved_tasks);
    longjmp(rv_test_jump, 1);
}

/* `expect x == y` that didn't hold. `left_text` is NULL when the left
 * side is a value written out, so showing it again would say nothing new. */
static const char *rv_brief(RV v);
static void rv_expect_compare_failed(const char *code, const char *left_text, RV left, const char *right_text, RV right,
                                     RvWhere w) {
    char why[1024];
    int n = snprintf(why, sizeof why, "expected %s", code);
    const char *one = rv_brief(left), *other = rv_brief(right);
    /* 51 and 50.99999999999999 look the same in ten digits. */
    char digits[2][40];
    if (strcmp(one, other) == 0 && (left.kind == RV_DECIMAL || right.kind == RV_DECIMAL) && rv_is_number(left) && rv_is_number(right)) {
        RV both[2] = {left, right};
        for (int i = 0; i < 2; i++) {
            if (both[i].kind == RV_WHOLE) {
                snprintf(digits[i], sizeof digits[i], "%" PRId64, both[i].as.i);
                continue;
            }
            for (int places = 1; places <= 17; places++) {
                snprintf(digits[i], sizeof digits[i], "%.*g", places, both[i].as.d);
                if (strtod(digits[i], NULL) == both[i].as.d) break;
            }
        }
        one = digits[0];
        other = digits[1];
    }
    if (left_text) n += snprintf(why + n, sizeof why - (size_t)n, "\n  %s is %s", left_text, one);
    if (right_text && n < (int)sizeof why)
        snprintf(why + n, sizeof why - (size_t)n, "\n  %s is %s", right_text, other);
    rv_test_fail(why, w);
}

/* A test that has an expect, and ended without reaching one, tested nothing. */
static void rv_test_expected(RvWhere w) {
    if (rv_expects == 0) rv_test_fail("this expect was never reached, and no other one was, so nothing was tested", w);
}

static const char *rv_type_name(RV v);

/* `expect x` where x isn't a comparison: it must be true or false. */
static void rv_expect_check(const char *code, RV value, RvWhere w) {
    char why[1024];
    if (value.kind != RV_BOOL) {
        snprintf(why, sizeof why, "expect needs true or false, but %s is %s", code, rv_type_name(value));
        rv_test_fail(why, w);
    }
    if (value.as.b) return;
    if (strcmp(code, "false") == 0)
        snprintf(why, sizeof why, "expect false always fails");
    else
        snprintf(why, sizeof why, "expected %s, but it was false", code);
    rv_test_fail(why, w);
}

/* --------------------------------------------------- needs and promises */

/* The call being made to a function that can refuse it, so a report can
 * point at the call instead of at the function. */
static RvWhere rv_called_from = {0, 0, 0, 0};
static RvWhere rv_take_call(void) {
    RvWhere from = rv_called_from;
    rv_called_from = RV_NOWHERE;
    return from;
}

/* For rv_try_promises: what the stop being made is about. */
enum { RV_BROKE_NOTHING, RV_BROKE_NEEDS, RV_BROKE_PROMISE };
static int rv_broke = RV_BROKE_NOTHING;
static int rv_broke_depth = 0;
static bool rv_broke_kind = false; /* a value of the wrong kind was given */
static volatile bool rv_try_slow = false; /* the call was stopped for taking too long */
static RvWhere rv_stopped_at = {0, 0, 0, 0};

/* Each attempt(...) running now, innermost first: where to jump back to
 * when the program stops inside it, and what to put back as it was. */
typedef struct RvAttempt {
    jmp_buf jump;
    struct RvAttempt *outer;
    int depth, library_depth, set_aside;
    size_t sections;
    RvLines *lines;
    int64_t tasks;     /* those started after it are cancelled with it */
    RvTask *task;      /* a task as a whole: what stops it is kept in this */
    bool show_place;   /* <place: shown> */
#ifdef RV_LIBRARY
    bool outermost;    /* of a call from the program that loaded it */
#endif
    char message[1024];
    char place[512];   /* like " (shop.rv, line 12)", when it's shown */
} RvAttempt;
static RvAttempt *rv_attempts = NULL;

/* The file and line of a stop, for attempt(...) <place: shown>, and which
 * line called in, when it's inside a library. */
static void rv_say_place(char *out, size_t size, RvWhere w) {
    out[0] = 0;
    w = rv_your_line(w);
    if (w.line == 0 || w.file >= rv_file_count) return;
    RvWhere from = RV_NOWHERE;
    int top = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
    if (!rv_is_standard(w))
        for (int i = top - 1; i >= 0 && from.line == 0; i--)
            if (!rv_is_standard(rv_library_calls[i])) from = rv_library_calls[i];
    if (from.line > 0 && from.file < rv_file_count)
        snprintf(out, size, " (%s, line %d, called from %s, line %d)", rv_files[w.file].name, w.line,
                 rv_files[from.file].name, from.line);
    else
        snprintf(out, size, " (%s, line %d)", rv_files[w.file].name, w.line);
}

#if defined(RV_WEB) || defined(RV_BOARD)
static void rv_rule_broken(const char *why, RvWhere w) { (void)why; (void)w; }
#else
/* An expect that isn't true for the values being tried. An attempt(...) in
 * between doesn't get to see it. */
static RvAttempt rv_try_attempt;
static void rv_rule_broken(const char *why, RvWhere w) {
    rv_broke = RV_BROKE_PROMISE;
    rv_stopped_at = w;
    snprintf(rv_try_attempt.message, sizeof rv_try_attempt.message, "%s", why);
    longjmp(rv_try_attempt.jump, 1);
}
#endif

/* Some words in the collector's memory. */
static const char *rv_kept_words(const char *words) {
    size_t n = strlen(words) + 1;
    return memcpy(rv_gc_alloc_zero(n, true, false), words, n);
}

#ifdef RV_LIBRARY
/* Tell the program that loaded this one what went wrong, and where in your
 * own code: not inside a package. */
static void rv_host_stopped(RvWhere w, const char *message, const char *fix) {
    w = rv_your_line(w);
    int top = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
    for (int i = top - 1; i >= 0 && w.file < rv_file_count && strstr(rv_files[w.file].name, "rove_packages"); i--)
        if (!rv_is_standard(rv_library_calls[i])) w = rv_library_calls[i];
    bool known = w.line > 0 && w.file < rv_file_count;
    rv_host_flush();
    if (rv_host.stopped) rv_host.stopped(known ? rv_files[w.file].name : "", known ? w.line : 0, message, fix);
    else rv_report("Stopped", w, message, NULL, fix);
}
#endif

static void rv_stop(RvWhere w, const char *fix, const char *fmt, ...) {
    char message[1024];
    va_list args;
    va_start(args, fmt);
    vsnprintf(message, sizeof message, fmt, args);
    va_end(args);
    rv_stopped_at = w;
    if (rv_attempts) { /* attempt(...) turns the stop into err(message) */
        memcpy(rv_attempts->message, message, sizeof message);
        if (rv_attempts->task) {
            rv_attempts->task->where = rv_your_line(w);
            rv_attempts->task->fix = fix ? rv_kept_words(fix) : NULL;
        }
        if (rv_attempts->show_place) rv_say_place(rv_attempts->place, sizeof rv_attempts->place, w);
#ifdef RV_LIBRARY
        if (rv_attempts->outermost) rv_host_stopped(w, message, fix);
#endif
        longjmp(rv_attempts->jump, 1);
    }
    if (rv_in_test) {
        char why[1100];
        snprintf(why, sizeof why, "it stopped: %s", message);
        rv_test_fail(why, w);
    }
    rv_report("Stopped", w, message, NULL, fix);
    RV_STOPPED();
}

static void rv_out_of_memory(void) {
#ifdef RV_BOARD
    rv_report("Stopped", RV_NOWHERE, "the board ran out of memory.", NULL,
              "keep fewer things in lists and dictionaries at once, or use a board with more memory.");
#else
    rv_report("Stopped", RV_NOWHERE, "the computer ran out of memory.", NULL, NULL);
#endif
    RV_STOPPED();
}

static const char *rv_type_name(RV v) {
    switch (v.kind) {
    case RV_BOOL: return "a true/false value";
    case RV_WHOLE:
    case RV_DECIMAL: return "a number";
    case RV_TEXT: return "text";
    case RV_LIST: return "a list";
    case RV_DICT: return "a dictionary";
    case RV_RESULT: return v.as.res->ok ? "an ok(...) result" : "an err(...) result";
    case RV_NOTHING: return "nothing";
    case RV_FUNC: return "a function";
    case RV_RECORD: return v.as.r->type->described;
    case RV_POINTER:
    case RV_OWNED: return "a C pointer";
    case RV_TASK: return "a task";
    default: return "a value";
    }
}

/* Reading a name before the line that makes it has run. */
static RV_RARE void rv_not_made_yet(const char *name, RvWhere w) {
    char fix[256];
    snprintf(fix, sizeof fix, "make sure the line that makes \"%s\" runs before this one.", name);
    rv_stop(w, fix, "\"%s\" hasn't been given a value yet when this line runs.", name);
}
static inline RV rv_read(RV v, const char *name, RvWhere w) {
    if (__builtin_expect(v.kind == RV_UNSET, 0)) rv_not_made_yet(name, w);
    return v;
}

#define RV_DEPTH_TO_SPARE 16
static RV_RARE void rv_too_deep(RvWhere w, const char *name) {
    char message[256];
    if (strcmp(name, "fn") == 0)
        snprintf(message, sizeof message, "a function kept calling itself and never stopped.");
    else
        snprintf(message, sizeof message, "%s kept calling itself and never stopped.", name);
    rv_depth = 0; /* so the report, and an attempt(...) that catches it, can call again */
    rv_stop(w,
            name[0] == '<' ? "make sure the section doesn't run itself, directly or through code it runs."
                           : "make sure it has a way to stop, like:\n    if n == 0:\n        return 0",
            "%s", message);
}

/* Every function starts with this. `w` is where its name is written. The
 * report is made in a function of its own: its text would otherwise take
 * room on the stack in every call. It gives back how deep the caller is,
 * for `rv_leave`: putting that back is quicker than counting down, which
 * has to read the count again after every call made in between. */
static RV_RARE void rv_very_deep(int depth, RvWhere w, const char *name) {
    /* The function at the limit may be a small one that the endless one
     * calls. The one that others then go far beyond is the one to name. */
    static RvWhere at;
    static const char *who = "fn";
    if (depth == RV_MAX_DEPTH) at = w, who = name;
    if (depth >= RV_MAX_DEPTH + RV_DEPTH_TO_SPARE) rv_too_deep(at, who);
}
static inline int rv_enter(RvWhere w, const char *name) {
    int depth = rv_depth;
    rv_depth = depth + 1;
    if (__builtin_expect(depth >= RV_MAX_DEPTH, 0)) rv_very_deep(depth, w, name);
    return depth;
}
static inline void rv_leave(int depth) { rv_depth = depth; }

/* A file with promises has this in each `while`, so that a call being tried
 * can be stopped even in a loop that never ends. */
static inline void rv_still_trying(void) {
    if (__builtin_expect(rv_try_slow, 0)) rv_stop(RV_NOWHERE, NULL, "it took too long.");
}

static void rv_promise_broken(bool needs, const char *function, const char *said, RvWhere from, RvWhere w) {
    char fix[512];
    rv_broke = needs ? RV_BROKE_NEEDS : RV_BROKE_PROMISE;
    rv_broke_depth = rv_depth;
    if (needs && from.line > 0)
        snprintf(fix, sizeof fix, "call %s only when that's true. It says so on line %d%s%s.", function, w.line,
                 w.file != from.file ? " of " : "", w.file != from.file ? rv_files[w.file].name : "");
    else if (needs)
        snprintf(fix, sizeof fix, "call %s only when that's true.", function);
    else
        snprintf(fix, sizeof fix, "the mistake is in %s, not in the code that called it.", function);
    rv_stop(needs && from.line > 0 ? from : w, fix, "%s", said);
}

static inline bool rv_equal(RV a, RV b);

/* A comparison that wasn't true. A side that is a value written out has
 * no text, since showing it again would say nothing new. */
static void rv_promise_compare_failed(bool needs, const char *function, const char *code, const char *left_text, RV left,
                                      const char *right_text, RV right, RvWhere from, RvWhere w) {
    char said[1024];
    size_t room = sizeof said;
    int n = snprintf(said, room, "%s %s %s, but ", function, needs ? "needs" : "promises", code);
    if (n < (int)room && left_text) n += snprintf(said + n, room - (size_t)n, "%s is %s", left_text, rv_brief(left));
    if (n < (int)room && right_text)
        n += snprintf(said + n, room - (size_t)n, "%s%s is %s", left_text ? " and " : "", right_text, rv_brief(right));
    if (n < (int)room && !left_text && !right_text) n += snprintf(said + n, room - (size_t)n, "that's never true");
    if (n < (int)room && left_text && right_text && rv_is_number(left) && rv_is_number(right) &&
        strcmp(rv_brief(left), rv_brief(right)) == 0 && !rv_equal(left, right))
        n += snprintf(said + n, room - (size_t)n, " (they differ by a rounding too small to show)");
    if (n < (int)room) snprintf(said + n, room - (size_t)n, ".");
    rv_promise_broken(needs, function, said, from, w);
}

static void rv_promise_check(bool needs, const char *function, const char *code, RV value, RvWhere from, RvWhere w) {
    char said[1024];
    const char *word = needs ? "needs" : "promises";
    if (value.kind != RV_BOOL)
        rv_stop(w, "compare it with something, like x > 0.", "%s takes something true or false, but %s is %s.", word, code,
                rv_type_name(value));
    if (value.as.b) return;
    snprintf(said, sizeof said, "%s %s %s, but that isn't true.", function, word, code);
    rv_promise_broken(needs, function, said, from, w);
}

/* ------------------------------------------------------------------ text */

/* New text with room for len bytes, which the caller fills in. */
static RvText *rv_text_space(int64_t len) {
    RvText *t = rv_gc_alloc_zero(sizeof(RvText) + (size_t)len + 1, true, false);
    t->len = len;
    t->room = 0;
    t->data[len] = 0;
    return t;
}

static RV rv_text_of(RvText *t) {
    RV v;
    v.kind = RV_TEXT;
    v.as.t = t;
    return v;
}

#ifndef RV_BOARD
/* Text of one plain letter is made once and used again: looking through a
 * text letter by letter would otherwise make a new one each time. They're
 * outside the heap, so the collector passes over them. */
static union {
    RvText text;
    char bytes[sizeof(RvText) + 8];
} rv_one_letter[128];

static inline RV rv_letter(unsigned char c) {
    RvText *t = &rv_one_letter[c].text;
    if (!t->len) {
        t->data[0] = (char)c;
        t->len = 1;
    }
    return rv_text_of(t);
}
#endif

static RV rv_text_n(const char *data, int64_t len) {
#ifndef RV_BOARD
    if (len == 1 && (unsigned char)data[0] < 128) return rv_letter((unsigned char)data[0]);
#endif
    RvText *t = rv_text_space(len);
    memcpy(t->data, data, (size_t)len);
    return rv_text_of(t);
}

static RV rv_text(const char *s) { return rv_text_n(s, (int64_t)strlen(s)); }

/* A growing buffer for building text. Short text stays in the buffer
 * itself; longer text moves to malloc'd memory. */
typedef struct {
    char *data;
    int64_t len, cap;
    char inline_data[120];
} RvBuf;

static void rv_buf_init(RvBuf *b) {
    b->cap = sizeof b->inline_data;
    b->len = 0;
    b->data = b->inline_data;
    b->data[0] = 0;
}

static void rv_buf_add(RvBuf *b, const char *s, int64_t n) {
    if (b->len + n + 1 > b->cap) {
        int64_t cap = b->cap;
        while (b->len + n + 1 > cap) cap *= 2;
        if (b->data == b->inline_data) {
            b->data = rv_malloc((size_t)cap);
            memcpy(b->data, b->inline_data, (size_t)b->len);
        } else {
            b->data = rv_malloc_realloc(b->data, (size_t)cap);
        }
        b->cap = cap;
    }
    memcpy(b->data + b->len, s, (size_t)n);
    b->len += n;
    b->data[b->len] = 0;
}

static void rv_buf_cstr(RvBuf *b, const char *s) { rv_buf_add(b, s, (int64_t)strlen(s)); }

static void rv_buf_free(RvBuf *b) {
    if (b->data != b->inline_data) free(b->data);
}

static RV rv_buf_done(RvBuf *b) {
    RV v = rv_text_n(b->data, b->len);
    rv_buf_free(b);
    return v;
}

/* Characters, not bytes: "héllo" has 5. */
static int64_t rv_utf8_count(const char *s, int64_t n) {
    /* Every byte but a letter's later ones (10xxxxxx) starts a letter. */
    int64_t later = 0, i = 0;
    for (; i + 8 <= n; i += 8) {
        uint64_t eight;
        memcpy(&eight, s + i, 8);
        if (!(eight & UINT64_C(0x8080808080808080))) continue; /* all plain */
        eight = eight >> 7 & ~(eight >> 6) & UINT64_C(0x0101010101010101);
        later += (int64_t)(eight * UINT64_C(0x0101010101010101) >> 56);
    }
    for (; i < n; i++) later += ((unsigned char)s[i] & 0xC0) == 0x80;
    /* The first byte always starts one, also in a file that isn't text, so
     * that cutting up any text never loses a byte. */
    if (n > 0 && ((unsigned char)s[0] & 0xC0) == 0x80) later--;
    return n - later;
}

/* Add one character, by its number, as UTF-8. */
static void rv_utf8_put(RvBuf *b, uint32_t c) {
    char out[4];
    int n;
    if (c < 0x80) { out[0] = (char)c; n = 1; }
    else if (c < 0x800) { out[0] = (char)(0xC0 | c >> 6); out[1] = (char)(0x80 | (c & 0x3F)); n = 2; }
    else if (c < 0x10000) { out[0] = (char)(0xE0 | c >> 12); out[1] = (char)(0x80 | ((c >> 6) & 0x3F)); out[2] = (char)(0x80 | (c & 0x3F)); n = 3; }
    else { out[0] = (char)(0xF0 | c >> 18); out[1] = (char)(0x80 | ((c >> 12) & 0x3F)); out[2] = (char)(0x80 | ((c >> 6) & 0x3F)); out[3] = (char)(0x80 | (c & 0x3F)); n = 4; }
    rv_buf_add(b, out, n);
}

/* The character at s, and how many bytes it takes: 0 if they aren't one,
 * as in a picture's bytes. */
static int rv_utf8_take(const char *s, int64_t n, uint32_t *code) {
    unsigned char c = n > 0 ? (unsigned char)s[0] : 0xFF;
    int size = c < 0x80 ? 1 : c >= 0xC2 && c < 0xE0 ? 2 : c >= 0xE0 && c < 0xF0 ? 3 : c >= 0xF0 && c < 0xF5 ? 4 : 0;
    if (size == 0 || size > n) return 0;
    uint32_t found = size == 1 ? c : c & (0x7Fu >> size);
    for (int i = 1; i < size; i++) {
        if (((unsigned char)s[i] & 0xC0) != 0x80) return 0;
        found = found << 6 | ((unsigned char)s[i] & 0x3F);
    }
    if ((size == 3 && (found < 0x800 || (found >= 0xD800 && found < 0xE000))) || (size == 4 && (found < 0x10000 || found > 0x10FFFF))) return 0;
    *code = found;
    return size;
}

/* The byte where character number `index` starts (index <= count). */
static int64_t rv_utf8_offset(const char *s, int64_t n, int64_t index) {
    int64_t seen = 0, i = 0;
    for (; i + 8 <= n && index - seen >= 8; i += 8) { /* plain letters, eight at a time */
        uint64_t eight;
        memcpy(&eight, s + i, 8);
        if (eight & UINT64_C(0x8080808080808080)) break;
        seen += 8;
    }
    for (; i < n; i++) {
        if (i == 0 || ((unsigned char)s[i] & 0xC0) != 0x80) {
            if (seen == index) return i;
            seen++;
        }
    }
    return n;
}

/* A loop over the positions of a long text would count its characters
 * again on every turn. So the texts looked into last are remembered: how
 * many characters they have, and where every 64th one starts. */
#define RV_COUNTED 4
#define RV_COUNTED_FROM 64 /* bytes: shorter texts are quick to count */
typedef struct {
    const RvText *text;
    int64_t len, count;
    int64_t *starts; /* where characters 0, 64, 128, ... start, if that was asked */
} RvCounted;
static RvCounted rv_counted[RV_COUNTED];
static int rv_counted_next;

/* Before a collection, which may give a text's place to another. */
static void rv_forget_counted(void) {
    for (int i = 0; i < RV_COUNTED; i++) {
        free(rv_counted[i].starts);
        rv_counted[i] = (RvCounted){NULL, 0, 0, NULL};
    }
}

static RvCounted *rv_count_text(const RvText *t) {
    for (int i = 0; i < RV_COUNTED; i++) {
        RvCounted *c = &rv_counted[i];
        if (c->text != t) continue;
        if (c->len == t->len) return c;
        /* It grew in place, by `name += ...`: count only what's new. */
        free(c->starts);
        c->starts = NULL;
        c->count = t->len > c->len && ((unsigned char)t->data[c->len] & 0xC0) != 0x80
                       ? c->count + rv_utf8_count(t->data + c->len, t->len - c->len)
                       : rv_utf8_count(t->data, t->len);
        c->len = t->len;
        return c;
    }
    RvCounted *c = &rv_counted[rv_counted_next++ % RV_COUNTED];
    free(c->starts);
    *c = (RvCounted){t, t->len, rv_utf8_count(t->data, t->len), NULL};
    return c;
}

/* How many characters a text has. */
static int64_t rv_letters(const RvText *t) {
    return t->len < RV_COUNTED_FROM ? rv_utf8_count(t->data, t->len) : rv_count_text(t)->count;
}

/* The byte where a text's character number `index` starts (index <= count). */
static int64_t rv_letter_at(const RvText *t, int64_t index) {
    if (t->len < RV_COUNTED_FROM) return rv_utf8_offset(t->data, t->len, index);
    RvCounted *c = rv_count_text(t);
    if (c->count == t->len) return index; /* a byte each */
    if (index >= c->count) return t->len;
    if (!c->starts) {
        c->starts = rv_malloc(sizeof(int64_t) * (size_t)(c->count / 64 + 1));
        int64_t seen = 0;
        for (int64_t i = 0; i < t->len; i++)
            if (i == 0 || ((unsigned char)t->data[i] & 0xC0) != 0x80) {
                if (seen % 64 == 0) c->starts[seen / 64] = i;
                seen++;
            }
    }
    int64_t at = c->starts[index / 64];
    for (int64_t left = index % 64; left > 0; left--)
        do at++;
        while (at < t->len && ((unsigned char)t->data[at] & 0xC0) == 0x80);
    return at;
}

/* --------------------------------------------------------------- numbers */

/* The shortest digits that read back as exactly `d` (d >= 0). Fills
 * `digits` (no point, no trailing zeros) and sets exp10 so the value is
 * 0.DIGITS x 10^exp10. */
static void rv_decimal_digits(double d, char *digits, int *exp10) {
    char buf[64];
    /* When 15 digits are enough, the shortest are those without the zeros
     * at their end. Only the very smallest numbers hold less than that. */
    for (int precision = d > 1e-290 ? 15 : 1; precision <= 17; precision++) {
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

/* The digits of n, ending just before `end`. Gives back where they start.
 * Written by hand: snprintf is slow enough to matter here. */
static char *rv_digits(char *end, uint64_t n) {
    do {
        *--end = (char)('0' + n % 10);
        n /= 10;
    } while (n);
    return end;
}

static const double rv_tens[] = {1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9};

/* `x` written with exactly `places` digits after the point, rounding half
 * up the way people do (2.675 -> 2.68). The rounding works on the shortest
 * digits that stand for x, so it matches what people see, not the tiny
 * binary error underneath. */
static void rv_fixed(RV x, int64_t places, RvBuf *out) {
    char digits[400];
    int exp10;
    bool negative;
    if (places > 300) places = 300;
    if (x.kind == RV_DECIMAL && places <= 9 && fabs(x.as.d) < 1e6) {
        /* The quick way, for all but the few that are too close to halfway
         * to tell. */
        double moved = fabs(x.as.d) * rv_tens[places], near = nearbyint(moved);
        if (moved < 1e9 && fabs(fabs(moved - near) - 0.5) > 1e-6) {
            char buf[40], *p = buf + sizeof buf;
            uint64_t kept = (uint64_t)near, whole = kept / (uint64_t)rv_tens[places], part = kept % (uint64_t)rv_tens[places];
            for (int64_t i = 0; i < places; i++, part /= 10) *--p = (char)('0' + part % 10);
            if (places > 0) *--p = '.';
            p = rv_digits(p, whole);
            if (x.as.d < 0 && kept > 0) *--p = '-';
            rv_buf_add(out, p, buf + sizeof buf - p);
            return;
        }
    }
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
    char *kept = rv_malloc((size_t)total + 2);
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

#ifdef __SIZEOF_INT128__
/* size x 10^places as the nearest whole number, exactly: half goes to the
 * even one, as printf has it. For a size below 1e15 and places up to 10. */
static uint64_t rv_moved(double size, int places) {
    int power;
    unsigned __int128 n = (uint64_t)ldexp(frexp(size, &power), 53); /* size is n x 2^(power - 53) */
    for (; places > 0; places--) n *= 10;
    int shift = 53 - power; /* at least 3, as size is below 2^50 */
    unsigned __int128 half = (unsigned __int128)1 << (shift - 1), rest = n & (half * 2 - 1);
    uint64_t whole = (uint64_t)(n >> shift);
    return rest > half || (rest == half && whole & 1) ? whole + 1 : whole;
}
#endif

/* The quick way to show nearly every decimal from 0.0001 up to 1e15, with
 * the same digits as the slow way in rv_show_number. Gives back where they
 * start in buf, or NULL when it can't be sure of them.
 *
 * It turns 12.5 into the whole number 125000000000, which has the digits,
 * and drops the zeros at the end. As long as there are no more than 15
 * digits, no shorter number is the same decimal. */
static char *rv_show_quick(double d, char buf[64]) {
    static const double tens[] = {1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10};
    double size = fabs(d);
    if (!(size >= 0.0001 && size < 1e15)) return NULL;
    int places = 10;
    while (size * tens[places] >= 1e15) places--;
    double moved = size * tens[places], whole = floor(moved + 0.5);
    uint64_t digits = (uint64_t)whole;
    if (places == 10) {
        /* Multiplying can be off by a tiny bit, which only matters when
         * it's about as close to the next whole number as to this one. */
        if (fabs(fabs(moved - whole) - 0.5) <= moved * 1.2e-16) return NULL;
    } else if (whole / tens[places] != size) {
        /* It takes more than 15 digits. Below 2^19 decimals are closer
         * together than 10 digits after the point can tell, so those are
         * the shortest. From there on 16 digits may do, and 17 always do. */
#ifdef __SIZEOF_INT128__
        if (size < 524288) places = 10;
        else places++;
        digits = rv_moved(size, places);
        if (size >= 524288) {
            if (digits > (uint64_t)1 << 53) return NULL;
            if ((double)digits / tens[places] != size) {
                places++;
                digits = rv_moved(size, places);
            }
        }
#else
        return NULL;
#endif
    }
    while (places > 0 && digits % 10 == 0) {
        digits /= 10;
        places--;
    }
    char *p = buf + 63;
    *p = 0;
    if (places > 0) {
        for (; places > 0; places--) {
            *--p = (char)('0' + digits % 10);
            digits /= 10;
        }
        *--p = '.';
    }
    p = rv_digits(p, digits);
    if (d < 0) *--p = '-';
    return p;
}

static void rv_show_number(RV v, RvBuf *b) {
    char buf[64];
    if (v.kind == RV_WHOLE) {
        char *end = buf + sizeof buf;
        char *p = rv_digits(end, v.as.i < 0 ? (uint64_t)0 - (uint64_t)v.as.i : (uint64_t)v.as.i);
        if (v.as.i < 0) *--p = '-';
        rv_buf_add(b, p, end - p);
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
        /* The shortest digits that read back as exactly d (see
         * rv_decimal_digits for why 15 come first). */
        for (int precision = 15; precision <= 17; precision++) {
            snprintf(buf, sizeof buf, "%.*g", precision, d);
            if (strtod(buf, NULL) == d) break;
        }
        rv_buf_cstr(b, buf);
        return;
    }
    const char *quick = rv_show_quick(d, buf);
    if (quick) {
        rv_buf_cstr(b, quick);
        return;
    }
    /* Round to 10 digits after the point, which hides tiny errors like
     * 0.30000000000000004, then use the shortest digits that stand for
     * exactly that number. Below 0.0001 it's the first 10 digits that
     * aren't 0 instead, so a small number is never shown as 0. */
    snprintf(buf, sizeof buf, fabs(d) < 0.0001 ? "%.9e" : "%.10f", d);
    double rounded = strtod(buf, NULL);
    /* From 2^19 up, 10 digits after the point are enough to say exactly d,
     * and the quick way has tried 15 digits in all. */
    int precision = fabs(d) >= 524288 ? 16 : 1;
    for (; precision <= 17; precision++) {
        snprintf(buf, sizeof buf, "%.*g", precision, rounded);
        if (strtod(buf, NULL) == rounded) break;
    }
    /* %g turns to 1.1e+02 once the digits run out; write ordinary sizes
     * with a point instead, like Python: 110, 0.0001. */
    int exponent = (int)floor(log10(fabs(rounded)));
    if (exponent >= -4 && exponent < 15) {
        int decimals = precision - 1 - exponent;
        snprintf(buf, sizeof buf, "%.*f", decimals > 0 ? decimals : 0, rounded);
    }
    rv_buf_cstr(b, buf);
}

/* The everyday case of each of these (whole numbers, decimals, a list and a
 * position inside it) is short and `inline`, so the C compiler can put it
 * right where it's used and work on numbers without a call. Everything
 * else is in a function of its own ending in _slow, kept out of the way. */

/* ---------------------------------------------------------------- lists */

static RvList *rv_list_new(int64_t cap) {
    RvList *l = rv_alloc(sizeof(RvList));
    l->len = 0;
    l->cap = cap < 4 ? 4 : cap;
    l->at.any = rv_alloc(sizeof(RV) * (size_t)l->cap);
    return l;
}

/* The bytes one item of this list takes. */
static size_t rv_item_size(const RvList *l) {
    return !l->packed ? sizeof(RV) : l->packed == RV_BOOL ? sizeof(bool) : sizeof(*l->at.number);
}

/* In a list with both kinds of number, each takes 8 bytes. A decimal is
 * there as it is. A whole number is put inside a "not a number": of all the
 * decimals that aren't a number, calculating only ever makes a few, so one
 * that starts with RV_WHOLE_MARK can stand for the whole number in its other
 * 48 bits. A list with a bigger whole number isn't packed. */
#define RV_WHOLE_MARK 0x7FFD
static inline bool rv_whole_is_short(int64_t i) { return i >= -((int64_t)1 << 47) && i < (int64_t)1 << 47; }
static inline int64_t rv_number_pack(RV v) {
    if (v.kind == RV_WHOLE) return (int64_t)(((uint64_t)RV_WHOLE_MARK << 48) | ((uint64_t)v.as.i & 0xFFFFFFFFFFFFULL));
    /* A decimal from outside that only looks like a whole number here. */
    if ((uint64_t)v.as.i >> 48 == RV_WHOLE_MARK) return (int64_t)0x7FF8000000000000LL;
    return v.as.i;
}
static inline RV rv_number_unpack(int64_t bits) {
    if ((uint64_t)bits >> 48 == RV_WHOLE_MARK) return rv_whole((int64_t)((uint64_t)bits << 16) >> 16);
    return (RV){.kind = RV_DECIMAL, .as.i = bits};
}

static inline RV rv_item(const RvList *l, int64_t i) {
    if (!l->packed) return l->at.any[i];
    if (l->packed == RV_BOOL) return rv_bool(l->at.yes[i]);
    if (l->packed == RV_NUMBERS) return rv_number_unpack(l->at.number[i].i);
    return (RV){.kind = (RvKind)l->packed, .as.i = l->at.number[i].i}; /* a decimal's bits too */
}

/* The items as RVs, for code that needs them side by side. A packed list
 * is turned back into an ordinary one first. */
static RV *rv_items(RvList *l) {
    if (l->packed) {
        RV *items = rv_alloc(sizeof(RV) * (size_t)l->cap);
        for (int64_t i = 0; i < l->len; i++) items[i] = rv_item(l, i);
        rv_free(l->at.any);
        l->at.any = items;
        l->packed = 0;
        l->mixed = true;
    }
    return l->at.any;
}

/* Put a value in a packed list of another kind. A list of one kind of
 * number that gets the other becomes a list of both, in the same place. */
static RV_SLOW void rv_put_slow(RvList *l, int64_t i, RV v) {
    if (l->packed == RV_NUMBERS && v.kind == RV_DECIMAL) {
        l->at.number[i].i = rv_number_pack(v);
        return;
    }
    bool numbers = rv_is_number(v) && l->packed != RV_BOOL && (v.kind == RV_DECIMAL || rv_whole_is_short(v.as.i));
    if (numbers && l->packed == RV_WHOLE)
        for (int64_t k = 0; k < l->len && numbers; k++) numbers = rv_whole_is_short(l->at.number[k].i);
    if (!numbers) {
        rv_items(l)[i] = v;
        return;
    }
    if (l->packed != RV_NUMBERS) {
        for (int64_t k = 0; k < l->len; k++) l->at.number[k].i = rv_number_pack(rv_item(l, k));
        l->packed = RV_NUMBERS;
    }
    l->at.number[i].i = rv_number_pack(v);
}

static inline void rv_put(RvList *l, int64_t i, RV v) {
    if (!l->packed) l->at.any[i] = v;
    else if (v.kind != l->packed) rv_put_slow(l, i, v);
    else if (v.kind == RV_BOOL) l->at.yes[i] = v.as.b;
    else l->at.number[i].i = v.as.i;
}

/* From how many items a list may be packed. A short one isn't worth it. */
#define RV_PACK_FROM 32

/* Make room for more items, and pack the list if it can be. */
static RV_SLOW void rv_list_grow(RvList *l) {
    void *old = l->at.any;
    l->cap *= 2;
    if (!l->packed && !l->mixed && l->len >= RV_PACK_FROM) {
        int kind = (int)l->at.any[0].kind;
        bool same = kind == RV_WHOLE || kind == RV_DECIMAL || kind == RV_BOOL;
        for (int64_t i = 1; i < l->len && same; i++) same = l->at.any[i].kind == kind;
        if (!same) {
            kind = RV_NUMBERS;
            same = true;
            for (int64_t i = 0; i < l->len && same; i++) {
                RV v = l->at.any[i];
                same = v.kind == RV_DECIMAL || (v.kind == RV_WHOLE && rv_whole_is_short(v.as.i));
            }
        }
        if (same) {
            RV *items = l->at.any;
            l->packed = (uint8_t)kind;
            l->at.any = rv_alloc_atomic(rv_item_size(l) * (size_t)l->cap);
            for (int64_t i = 0; i < l->len; i++) rv_put(l, i, items[i]);
            rv_free(items);
            return;
        }
    }
    size_t size = rv_item_size(l) * (size_t)l->cap;
    if (l->packed) {
        void *bigger = rv_gc_alloc_zero(size, true, false); /* numbers aren't looked through, so no zeros needed */
        memcpy(bigger, old, rv_item_size(l) * (size_t)l->len);
        l->at.any = bigger;
    } else {
        l->at.any = rv_realloc(old, size);
    }
    rv_free(old); /* only the list ever points at its items */
}

static void rv_list_push(RvList *l, RV v) {
    if (l->len == l->cap) rv_list_grow(l);
    rv_put(l, l->len, v);
    l->len++;
}

static RV rv_list_of(int64_t n, const RV *items) {
    RvList *l = rv_list_new(n);
    if (n) memcpy(l->at.any, items, sizeof(RV) * (size_t)n);
    l->len = n;
    return rv_list_value(l);
}

/* A new list of the n items from position `from` on. */
static RvList *rv_list_part(const RvList *l, int64_t from, int64_t n) {
    if (!l->packed) return rv_list_of(n, l->at.any + from).as.l;
    RvList *part = rv_alloc(sizeof(RvList));
    size_t size = rv_item_size(l);
    part->len = n;
    part->cap = n < 4 ? 4 : n;
    part->packed = l->packed;
    part->at.any = rv_gc_alloc_zero(size * (size_t)part->cap, true, false);
    memcpy(part->at.any, (const char *)l->at.any + size * (size_t)from, size * (size_t)n);
    return part;
}

static inline RV rv_list_at(RV list, int64_t i) { return rv_item(list.as.l, i); }

/* --------------------------------------------------------- dictionaries */

#define RV_LOCKED_FIX "if it needs to change, make it with var instead of let."

static inline RV rv_dict_value(RvDict *d) { RV v; v.kind = RV_DICT; v.as.dict = d; return v; }

/* Keys are values that can't change, so a key always finds its way back. */
static void rv_check_key(RV key, RvWhere w) {
    if (key.kind == RV_TEXT || rv_is_number(key) || key.kind == RV_BOOL || key.kind == RV_NOTHING) return;
    rv_stop(w, "use text or a number as the key.", "a dictionary's key can't be %s.", rv_type_name(key));
}

/* Stir every bit of x into every other (the splitmix64 finish), so keys
 * that differ only in a few bits still land far apart. */
static uint64_t rv_mix(uint64_t x) {
    x = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9ULL;
    x = (x ^ (x >> 27)) * 0x94D049BB133111EBULL;
    return x ^ (x >> 31);
}

/* Equal keys hash the same, so 1 and 1.0 are one key, as 1 == 1.0. */
static uint64_t rv_key_hash(RV key) {
    uint64_t h = 1469598103934665603ULL; /* FNV-1a */
    if (key.kind == RV_TEXT) {
        for (int64_t i = 0; i < key.as.t->len; i++) h = (h ^ (unsigned char)key.as.t->data[i]) * 1099511628211ULL;
        return rv_mix(h);
    }
    uint64_t bits = 0;
    if (key.kind == RV_DECIMAL && key.as.d == floor(key.as.d) && key.as.d >= -RV_PAST_WHOLE && key.as.d < RV_PAST_WHOLE) key = rv_whole((int64_t)key.as.d);
    if (key.kind == RV_WHOLE) bits = (uint64_t)key.as.i;
    else if (key.kind == RV_DECIMAL) memcpy(&bits, &key.as.d, sizeof bits);
    else if (key.kind == RV_BOOL) bits = key.as.b ? 2 : 1;
    return rv_mix(bits);
}

static void rv_dict_make_slots(RvDict *d) {
    d->nslots = RV_SMALL_DICT * 2;
    while (d->nslots < d->cap * 2) d->nslots *= 2;
    d->slots = rv_alloc_atomic(sizeof(int64_t) * (size_t)d->nslots); /* all 0 */
}

static RvDict *rv_dict_new(int64_t cap) {
    RvDict *d = rv_alloc(sizeof(RvDict));
    d->len = 0;
    d->dead = 0;
    d->cap = cap < 4 ? 4 : cap;
    d->keys = rv_alloc(sizeof(RV) * (size_t)d->cap);
    d->values = rv_alloc(sizeof(RV) * (size_t)d->cap);
    if (d->cap > RV_SMALL_DICT) rv_dict_make_slots(d);
    return d;
}

/* The slot for this key: the one holding it, or the empty one where it
 * would go. A slot holds a position in keys/values plus one, 0 when it's
 * empty, or -1 where a removed key was (looking goes on past those). */
static int64_t rv_dict_slot(const RvDict *d, RV key) {
    int64_t mask = d->nslots - 1, h = (int64_t)(rv_key_hash(key) & (uint64_t)mask);
    while (d->slots[h] && (d->slots[h] < 0 || !rv_equal(d->keys[d->slots[h] - 1 - d->gone], key))) h = (h + 1) & mask;
    return h;
}

/* Fill the slots again from the keys, after the dictionary grows or is tidied. */
static void rv_dict_reslot(RvDict *d) {
    if (!d->slots) return;
    memset(d->slots, 0, sizeof(int64_t) * (size_t)d->nslots);
    for (int64_t i = 0; i < d->len; i++) d->slots[rv_dict_slot(d, d->keys[i])] = i + 1 + d->gone;
}

/* Removing a key only marks its place, so removing is quick. Anything that
 * walks through the keys tidies first: the marked places are closed up,
 * keeping the order. When they're all at the front, as when the oldest key
 * is taken out again and again, they're only left behind. */
static RvDict *rv_tidy(RvDict *d) {
    if (d->dead == 0) return d;
    if (d->front == d->dead) {
        d->keys += d->front;
        d->values += d->front;
        d->len -= d->front;
        d->cap -= d->front;
        d->gone += d->front;
        d->front = d->dead = 0;
        return d;
    }
    int64_t kept = 0;
    RV *keys = d->lent ? rv_alloc(sizeof(RV) * (size_t)d->cap) : d->keys;
    for (int64_t i = 0; i < d->len; i++)
        if (d->values[i].kind != RV_UNSET) {
            keys[kept] = d->keys[i];
            d->values[kept] = d->values[i];
            kept++;
        }
    d->keys = keys;
    d->lent = false;
    d->len = kept;
    d->front = d->dead = 0;
    rv_dict_reslot(d);
    return d;
}

/* Where the key called `name` is, or -1. For `row.total`, whose name is
 * known when the program is built: it needs no text made for it. */
static int64_t rv_dict_find_name(const RvDict *d, const char *name) {
    int64_t len = (int64_t)strlen(name);
    if (!d->slots) {
        for (int64_t i = 0; i < d->len; i++) {
            RV key = d->keys[i];
            if (d->values[i].kind != RV_UNSET && key.kind == RV_TEXT && key.as.t->len == len && memcmp(key.as.t->data, name, (size_t)len) == 0)
                return i;
        }
        return -1;
    }
    int64_t mask = d->nslots - 1;
    uint64_t hash = 1469598103934665603ULL; /* as rv_key_hash does for text */
    for (int64_t i = 0; i < len; i++) hash = (hash ^ (unsigned char)name[i]) * 1099511628211ULL;
    for (int64_t h = (int64_t)(rv_mix(hash) & (uint64_t)mask); d->slots[h]; h = (h + 1) & mask) {
        if (d->slots[h] < 0) continue;
        RV key = d->keys[d->slots[h] - 1 - d->gone];
        if (key.kind == RV_TEXT && key.as.t->len == len && memcmp(key.as.t->data, name, (size_t)len) == 0)
            return d->slots[h] - 1 - d->gone;
    }
    return -1;
}

/* Where this key is in keys/values, or -1. */
static int64_t rv_dict_find(const RvDict *d, RV key) {
    if (!d->slots) {
        const RV *keys = d->keys;
        if (key.kind == RV_TEXT) {
            const RvText *t = key.as.t;
            for (int64_t i = 0; i < d->len; i++)
                if (keys[i].kind == RV_TEXT && d->values[i].kind != RV_UNSET &&
                    (keys[i].as.t == t || (keys[i].as.t->len == t->len && memcmp(keys[i].as.t->data, t->data, (size_t)t->len) == 0)))
                    return i;
            return -1;
        }
        for (int64_t i = 0; i < d->len; i++)
            if (d->values[i].kind != RV_UNSET && rv_equal(keys[i], key)) return i;
        return -1;
    }
    int64_t at = d->slots[rv_dict_slot(d, key)];
    return at ? at - 1 - d->gone : -1;
}

static void rv_dict_put(RvDict *d, RV key, RV value) {
    int64_t slot = 0;
    if (d->slots) {
        slot = rv_dict_slot(d, key);
        if (d->slots[slot]) {
            d->values[d->slots[slot] - 1 - d->gone] = value;
            return;
        }
    } else {
        int64_t at = rv_dict_find(d, key);
        if (at >= 0) {
            d->values[at] = value;
            return;
        }
    }
    if (d->len == d->cap && d->dead) {
        rv_tidy(d);
        if (d->slots) slot = rv_dict_slot(d, key);
    }
    if (d->len == d->cap) {
        RV *old_keys = d->keys, *old_values = d->values;
        int64_t *old_slots = d->slots;
        const bool alone = !d->lent && d->gone == 0;
        d->cap = d->cap < 2 ? 4 : d->cap * 2;
        d->keys = rv_alloc(sizeof(RV) * (size_t)d->cap);
        d->values = rv_alloc(sizeof(RV) * (size_t)d->cap);
        memcpy(d->keys, old_keys, sizeof(RV) * (size_t)d->len);
        memcpy(d->values, old_values, sizeof(RV) * (size_t)d->len);
        d->gone = 0;
        d->lent = false;
        if (d->cap > RV_SMALL_DICT) rv_dict_make_slots(d);
        else d->slots = NULL;
        if (alone) { /* only the dictionary points at these */
            rv_free(old_keys);
            rv_free(old_values);
        }
        rv_free(old_slots);
        rv_dict_reslot(d);
        if (d->slots) slot = rv_dict_slot(d, key);
    }
    d->keys[d->len] = key;
    d->values[d->len] = value;
    d->len++;
    if (d->slots) d->slots[slot] = d->len + d->gone;
}

/* `{"a": 1, "b": 2}`: keys and values side by side. A key written twice
 * keeps the last value, as it would if each were set in turn. */
static RV rv_dict_of(int64_t n, const RV *pairs, RvWhere w) {
    RvDict *d = rv_dict_new(n);
    for (int64_t i = 0; i < n; i++) {
        rv_check_key(pairs[2 * i], w);
        rv_dict_put(d, pairs[2 * i], pairs[2 * i + 1]);
    }
    return rv_dict_value(d);
}

static RvDict *rv_changeable_dict(RV target, RvWhere w) {
    if (!rv_may_change(&target.as.dict->locked, target.as.dict->copied)) rv_stop(w, RV_LOCKED_FIX, "this dictionary was made with let, so it can't change.");
    return target.as.dict;
}

/* A missing key stops the program, saying which keys there are. */
static void rv_no_key(RvDict *d, RV key, RvWhere w) {
    rv_tidy(d);
    if (d->len == 0) rv_stop(w, "use .get(key, default) when a key might be missing.",
                             "there's no key %s, because the dictionary is empty.", rv_brief(key));
    RvBuf b;
    rv_buf_init(&b);
    rv_buf_cstr(&b, "use .get(key, default) when a key might be missing. The keys are: ");
    for (int64_t i = 0; i < d->len && i < 8; i++) {
        if (i) rv_buf_cstr(&b, ", ");
        rv_buf_cstr(&b, rv_brief(d->keys[i]));
    }
    if (d->len > 8) rv_buf_cstr(&b, ", ...");
    rv_stop(w, rv_buf_done(&b).as.t->data, "there's no key %s in this dictionary.", rv_brief(key));
}

static RV rv_dict_get(RV dict, RV key, RvWhere w) {
    rv_check_key(key, w);
    int64_t at = rv_dict_find(dict.as.dict, key);
    if (at < 0) rv_no_key(dict.as.dict, key, w);
    return dict.as.dict->values[at];
}

static RV rv_dict_remove(RV dict, RV key, RvWhere w) {
    RvDict *d = rv_changeable_dict(dict, w);
    rv_check_key(key, w);
    int64_t at = rv_dict_find(d, key);
    if (at < 0) rv_no_key(d, key, w);
    if (d->slots) d->slots[rv_dict_slot(d, key)] = -1;
    d->values[at] = rv_unset();
    if (at == d->front)
        while (d->front < d->len && d->values[d->front].kind == RV_UNSET) d->front++;
    if (++d->dead > d->len / 2) rv_tidy(d); /* don't let the marks pile up */
    return rv_nothing();
}

/* ---------------------------------------------------------------- showing */

/* Text inside a list or dictionary is shown the way it's written in Rove,
 * in quotes, with \" \\ \n \t \r and \u{...} for what can't be seen, so
 * ["a, b"] and ["a", "b"] look different. */
static void rv_show_quoted(RvBuf *b, const char *s, int64_t n) {
    rv_buf_cstr(b, "\"");
    for (int64_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        switch (c) {
        case '"': rv_buf_cstr(b, "\\\""); break;
        case '\\': rv_buf_cstr(b, "\\\\"); break;
        case '\n': rv_buf_cstr(b, "\\n"); break;
        case '\t': rv_buf_cstr(b, "\\t"); break;
        case '\r': rv_buf_cstr(b, "\\r"); break;
        default:
            if (c < 32 || c == 127) {
                char esc[16];
                snprintf(esc, sizeof esc, "\\u{%x}", c);
                rv_buf_cstr(b, esc);
            } else {
                rv_buf_add(b, s + i, 1);
            }
        }
    }
    rv_buf_cstr(b, "\"");
}

static void rv_show_into(RvBuf *b, RV v, bool inside) {
    switch (v.kind) {
    case RV_UNSET:
    case RV_NOTHING: rv_buf_cstr(b, "nothing"); break;
    case RV_BOOL: rv_buf_cstr(b, v.as.b ? "true" : "false"); break;
    case RV_WHOLE:
    case RV_DECIMAL: rv_show_number(v, b); break;
    case RV_TEXT:
        if (inside) rv_show_quoted(b, v.as.t->data, v.as.t->len);
        else rv_buf_add(b, v.as.t->data, v.as.t->len);
        break;
    case RV_LIST: {
        /* A list that holds itself is shown as [...] the second time. */
        static RvList **showing = NULL;
        static size_t depth = 0, cap = 0;
        for (size_t i = 0; i < depth; i++)
            if (showing[i] == v.as.l) {
                rv_buf_cstr(b, "[...]");
                return;
            }
        if (depth == cap) {
            cap = cap ? cap * 2 : 16;
            showing = rv_malloc_realloc(showing, cap * sizeof *showing);
        }
        showing[depth++] = v.as.l;
        rv_buf_cstr(b, "[");
        for (int64_t i = 0; i < v.as.l->len; i++) {
            if (i) rv_buf_cstr(b, ", ");
            rv_show_into(b, rv_item(v.as.l, i), true);
        }
        rv_buf_cstr(b, "]");
        depth--;
        break;
    }
    case RV_DICT: {
        /* Like a list, a dictionary that holds itself is shown as {...}. */
        static RvDict **showing_d = NULL;
        static size_t depth_d = 0, cap_d = 0;
        for (size_t i = 0; i < depth_d; i++)
            if (showing_d[i] == v.as.dict) {
                rv_buf_cstr(b, "{...}");
                return;
            }
        if (depth_d == cap_d) {
            cap_d = cap_d ? cap_d * 2 : 16;
            showing_d = rv_malloc_realloc(showing_d, cap_d * sizeof *showing_d);
        }
        showing_d[depth_d++] = v.as.dict;
        rv_buf_cstr(b, "{");
        rv_tidy(v.as.dict);
        for (int64_t i = 0; i < v.as.dict->len; i++) {
            if (i) rv_buf_cstr(b, ", ");
            rv_show_into(b, v.as.dict->keys[i], true);
            rv_buf_cstr(b, ": ");
            rv_show_into(b, v.as.dict->values[i], true);
        }
        rv_buf_cstr(b, "}");
        depth_d--;
        break;
    }
    case RV_RESULT:
        rv_buf_cstr(b, v.as.res->ok ? "ok(" : "err(");
        rv_show_into(b, v.as.res->value, true);
        rv_buf_cstr(b, ")");
        break;
    case RV_RECORD: {
        const RvType *t = v.as.r->type;
        static RvRecord **showing_r = NULL;
        static size_t depth_r = 0, cap_r = 0;
        for (size_t i = 0; i < depth_r; i++)
            if (showing_r[i] == v.as.r) {
                rv_buf_cstr(b, t->name);
                rv_buf_cstr(b, "(...)");
                return;
            }
        if (depth_r == cap_r) {
            cap_r = cap_r ? cap_r * 2 : 16;
            showing_r = rv_malloc_realloc(showing_r, cap_r * sizeof *showing_r);
        }
        showing_r[depth_r++] = v.as.r;
        rv_buf_cstr(b, t->name);
        rv_buf_cstr(b, "(");
        for (int i = 0; i < t->nfields; i++) {
            if (i) rv_buf_cstr(b, ", ");
            rv_buf_cstr(b, t->fields[i]);
            rv_buf_cstr(b, ": ");
            rv_show_into(b, v.as.r->fields[i], true);
        }
        rv_buf_cstr(b, ")");
        depth_r--;
        break;
    }
    case RV_FUNC:
        rv_buf_cstr(b, v.as.f->builtin ? "<built-in " : "<fn ");
        rv_buf_cstr(b, v.as.f->name);
        rv_buf_cstr(b, ">");
        break;
    case RV_POINTER:
    case RV_OWNED: {
        char at[40];
        snprintf(at, sizeof at, "<C pointer %p>", v.kind == RV_OWNED ? v.as.own->p : v.as.p);
        rv_buf_cstr(b, at);
        break;
    }
    case RV_TASK: rv_buf_cstr(b, "<task>"); break;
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
    if (t.as.t->len > 60) {
        int64_t cut = 57;
        while (((unsigned char)t.as.t->data[cut] & 0xC0) == 0x80) cut--; /* not in the middle of a letter */
        strcpy(t.as.t->data + cut, "...");
    }
    return t.as.t->data;
}

/* Text for the system, which takes a \u{0} for the end: "a.txt\u{0}.png"
 * would quietly be a.txt. Stop instead. `what` is like "a path". */
static const char *rv_uncut_text(RV v, const char *what, RvWhere w) {
    if (memchr(v.as.t->data, 0, (size_t)v.as.t->len))
        rv_stop(w, "take it out first, like t.replace(\"\\u{0}\", \"\"), or refuse the text.",
                "%s can't have the character \\u{0} in it, but this one is %s.", what, rv_brief(v));
    return v.as.t->data;
}

/* ------------------------------------------------------------- calling C */

/* A `c fn` line says which C type each value is. These turn a Rove value
 * into that C type, stopping with a clear message when it doesn't fit,
 * and turn what C gives back into a Rove value. `what` names the value,
 * like "pin in gpioWrite", for the message. */

/* `extern int rv_c_fn_abs(int) RV_C_SYMBOL(abs);` declares C's abs under
 * another name, so it can't clash with a declaration in a C header. */
#define RV_STRING2(x) #x
#define RV_STRING(x) RV_STRING2(x)
#define RV_C_SYMBOL(name) __asm__(RV_STRING(__USER_LABEL_PREFIX__) #name)

static int64_t rv_c_whole(RV v, int64_t lo, int64_t hi, const char *c_type, const char *what, RvWhere w) {
    if (v.kind == RV_DECIMAL && v.as.d == (double)(int64_t)v.as.d) v = rv_whole((int64_t)v.as.d);
    if (v.kind != RV_WHOLE)
        rv_stop(w, NULL, "%s is a C %s, which needs a whole number, but got %s.", what, c_type, rv_brief(v));
    if (v.as.i < lo || v.as.i > hi)
        rv_stop(w, NULL, "%s is a C %s, which holds %lld to %lld, but got %lld.", what, c_type, (long long)lo,
                (long long)hi, (long long)v.as.i);
    return v.as.i;
}

/* uint holds up to 4294967295, which an int64 holds too. */
#define rv_c_int(v, what, w) ((int)rv_c_whole((v), INT32_MIN, INT32_MAX, "int", (what), (w)))
#define rv_c_long(v, what, w) ((long)rv_c_whole((v), LONG_MIN, LONG_MAX, "long", (what), (w)))
#define rv_c_int64(v, what, w) ((int64_t)rv_c_whole((v), INT64_MIN, INT64_MAX, "int64", (what), (w)))
#define rv_c_uint(v, what, w) ((unsigned)rv_c_whole((v), 0, UINT32_MAX, "uint", (what), (w)))
#define rv_c_uint8(v, what, w) ((uint8_t)rv_c_whole((v), 0, 255, "uint8", (what), (w)))

static double rv_c_double(RV v, const char *what, RvWhere w) {
    if (v.kind == RV_WHOLE) return (double)v.as.i;
    if (v.kind != RV_DECIMAL) rv_stop(w, NULL, "%s needs a number, but got %s.", what, rv_brief(v));
    return v.as.d;
}
#define rv_c_float(v, what, w) ((float)rv_c_double((v), (what), (w)))

static bool rv_c_bool(RV v, const char *what, RvWhere w) {
    if (v.kind != RV_BOOL) rv_stop(w, NULL, "%s needs true or false, but got %s.", what, rv_brief(v));
    return v.as.b;
}

/* The C function only reads the text; it must not keep it. */
static const char *rv_c_text(RV v, const char *what, RvWhere w) {
    if (v.kind != RV_TEXT) rv_stop(w, NULL, "%s needs text, but got %s.", what, rv_brief(v));
    return rv_uncut_text(v, what, w); /* C would stop reading at a zero */
}

/* Text that's given with its size, so C can read past a zero. */
static const char *rv_c_sized_text(RV v, const char *what, RvWhere w) {
    if (v.kind != RV_TEXT) rv_stop(w, NULL, "%s needs text, but got %s.", what, rv_brief(v));
    return v.as.t->data;
}

static void *rv_c_pointer(RV v, const char *what, RvWhere w) {
    if (v.kind == RV_NOTHING) return NULL;
    if (v.kind == RV_OWNED) {
        if (!v.as.own->p) rv_stop(w, NULL, "%s needs a C pointer, but this one was already freed.", what);
        return v.as.own->p;
    }
    if (v.kind != RV_POINTER)
        rv_stop(w, NULL, "%s needs a C pointer (something a C function gave back), but got %s.", what, rv_brief(v));
    return v.as.p;
}

static inline RV rv_from_c_whole(int64_t i) { return rv_whole(i); }
static inline RV rv_from_c_double(double d) { return rv_decimal(d); }
static inline RV rv_from_c_bool(bool b) { return rv_bool(b); }
static inline RV rv_from_c_text(const char *s) { return s ? rv_text(s) : rv_nothing(); }
static inline RV rv_from_c_pointer(void *p) {
    if (!p) return rv_nothing();
    RV v;
    v.kind = RV_POINTER;
    v.as.p = p;
    return v;
}

/* A pointer from a `c fn` line with `<free: ...>`. */
static RV rv_from_c_owned(void *p, void (*free_it)(void *)) {
    if (!p) return rv_nothing();
    RV v;
    v.kind = RV_OWNED;
    v.as.own = rv_own(p, free_it);
    return v;
}

/* The program frees the pointer itself, so the collector mustn't. */
static void *rv_c_give_up(RV v, const char *what, RvWhere w) {
    void *p = rv_c_pointer(v, what, w);
    if (v.kind == RV_OWNED) v.as.own->p = NULL;
    return p;
}

/* C++. A `cpp fn` line is called through a small bridge function that Rove
 * writes in C++ (the part after the rove-cpp-bridge mark), because C can't
 * call C++ names, methods or overloads itself. When the C++ code throws an
 * exception, or a method is called on nothing, the bridge can't stop the
 * program from inside C++, so it leaves a note here, and the Rove code
 * that called it stops with a report pointing at the call. */
static int rv_cpp_trouble = 0; /* 1: it threw, 2: a method was called on nothing */
static char rv_cpp_said[400];

void rv_cpp_trouble_note(int trouble, const char *said) {
    rv_cpp_trouble = trouble;
    rv_cpp_said[0] = 0;
    if (said) snprintf(rv_cpp_said, sizeof rv_cpp_said, "%s", said);
}

static RV rv_cpp_checked(RV v, const char *name, RvWhere w) {
    if (!rv_cpp_trouble) return v;
    int trouble = rv_cpp_trouble;
    rv_cpp_trouble = 0;
    if (trouble == 2)
        rv_stop(w, "make the object first, with its .new function, and check it isn't nothing.",
                "%s was called on nothing, not a C++ object.", name);
    if (rv_cpp_said[0]) rv_stop(w, NULL, "the C++ code in %s failed: %s", name, rv_cpp_said);
    rv_stop(w, NULL, "the C++ code in %s failed, without saying why (it threw something that isn't a std::exception).", name);
    return v;
}

/* ------------------------------------------------------------ arithmetic */

static inline bool rv_truthy(RV v) {
    switch (v.kind) {
    case RV_BOOL: return v.as.b;
    case RV_WHOLE: return v.as.i != 0;
    case RV_DECIMAL: return v.as.d != 0;
    case RV_TEXT: return v.as.t->len != 0;
    case RV_LIST: return v.as.l->len != 0;
    case RV_DICT: return v.as.dict->len - v.as.dict->dead != 0;
    case RV_RESULT: return v.as.res->ok;
    case RV_FUNC:
    case RV_TASK:
    case RV_RECORD: return true;
    case RV_POINTER: return v.as.p != NULL;
    case RV_OWNED: return v.as.own->p != NULL;
    default: return false;
    }
}

static RV_RARE void rv_too_big(RvWhere w) {
    rv_stop(w, "if you need bigger numbers, use a decimal, like 1.0 * x.",
            "this number got too big for a whole number (the most is 9223372036854775807).");
}

/* `a + b` where a or b is made from a type that says what + does to it,
 * with a line like `+ = plus`. False when neither is. */
static bool rv_by_type(char op, RV a, RV b, RvWhere w, RV *answer) {
    const char *all = "+-*/%";
    int at = (int)(strchr(all, op) - all);
    RV both[2] = {a, b};
    for (int i = 0; i < 2; i++) {
        if (both[i].kind != RV_RECORD) continue;
        const RvCode *operators = both[i].as.r->type->operators;
        if (!operators || !operators[at]) continue;
        rv_library_call(w);
        *answer = operators[at](NULL, 2, both, NULL);
        rv_library_return();
        return true;
    }
    return false;
}

/* - * / or % with something that isn't a number: a type that says what to
 * do, or a mistake. */
static RV_RARE RV rv_not_numbers(char op, RV a, RV b, RvWhere w) {
    /* The translator defines RV_OPERATORS when a type in the program has
     * operators. Without any, this can only stop, and the C compiler makes
     * everyday sums a good deal faster when it can see that. */
#ifdef RV_OPERATORS
    RV answer;
    if (rv_by_type(op, a, b, w, &answer)) return answer;
#endif
    const char *words = op == '-'   ? "subtract"
                        : op == '*' ? "multiply"
                        : op == '/' ? "divide"
                                    : "find the remainder of";
    rv_stop(w, NULL, "I can only %s numbers, but got %s and %s.", words, rv_type_name(a), rv_type_name(b));
    return rv_nothing();
}

static RV_SLOW RV rv_add_slow(RV a, RV b, RvWhere w) {
    if (a.kind == RV_TEXT && b.kind == RV_TEXT) {
        /* Copied once, straight into the new text. */
        int64_t la = a.as.t->len, lb = b.as.t->len;
        if (lb == 0) return a;
        if (la == 0) return b;
        RvText *t = rv_text_space(la + lb);
        memcpy(t->data, a.as.t->data, (size_t)la);
        memcpy(t->data + la, b.as.t->data, (size_t)lb);
        return rv_text_of(t);
    }
    if (a.kind == RV_LIST && b.kind == RV_LIST) {
        RvList *l = rv_list_new(a.as.l->len + b.as.l->len);
        for (int64_t i = 0; i < a.as.l->len; i++) rv_list_push(l, rv_item(a.as.l, i));
        for (int64_t i = 0; i < b.as.l->len; i++) rv_list_push(l, rv_item(b.as.l, i));
        return rv_list_value(l);
    }
    if (a.kind == RV_DICT && b.kind == RV_DICT) {
        /* Both together; where a key is in both, the second one's value. */
        RvDict *d = rv_dict_new(a.as.dict->len + b.as.dict->len);
        for (int which = 0; which < 2; which++) {
            RvDict *from = rv_tidy((which ? b : a).as.dict);
            for (int64_t i = 0; i < from->len; i++) rv_dict_put(d, from->keys[i], from->values[i]);
        }
        return rv_dict_value(d);
    }
    RV answer;
    if (rv_by_type('+', a, b, w, &answer)) return answer;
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
    if (RV_LIKELY(a.kind == RV_DECIMAL && b.kind == RV_DECIMAL)) return rv_decimal(a.as.d + b.as.d);
    if (rv_is_number(a) && rv_is_number(b)) return rv_decimal(rv_as_double(a) + rv_as_double(b));
    return rv_add_slow(a, b, w);
}

/* `name += value`. Adding text to the end of text normally makes a whole
 * new copy, so a loop that builds a long text a piece at a time would copy
 * it again on every turn. Instead, text made here keeps spare room after
 * its end, and the next `name += ...` fills that room in place.
 *
 * That's only safe while nothing but this variable holds the text. So the
 * compiler wraps every other read of a variable that is added to like this
 * in rv_shared, which takes the room away: anyone else who got the text
 * keeps exactly what they saw, and the next += makes a fresh copy. */
static RV_SLOW RV rv_add_text_to(RV a, RV b) {
    RvText *t = a.as.t;
    int64_t la = t->len, lb = b.as.t->len;
    if (lb == 0) return a;
    if (t->room >= lb) {
        memcpy(t->data + la, b.as.t->data, (size_t)lb);
        t->len = la + lb;
        t->room -= lb;
        t->data[t->len] = 0;
        return a;
    }
    if (la + lb > INT64_MAX / 2) rv_out_of_memory();
    int64_t len = la + lb;
#ifdef RV_BOARD
    int64_t cap = len + len / 4 + 16; /* less spare room: memory is tight */
#else
    int64_t cap = len < 32 ? 64 : len * 2;
#endif
    RvText *n = rv_gc_alloc_zero(sizeof(RvText) + (size_t)cap + 1, true, false);
    memcpy(n->data, t->data, (size_t)la);
    memcpy(n->data + la, b.as.t->data, (size_t)lb);
    n->len = len;
    n->room = cap - len;
    n->data[len] = 0;
    return rv_text_of(n);
}

/* The same for lists and dictionaries: `own` is the room. */
static RV_SLOW void rv_add_items_to(RV *place, RV b, RvWhere w) {
    if (place->kind == RV_LIST && b.kind == RV_LIST && place->as.l->own && place->as.l != b.as.l) {
        for (int64_t i = 0; i < b.as.l->len; i++) rv_list_push(place->as.l, rv_item(b.as.l, i));
        return;
    }
    if (place->kind == RV_DICT && b.kind == RV_DICT && place->as.dict->own && place->as.dict != b.as.dict) {
        RvDict *from = rv_tidy(b.as.dict);
        for (int64_t i = 0; i < from->len; i++) rv_dict_put(place->as.dict, from->keys[i], from->values[i]);
        return;
    }
    *place = rv_add(*place, b, w);
    if (place->kind == RV_LIST && b.kind == RV_LIST) place->as.l->own = true;
    if (place->kind == RV_DICT && b.kind == RV_DICT) place->as.dict->own = true;
}

static inline void rv_add_to(RV *place, RV b, RvWhere w) {
    if (RV_LIKELY(place->kind == RV_DECIMAL && b.kind == RV_DECIMAL)) *place = rv_decimal(place->as.d + b.as.d);
    else if (place->kind == RV_TEXT && b.kind == RV_TEXT) *place = rv_add_text_to(*place, b);
    else if (place->kind == RV_LIST || place->kind == RV_DICT) rv_add_items_to(place, b, w);
    else *place = rv_add(*place, b, w);
}

static inline RV rv_shared(RV v) {
    if (v.kind == RV_TEXT && v.as.t->room) v.as.t->room = 0;
    else if (v.kind == RV_LIST && v.as.l->own) v.as.l->own = false;
    else if (v.kind == RV_DICT && v.as.dict->own) v.as.dict->own = false;
    return v;
}

static inline RV rv_sub(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        int64_t r;
        if (__builtin_sub_overflow(a.as.i, b.as.i, &r)) rv_too_big(w);
        return rv_whole(r);
    }
    if (RV_LIKELY(a.kind == RV_DECIMAL && b.kind == RV_DECIMAL)) return rv_decimal(a.as.d - b.as.d);
    if (!rv_is_number(a) || !rv_is_number(b)) return rv_not_numbers('-', a, b, w);
    return rv_decimal(rv_as_double(a) - rv_as_double(b));
}

static inline RV rv_mul(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        int64_t r;
        if (__builtin_mul_overflow(a.as.i, b.as.i, &r)) rv_too_big(w);
        return rv_whole(r);
    }
    if (RV_LIKELY(a.kind == RV_DECIMAL && b.kind == RV_DECIMAL)) return rv_decimal(a.as.d * b.as.d);
    if (!rv_is_number(a) || !rv_is_number(b)) return rv_not_numbers('*', a, b, w);
    return rv_decimal(rv_as_double(a) * rv_as_double(b));
}

/* 7 / 2 is 3.5, and 6 / 2 is the whole number 3. */
static RV_SLOW RV rv_div_slow(RV a, RV b, RvWhere w) {
    if (!rv_is_number(a) || !rv_is_number(b)) return rv_not_numbers('/', a, b, w);
    if (rv_as_double(b) == 0) rv_stop(w, NULL, "I can't divide by zero.");
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) {
        if (b.as.i == -1 && a.as.i == INT64_MIN) rv_too_big(w);
        if (a.as.i % b.as.i == 0) return rv_whole(a.as.i / b.as.i);
        return rv_decimal((double)a.as.i / (double)b.as.i);
    }
    return rv_decimal(rv_as_double(a) / rv_as_double(b));
}
static inline RV rv_div(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE && b.as.i > 0) {
        int64_t q = a.as.i / b.as.i;
        if (q * b.as.i == a.as.i) return rv_whole(q);
        return rv_decimal((double)a.as.i / (double)b.as.i);
    }
    if (a.kind == RV_DECIMAL && b.kind == RV_DECIMAL && b.as.d != 0) return rv_decimal(a.as.d / b.as.d);
    return rv_div_slow(a, b, w);
}

/* The remainder takes the sign of the divisor: -7 % 3 is 2. */
static RV_SLOW RV rv_rem_slow(RV a, RV b, RvWhere w) {
    if (!rv_is_number(a) || !rv_is_number(b)) return rv_not_numbers('%', a, b, w);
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

static inline RV rv_rem(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE && b.as.i > 0) {
        int64_t r = a.as.i % b.as.i;
        return rv_whole(r < 0 ? r + b.as.i : r);
    }
    return rv_rem_slow(a, b, w);
}

static inline RV rv_neg(RV a, RvWhere w) {
    if (a.kind == RV_WHOLE) {
        if (a.as.i == INT64_MIN) rv_too_big(w);
        return rv_whole(-a.as.i);
    }
    if (a.kind == RV_DECIMAL) return rv_decimal(-a.as.d);
    RV answer;
    if (rv_by_type('-', rv_whole(0), a, w, &answer)) return answer;
    rv_stop(w, NULL, "I can't make %s negative.", rv_type_name(a));
    return rv_nothing();
}

static bool rv_equal_slow(RV a, RV b);
static inline bool rv_equal(RV a, RV b) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return a.as.i == b.as.i;
    /* Most text that differs has another length, or another first letter. */
    if (a.kind == RV_TEXT && b.kind == RV_TEXT) {
        if (a.as.t == b.as.t) return true;
        int64_t len = a.as.t->len;
        return len == b.as.t->len && a.as.t->data[0] == b.as.t->data[0] &&
               memcmp(a.as.t->data, b.as.t->data, (size_t)len) == 0;
    }
    return rv_equal_slow(a, b);
}

/* Pairs of values already being compared, far down inside each other. A
 * list that holds itself would be compared for ever otherwise. Two values
 * are equal when no pair inside them differs, so a pair met before needs no
 * second look. */
typedef struct {
    const void **seen; /* a, b, a, b, ... with NULL for an empty place */
    size_t cap, used;
} RvPairsSeen;

/* From how deep the pairs are kept: ordinary values never get there. */
#define RV_DEEP_EQUAL 100

static size_t rv_pair_place(const RvPairsSeen *p, const void *a, const void *b) {
    size_t h = (((size_t)(uintptr_t)a >> 4) * 31 + ((size_t)(uintptr_t)b >> 4)) * (size_t)2654435761u;
    size_t at = (h ^ (h >> 15)) & (p->cap - 1);
    while (p->seen[at * 2] && (p->seen[at * 2] != a || p->seen[at * 2 + 1] != b)) at = (at + 1) & (p->cap - 1);
    return at * 2;
}

/* True if this pair was met before; otherwise it's kept when `keep`. */
static bool rv_pair_seen(RvPairsSeen *p, const void *a, const void *b, bool keep) {
    if (p->cap) {
        size_t at = rv_pair_place(p, a, b);
        if (p->seen[at]) return true;
        if (!keep) return false;
    } else if (!keep) return false;
    if (p->used * 2 >= p->cap) {
        RvPairsSeen bigger = {NULL, p->cap ? p->cap * 2 : 256, p->used};
        bigger.seen = calloc(bigger.cap * 2, sizeof *bigger.seen);
        if (!bigger.seen) rv_out_of_memory();
        for (size_t i = 0; i < p->cap; i++) {
            if (!p->seen[i * 2]) continue;
            size_t at = rv_pair_place(&bigger, p->seen[i * 2], p->seen[i * 2 + 1]);
            bigger.seen[at] = p->seen[i * 2];
            bigger.seen[at + 1] = p->seen[i * 2 + 1];
        }
        free(p->seen);
        *p = bigger;
    }
    size_t at = rv_pair_place(p, a, b);
    p->seen[at] = a;
    p->seen[at + 1] = b;
    p->used++;
    return false;
}

static bool rv_equal_inside(RV a, RV b, RvPairsSeen *seen, int depth) {
    if (rv_is_number(a) && rv_is_number(b)) {
        if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return a.as.i == b.as.i;
        if (a.kind != b.kind) return a.kind == RV_WHOLE ? rv_same_number(a.as.i, b.as.d) : rv_same_number(b.as.i, a.as.d);
        return a.as.d == b.as.d;
    }
    if (a.kind != b.kind) return false;
    if (depth > RV_DEEP_EQUAL || seen->cap) {
        const void *x = a.kind == RV_LIST ? (void *)a.as.l : a.kind == RV_DICT ? (void *)a.as.dict : a.kind == RV_RECORD ? (void *)a.as.r : NULL;
        const void *y = b.kind == RV_LIST ? (void *)b.as.l : b.kind == RV_DICT ? (void *)b.as.dict : b.kind == RV_RECORD ? (void *)b.as.r : NULL;
        if (x && rv_pair_seen(seen, x, y, depth > RV_DEEP_EQUAL)) return true;
    }
    switch (a.kind) {
    case RV_TEXT: return rv_equal(a, b);
    case RV_BOOL: return a.as.b == b.as.b;
    case RV_LIST:
        if (a.as.l->len != b.as.l->len) return false;
        for (int64_t i = 0; i < a.as.l->len; i++)
            if (!rv_equal_inside(rv_item(a.as.l, i), rv_item(b.as.l, i), seen, depth + 1)) return false;
        return true;
    case RV_DICT:
        if (rv_tidy(a.as.dict)->len != rv_tidy(b.as.dict)->len) return false;
        for (int64_t i = 0; i < a.as.dict->len; i++) {
            int64_t at = rv_dict_find(b.as.dict, a.as.dict->keys[i]);
            if (at < 0 || !rv_equal_inside(a.as.dict->values[i], b.as.dict->values[at], seen, depth + 1)) return false;
        }
        return true;
    case RV_RESULT: return a.as.res->ok == b.as.res->ok && rv_equal_inside(a.as.res->value, b.as.res->value, seen, depth + 1);
    case RV_FUNC: return a.as.f == b.as.f;
    case RV_POINTER: return a.as.p == b.as.p;
    case RV_OWNED: return a.as.own == b.as.own;
    case RV_TASK: return a.as.task == b.as.task;
    case RV_RECORD:
        if (a.as.r->type != b.as.r->type) return false;
        for (int i = 0; i < a.as.r->type->nfields; i++)
            if (!rv_equal_inside(a.as.r->fields[i], b.as.r->fields[i], seen, depth + 1)) return false;
        return true;
    default: return true;
    }
}

static bool rv_equal_slow(RV a, RV b) {
    RvPairsSeen seen = {NULL, 0, 0};
    bool same = rv_equal_inside(a, b, &seen, 0);
    free(seen.seen);
    return same;
}

/* Compare two values for ordering. Sets *ok to false if they can't be
 * compared (different kinds, or kinds without an order). Lists more than
 * RV_DEEP_ORDER deep have none: one of them holds itself. */
#define RV_DEEP_ORDER 1000
static int rv_order_inside(RV a, RV b, bool *ok, int depth) {
    *ok = true;
    if (rv_is_number(a) && rv_is_number(b)) {
        if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return (a.as.i > b.as.i) - (a.as.i < b.as.i);
        double x = rv_as_double(a), y = rv_as_double(b);
        /* nan has no place among numbers, but a sort has to put it
         * somewhere: after all of them. */
        if (x != x || y != y) return (x != x) - (y != y);
        if (x == y && a.kind != b.kind) /* the same as decimals: maybe not exactly */
            return a.kind == RV_WHOLE ? rv_whole_order(a.as.i, y) : -rv_whole_order(b.as.i, x);
        return (x > y) - (x < y);
    }
    if (a.kind == RV_TEXT && b.kind == RV_TEXT) {
        int64_t n = a.as.t->len < b.as.t->len ? a.as.t->len : b.as.t->len;
        int c = memcmp(a.as.t->data, b.as.t->data, (size_t)n);
        if (c) return c < 0 ? -1 : 1;
        return (a.as.t->len > b.as.t->len) - (a.as.t->len < b.as.t->len);
    }
    if (a.kind == RV_LIST && b.kind == RV_LIST && depth < RV_DEEP_ORDER) {
        int64_t n = a.as.l->len < b.as.l->len ? a.as.l->len : b.as.l->len;
        for (int64_t i = 0; i < n; i++) {
            if (rv_equal(rv_item(a.as.l, i), rv_item(b.as.l, i))) continue;
            return rv_order_inside(rv_item(a.as.l, i), rv_item(b.as.l, i), ok, depth + 1);
        }
        return (a.as.l->len > b.as.l->len) - (a.as.l->len < b.as.l->len);
    }
    *ok = false;
    return 0;
}

static int rv_order(RV a, RV b, bool *ok) { return rv_order_inside(a, b, ok, 0); }

/* The two values, maybe inside lists, that couldn't be put in order. */
static void rv_orderless(RV *a, RV *b) {
    for (int depth = 0; a->kind == RV_LIST && b->kind == RV_LIST && depth < RV_DEEP_ORDER; depth++) {
        int64_t i = 0, n = a->as.l->len < b->as.l->len ? a->as.l->len : b->as.l->len;
        while (i < n && rv_equal(rv_item(a->as.l, i), rv_item(b->as.l, i))) i++;
        if (i == n) return;
        RV x = rv_item(a->as.l, i), y = rv_item(b->as.l, i);
        *a = x;
        *b = y;
    }
}

static const char *rv_type_name(RV v);

/* Why a list can't be put in order: two kinds of values, or one with no order. */
static const char *rv_no_order(RV a, RV b, const char *kinds) {
    static char why[160];
    rv_orderless(&a, &b);
    const char *one = rv_type_name(a), *other = rv_type_name(b);
    if (strcmp(one, other) != 0 || a.kind == RV_LIST) return kinds; /* lists still: one holds itself */
    snprintf(why, sizeof why, "there's no order for %s", one);
    return why;
}

/* nan isn't less than, more than or equal to anything. */
static inline bool rv_is_nan(RV v) { return v.kind == RV_DECIMAL && v.as.d != v.as.d; }

static RV_SLOW int rv_compare(RV a, RV b, const char *op, RvWhere w) {
    bool ok;
    int c = rv_order(a, b, &ok);
    if (!ok && a.kind == RV_LIST && b.kind == RV_LIST) {
        RV x = a, y = b;
        rv_orderless(&x, &y);
        rv_stop(w, NULL, "I can't compare these lists using %s, because one has %s where the other has %s.", op, rv_type_name(x), rv_type_name(y));
    }
    if (!ok) rv_stop(w, NULL, "I can't compare %s with %s using %s.", rv_type_name(a), rv_type_name(b), op);
    return c;
}

static inline RV rv_less(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i < b.as.i);
    if (a.kind == RV_DECIMAL && b.kind == RV_DECIMAL) return rv_bool(a.as.d < b.as.d);
    return rv_bool(rv_compare(a, b, "<", w) < 0 && !rv_is_nan(b));
}
static inline RV rv_less_eq(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i <= b.as.i);
    if (a.kind == RV_DECIMAL && b.kind == RV_DECIMAL) return rv_bool(a.as.d <= b.as.d);
    return rv_bool(rv_compare(a, b, "<=", w) <= 0 && !rv_is_nan(b));
}
static inline RV rv_greater(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i > b.as.i);
    if (a.kind == RV_DECIMAL && b.kind == RV_DECIMAL) return rv_bool(a.as.d > b.as.d);
    return rv_bool(rv_compare(a, b, ">", w) > 0 && !rv_is_nan(a));
}
static inline RV rv_greater_eq(RV a, RV b, RvWhere w) {
    if (a.kind == RV_WHOLE && b.kind == RV_WHOLE) return rv_bool(a.as.i >= b.as.i);
    if (a.kind == RV_DECIMAL && b.kind == RV_DECIMAL) return rv_bool(a.as.d >= b.as.d);
    return rv_bool(rv_compare(a, b, ">=", w) >= 0 && !rv_is_nan(a));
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

/* A range counts up, and has no numbers when its end is below its start:
 * 0...n - 1 with n at 0 is empty, so a loop over it runs no times. */
static RV rv_range(RV start, RV end, RvWhere w) {
    int64_t s = rv_whole_of(start, w, RV_RANGE_MESSAGE);
    int64_t e = rv_whole_of(end, w, RV_RANGE_MESSAGE);
    if (e < s) return rv_list_value(rv_list_new(0));
    uint64_t count = (uint64_t)e - (uint64_t)s + 1;
    if (count > 1000000000ULL) rv_stop(w, NULL, "this range has more than a billion numbers in it.");
    RvList *l = rv_list_new((int64_t)count);
    for (int64_t i = s;; i++) {
        rv_list_push(l, rv_whole(i));
        if (i == e) break;
    }
    return rv_list_value(l);
}

/* How many numbers `for i in s...e` walks through: none when e is below s.
 * (The step is always 1; it's kept for the translated loops.) */
static inline uint64_t rv_range_count(RV start, RV end, RvWhere w, int64_t *s, int64_t *step) {
    /* It's short and inline so the loop can count in a register. */
    int64_t from = start.kind == RV_WHOLE ? start.as.i : rv_whole_of(start, w, RV_RANGE_MESSAGE);
    int64_t to = end.kind == RV_WHOLE ? end.as.i : rv_whole_of(end, w, RV_RANGE_MESSAGE);
    *s = from;
    *step = 1;
    return to < from ? 0 : (uint64_t)to - (uint64_t)from + 1;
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
 * list inside the loop doesn't trip it up, the letters of some text, or a
 * dictionary's keys. */
static RvList *rv_iterate(RV items, RvWhere w) {
    if (items.kind == RV_LIST) return rv_list_part(items.as.l, 0, items.as.l->len);
    if (items.kind == RV_TEXT) return rv_text_chars(items).as.l;
    if (items.kind == RV_DICT) {
        /* The keys themselves, not a copy: see `lent`. */
        RvDict *d = rv_tidy(items.as.dict);
        RvList *l = rv_alloc(sizeof(RvList));
        l->len = l->cap = d->len;
        l->at.any = d->keys;
        d->lent = true;
        return l;
    }
    rv_stop(w, NULL, "for can only walk through a list, a range, text or a dictionary, not %s.", rv_type_name(items));
    return NULL;
}

static int64_t rv_position(RV items, RV index, RvWhere w, int64_t length) {
    if (items.kind != RV_LIST && items.kind != RV_TEXT)
        rv_stop(w, NULL, "only lists, text and dictionaries can be looked into with [ ], but this is %s.", rv_type_name(items));
    int64_t i = 0;
    if (index.kind == RV_WHOLE) i = index.as.i;
    else if (index.kind == RV_DECIMAL && index.as.d == floor(index.as.d) && fabs(index.as.d) < 9.2e18) i = (int64_t)index.as.d;
    else rv_stop(w, NULL, "a position in [ ] must be a whole number, not %s.", rv_brief(index));
    if (i < -length || i >= length) {
        if (length == 0) rv_stop(w, NULL, "there's no item at position %" PRId64 ", because it's empty.", i);
        if (length == 1)
            rv_stop(w, "positions start at 0, so the only item is at 0.",
                    "there's no item at position %" PRId64 ". It has 1 item, at position 0.", i);
        rv_stop(w, "positions start at 0, so the last one is length - 1.",
                "there's no item at position %" PRId64 ". It has %" PRId64 " items, at positions 0 to %" PRId64 ".", i,
                length, length - 1);
    }
    return i < 0 ? i + length : i;
}

static RV_SLOW RV rv_index_slow(RV items, RV index, RvWhere w) {
    if (items.kind == RV_LIST) {
        return rv_item(items.as.l, rv_position(items, index, w, items.as.l->len));
    }
    if (items.kind == RV_TEXT) {
        const char *s = items.as.t->data;
        int64_t n = items.as.t->len;
        int64_t start = rv_letter_at(items.as.t, rv_position(items, index, w, rv_letters(items.as.t))), end = start;
        do end++;
        while (end < n && ((unsigned char)s[end] & 0xC0) == 0x80);
        return rv_text_n(s + start, end - start);
    }
    if (items.kind == RV_DICT) return rv_dict_get(items, index, w);
    rv_position(items, index, w, 0);
    return rv_nothing();
}
static inline RV rv_index(RV items, RV index, RvWhere w) {
    if (RV_LIKELY(items.kind == RV_LIST && index.kind == RV_WHOLE && (uint64_t)index.as.i < (uint64_t)items.as.l->len))
        return rv_item(items.as.l, index.as.i);
#ifndef RV_BOARD
    /* A letter of a long text that was looked into before and has a byte
     * for each. */
    if (items.kind == RV_TEXT && index.kind == RV_WHOLE && (uint64_t)index.as.i < (uint64_t)items.as.t->len) {
        const RvText *t = items.as.t;
        for (int i = 0; i < RV_COUNTED; i++) {
            const RvCounted *c = &rv_counted[i];
            if (c->text == t && c->len == t->len && c->count == t->len) {
                unsigned char letter = (unsigned char)t->data[index.as.i];
                if (letter < 128) return rv_letter(letter);
                break;
            }
        }
    }
#endif
    return rv_index_slow(items, index, w);
}

/* Where a list's items are, held in C variables through a loop that can't
 * change any list. Anything else has a view of no items, so that reading
 * from it goes the ordinary way. */
typedef struct {
    uint64_t len;
    const void *at;
    int64_t packed;
} RvView;

static inline RvView rv_view(RV v) {
    if (v.kind != RV_LIST) return (RvView){0, NULL, 0};
    return (RvView){(uint64_t)v.as.l->len, v.as.l->at.any, v.as.l->packed};
}

/* items[index], where `view` is the view of `items`. */
static inline RV rv_look(RvView view, RV items, RV index, RvWhere w) {
    if (RV_LIKELY(index.kind == RV_WHOLE && (uint64_t)index.as.i < view.len)) {
        if (!view.packed) return ((const RV *)view.at)[index.as.i];
        if (view.packed == RV_BOOL) return rv_bool(((const bool *)view.at)[index.as.i]);
        int64_t bits = ((const int64_t *)view.at)[index.as.i];
        if (view.packed == RV_NUMBERS) return rv_number_unpack(bits);
        return (RV){.kind = view.packed, .as.i = bits};
    }
    return rv_index(items, index, w);
}

/* items[index + more] ahead of time, or an unset value when there's no such
 * item: the line that reads it says so, if it ever runs. */
static inline RV rv_peek(RV items, RV index, int64_t more) {
    int64_t at;
    if (items.kind != RV_LIST || index.kind != RV_WHOLE || __builtin_add_overflow(index.as.i, more, &at)) return rv_unset();
    return (uint64_t)at < (uint64_t)items.as.l->len ? rv_item(items.as.l, at) : rv_unset();
}

/* ---- Running totals ----
 *
 * `total += a[i] * b[i]` where the total is a decimal already. In a list
 * with both kinds of number, asking of each one which kind it is costs more
 * than the sum, since there's no telling ahead. A decimal total stays one,
 * so here each number is made a decimal without asking, and the sum is one
 * of decimals. These give false, and stop nothing, when it can't be done
 * that way or would come to something else; then the line does what it
 * always did.
 *
 * One thing would be different: 0 * -5 is 0, but as decimals it's -0.0. A
 * total that isn't -0.0 comes to the same either way, and the compiler only
 * writes this for one that can't be (see totals in looks.rs). */

/* Up to here every whole number is a decimal too. */
#define RV_SURE_WHOLE ((int64_t)1 << 53)

static inline bool rv_as_decimal(RV v, double *d) {
    if (RV_LIKELY(v.kind == RV_DECIMAL)) return *d = v.as.d, true;
    if (v.kind != RV_WHOLE || v.as.i > RV_SURE_WHOLE || v.as.i < -RV_SURE_WHOLE) return false;
    return *d = (double)v.as.i, true;
}

/* Only for packed lists, which every longer list of numbers is. In a short
 * one there's a kind beside each number anyway. */
static inline bool rv_look_decimal(RvView view, RV index, double *d) {
    if (index.kind != RV_WHOLE || (uint64_t)index.as.i >= view.len) return false;
    const RvNumber *n = (const RvNumber *)view.at + index.as.i;
    if (RV_LIKELY(view.packed == RV_NUMBERS)) {
        double whole = (double)((int64_t)((uint64_t)n->i << 16) >> 16);
        return *d = (uint64_t)n->i >> 48 == RV_WHOLE_MARK ? whole : n->d, true;
    }
    if (view.packed == RV_DECIMAL) return *d = n->d, true;
    return view.packed == RV_WHOLE && rv_as_decimal(rv_whole(n->i), d);
}

static inline bool rv_item_decimal(RV items, RV index, double *d) {
    return items.kind == RV_LIST && rv_look_decimal(rv_view(items), index, d);
}

/* items[index], or an unset value when it isn't there. */
static inline RV rv_look_quietly(RvView view, RV index) {
    if (index.kind != RV_WHOLE || (uint64_t)index.as.i >= view.len || view.packed) return rv_unset();
    return ((const RV *)view.at)[index.as.i];
}

/* index + more, for a place in a list. */
static inline RV rv_ahead(RV index, int64_t more) {
    if (index.kind == RV_WHOLE) index.as.i = (int64_t)((uint64_t)index.as.i + (uint64_t)more);
    return index;
}

/* Two whole numbers could come to more than fits in one, which stops. */
static inline bool rv_fits(double d) { return d < 4e18 && d > -4e18; }

/* `let` locks a list, and every list inside it, so its items stay the same. */
static RV rv_lock(RV v) {
    if (v.kind == RV_RECORD && v.as.r->locked != RV_LOCKED) {
        v.as.r->locked = RV_LOCKED;
        for (int i = 0; i < v.as.r->type->nfields; i++) rv_lock(v.as.r->fields[i]);
        return v;
    }
    if (v.kind == RV_DICT && v.as.dict->locked != RV_LOCKED) {
        v.as.dict->locked = RV_LOCKED;
        rv_tidy(v.as.dict);
        for (int64_t i = 0; i < v.as.dict->len; i++) rv_lock(v.as.dict->values[i]);
        return v;
    }
    if (v.kind != RV_LIST || v.as.l->locked == RV_LOCKED) return v;
    v.as.l->locked = RV_LOCKED;
    if (v.as.l->packed) return v;
    for (int64_t i = 0; i < v.as.l->len; i++) rv_lock(rv_item(v.as.l, i));
    return v;
}

/* Lists, dictionaries and records are the values that can change. */
static inline bool rv_can_change(RV v) { return v.kind == RV_LIST || v.kind == RV_DICT || v.kind == RV_RECORD; }

static inline bool rv_is_locked(RV v) {
    return (v.kind == RV_LIST ? v.as.l->locked : v.kind == RV_DICT ? v.as.dict->locked : v.as.r->locked) == RV_LOCKED;
}

static void *rv_object(RV v) {
    return v.kind == RV_LIST ? (void *)v.as.l : v.kind == RV_DICT ? (void *)v.as.dict : (void *)v.as.r;
}

#ifdef RV_CHECK_COPIES
/* For tests: does a copy still hold what it's a copy of? */
static bool rv_same_inside(RV a, RV b, int deep) {
    if (a.kind != b.kind) return false;
    if (!rv_can_change(a) || rv_object(a) == rv_object(b) || deep > 60) return true;
    if (a.kind == RV_LIST) {
        if (a.as.l->len != b.as.l->len) return false;
        for (int64_t i = 0; i < a.as.l->len; i++)
            if (!rv_same_inside(rv_item(a.as.l, i), rv_item(b.as.l, i), deep + 1)) return false;
        return true;
    }
    if (a.kind == RV_DICT) {
        RvDict *x = rv_tidy(a.as.dict), *y = b.as.dict;
        if (x->len != y->len) return false;
        for (int64_t i = 0; i < x->len; i++)
            if (memcmp(&x->keys[i].as, &y->keys[i].as, sizeof x->keys[i].as) != 0 || !rv_same_inside(x->values[i], y->values[i], deep + 1))
                return false;
        return true;
    }
    for (int i = 0; i < a.as.r->type->nfields; i++)
        if (!rv_same_inside(a.as.r->fields[i], b.as.r->fields[i], deep + 1)) return false;
    return a.as.r->type == b.as.r->type;
}
#endif

static RV rv_copy_with(RV v, RvCopies *seen, bool lock) {
    if (!rv_can_change(v) || rv_is_locked(v) == lock) return v;
    void *old = rv_object(v);
    size_t h = rv_copies_find(seen, old);
    if (seen->slots[h].when == seen->now) {
        if (v.kind == RV_LIST) v.as.l = seen->slots[h].to;
        else if (v.kind == RV_DICT) v.as.dict = seen->slots[h].to;
        else v.as.r = seen->slots[h].to;
        return v;
    }
    if (v.kind == RV_LIST) {
        RvList *from = old;
        /* Numbers have nothing inside to copy. */
        RvList *copy = from->packed ? rv_list_part(from, 0, from->len) : rv_list_new(from->len);
        rv_copies_add(seen, h, old, copy);
        copy->locked = lock;
        for (int64_t i = copy->len; i < from->len; i++) rv_list_push(copy, rv_copy_with(rv_item(from, i), seen, lock));
        v.as.l = copy;
        if (lock) from->locked = RV_COPIED, from->copied = seen->now;
    } else if (v.kind == RV_DICT) {
        RvDict *from = rv_tidy(old), *copy = rv_dict_new(from->len);
        rv_copies_add(seen, h, old, copy);
        for (int64_t i = 0; i < from->len; i++) rv_dict_put(copy, from->keys[i], rv_copy_with(from->values[i], seen, lock));
        copy->locked = lock;
        v.as.dict = copy;
        if (lock) from->locked = RV_COPIED, from->copied = seen->now;
    } else {
        RvRecord *from = old;
        int n = from->type->nfields;
        RvRecord *copy = rv_alloc(sizeof(RvRecord) + sizeof(RV) * (size_t)n);
        copy->type = from->type;
        copy->locked = lock;
        rv_copies_add(seen, h, old, copy);
        for (int i = 0; i < n; i++) copy->fields[i] = rv_copy_with(from->fields[i], seen, lock);
        v.as.r = copy;
        if (lock) from->locked = RV_COPIED, from->copied = seen->now;
    }
    return v;
}

static RV rv_copy_all(RV v, RvCopies *seen, bool lock) {
    if (seen->used > RV_MOST_COPIES + seen->most * 4) {
        size_t at = rv_copies_find(seen, rv_object(v)); /* first: it can move the slots */
        if (seen->slots[at].when != seen->now) rv_copies_forget(seen);
    }
    size_t before = seen->used;
    rv_copying = seen;
    v = rv_copy_with(v, seen, lock);
    rv_copying = NULL;
    if (seen->used - before > seen->most) seen->most = seen->used - before;
    return v;
}

/* A copy of a list, dictionary or record with nothing in it that can
 * change, like the headers of a request: there's no need to remember what
 * was copied. False when there is something, or more than `most`. */
static bool rv_copy_flat(RV *v, bool lock, int64_t most) {
    if (v->kind == RV_LIST) {
        RvList *from = v->as.l;
        if (from->packed || from->len > most) return false;
        for (int64_t i = 0; i < from->len; i++)
            if (rv_can_change(rv_item(from, i))) return false;
        v->as.l = rv_list_part(from, 0, from->len);
        v->as.l->locked = lock;
        return true;
    }
    if (v->kind == RV_DICT) {
        RvDict *from = rv_tidy(v->as.dict);
        if (from->len > most) return false;
        for (int64_t i = 0; i < from->len; i++)
            if (rv_can_change(from->values[i])) return false;
        RvDict *copy = rv_dict_new(from->len);
        memcpy(copy->keys, from->keys, sizeof(RV) * (size_t)from->len);
        memcpy(copy->values, from->values, sizeof(RV) * (size_t)from->len);
        copy->len = from->len;
        rv_dict_reslot(copy);
        copy->locked = lock;
        v->as.dict = copy;
        return true;
    }
    return false;
}

/* `let snapshot = xs` takes a locked copy, so xs itself can still change. A
 * small one is copied sooner than it's found among the others. */
static RV_SLOW RV rv_snapshot_slow(RV v) {
    if (rv_is_locked(v)) return v;
    if (rv_copy_flat(&v, true, 32)) return v;
#ifdef RV_CHECK_COPIES
    RV before = v;
    v = rv_copy_all(v, &rv_let_copies, true);
    if (!rv_same_inside(before, v, 0)) {
        fprintf(stderr, "a let got a copy that was out of date\n");
        abort();
    }
    return v;
#else
    return rv_copy_all(v, &rv_let_copies, true);
#endif
}
static inline RV rv_snapshot(RV v) { return rv_can_change(v) ? rv_snapshot_slow(v) : v; }

/* `let sum = xs + ys` locks the new list, which nothing else holds, but its
 * items may still be held by xs and ys, so those are copied. */
static RV rv_lock_new_slow(RV v) {
    if (v.kind != RV_LIST) return rv_snapshot(v);
    if (v.as.l->locked == RV_LOCKED) return v;
    v.as.l->locked = RV_LOCKED;
    if (!v.as.l->packed)
        for (int64_t i = 0; i < v.as.l->len; i++) rv_put(v.as.l, i, rv_snapshot(rv_item(v.as.l, i)));
    return v;
}
static inline RV rv_lock_new(RV v) { return RV_LIKELY(!rv_can_change(v)) ? v : rv_lock_new_slow(v); }

static RV_SLOW RV rv_unlocked_slow(RV v);
static inline RV rv_unlocked(RV v) { return RV_LIKELY(!rv_can_change(v) || !rv_is_locked(v)) ? v : rv_unlocked_slow(v); }

/* A let list put into a var list or dictionary (by .add, [ ] = or a var
 * literal) goes in as a copy that can change, as var x = it would be. */
static inline RV rv_owned(RV v) { return rv_can_change(v) && rv_is_locked(v) ? rv_unlocked(v) : v; }

/* `var ys = [a, b]`: the parts that were made with let become copies. */
static RV rv_unlock_parts(RV v) {
    if (v.kind == RV_RECORD && !rv_is_locked(v))
        for (int i = 0; i < v.as.r->type->nfields; i++) v.as.r->fields[i] = rv_owned(v.as.r->fields[i]);
    if (v.kind == RV_LIST && !v.as.l->packed)
        for (int64_t i = 0; i < v.as.l->len; i++) rv_put(v.as.l, i, rv_owned(rv_item(v.as.l, i)));
    if (v.kind == RV_DICT)
        for (int64_t i = 0; i < v.as.dict->len; i++) v.as.dict->values[i] = rv_owned(v.as.dict->values[i]);
    return v;
}

/* `var ys = xs` of a let list takes a copy that can change. */
static RV_SLOW RV rv_unlocked_slow(RV v) {
    if (rv_copy_flat(&v, false, 1000)) return v;
    rv_copies_forget(&rv_var_copies); /* each var gets a copy of its own */
    return rv_copy_all(v, &rv_var_copies, false);
}

/* -------------------------------------------------------------- records */

static const char *rv_kind_word(RvFieldKind k) {
    if (k.words) {
        static char said[400];
        size_t n = (size_t)snprintf(said, sizeof said, "one of ");
        for (const char *w = k.words; *w; w += strlen(w) + 1) {
            const char *next = w + strlen(w) + 1;
            if (n + strlen(w) + 12 > sizeof said) {
                snprintf(said + n, sizeof said - n, "...");
                break;
            }
            n += (size_t)snprintf(said + n, sizeof said - n, "%s%s", w, !*next ? "" : next[strlen(next) + 1] ? ", " : " or ");
        }
        return said;
    }
    switch (k.tag) {
    case RVK_NUMBER: return "a number";
    case RVK_TEXT: return "text";
    case RVK_BOOL: return "a true/false value";
    case RVK_LIST: return "a list";
    case RVK_DICT: return "a dictionary";
    case RVK_FUNCTION: return "a function";
    case RVK_TYPE: return k.type->described;
    default: return "a value";
    }
}

static inline bool rv_is_one_of(RV v, const char *words) {
    for (size_t n; *words; words += n + 1) {
        n = strlen(words);
        if ((size_t)v.as.t->len == n && memcmp(v.as.t->data, words, n) == 0) return true;
    }
    return false;
}

static RV_SLOW bool rv_fits_dict(RV v, const RvType *t);

static inline bool rv_fits_kind(RV v, RvFieldKind k) {
    if (k.or_nothing && v.kind == RV_NOTHING) return true;
    switch (k.tag) {
    case RVK_NUMBER: return rv_is_number(v);
    case RVK_TEXT: return v.kind == RV_TEXT && (!k.words || rv_is_one_of(v, k.words));
    case RVK_BOOL: return v.kind == RV_BOOL;
    case RVK_LIST: return v.kind == RV_LIST;
    case RVK_DICT: return v.kind == RV_DICT;
    case RVK_FUNCTION: return v.kind == RV_FUNC;
    case RVK_TYPE:
        if (k.type->is_dict) return rv_fits_dict(v, k.type);
        return v.kind == RV_NOTHING || (v.kind == RV_RECORD && v.as.r->type == k.type);
    default: return true;
    }
}

/* Key number `i` of `dict Message:` is there, and holds what it says. A
 * dictionary inside this one is looked at where it's used itself. */
static bool rv_fits_key(const RvDict *d, const RvType *t, int i) {
    int64_t at = rv_dict_find_name(d, t->fields[i]);
    if (at < 0) return false;
    RvFieldKind k = t->kinds[i];
    if (k.tag == RVK_TYPE && k.type->is_dict) k.tag = RVK_DICT;
    return rv_fits_kind(d->values[at], k);
}

static RV_SLOW bool rv_fits_dict(RV v, const RvType *t) {
    if (v.kind != RV_DICT) return false;
    for (int i = 0; i < t->nfields; i++)
        if (!rv_fits_key(v.as.dict, t, i)) return false;
    return true;
}

/* What's wrong with a dictionary that doesn't fit, to go after the
 * dictionary itself in a report. */
static RV_SLOW const char *rv_why_not(RV v, RvFieldKind k) {
    static char why[500];
    if (k.tag != RVK_TYPE || !k.type->is_dict || v.kind != RV_DICT) return "";
    for (int i = 0; i < k.type->nfields; i++) {
        if (rv_fits_key(v.as.dict, k.type, i)) continue;
        if (rv_dict_find_name(v.as.dict, k.type->fields[i]) < 0) snprintf(why, sizeof why, ", which has no \"%s\"", k.type->fields[i]);
        else snprintf(why, sizeof why, ", where %s should be %s", k.type->fields[i], rv_kind_word(k.type->kinds[i]));
        return why;
    }
    return "";
}

/* Where rv_make_fit is: `messages`, then number 2 in it, then `role`. */
typedef struct RvPart {
    const struct RvPart *in;
    const char *key; /* or NULL, for number `at` of a list */
    int64_t at;
} RvPart;

static void rv_part_name(RvBuf *b, const RvPart *part) {
    if (part->in) rv_part_name(b, part->in);
    if (part->key) {
        if (part->in) rv_buf_cstr(b, ".");
        rv_buf_cstr(b, part->key);
    } else {
        char at[32];
        snprintf(at, sizeof at, "[%lld]", (long long)part->at);
        rv_buf_cstr(b, at);
    }
}

static RV rv_misfit(const RvPart *part, const char *says, const char *word, const char *but, const char *is) {
    RvBuf b;
    rv_buf_init(&b);
    if (part) rv_part_name(&b, part);
    else rv_buf_cstr(&b, "this");
    rv_buf_cstr(&b, says);
    rv_buf_cstr(&b, word);
    rv_buf_cstr(&b, but);
    rv_buf_cstr(&b, is);
    return rv_buf_done(&b);
}

/* Deeper than anything written by hand, and no danger to the stack. */
#define RV_MOST_PARTS 500

/* `v` as a value of kind `k`: a dictionary with only the keys that its
 * `dict` lists, or a value of a `type` made from a dictionary, and the same
 * for what's inside it. False, with the reason in `out`, when it doesn't fit. */
static bool rv_make_fit(RV v, RvFieldKind k, const RvPart *part, int depth, RvWhere w, RV *out) {
    if (depth > RV_MOST_PARTS) {
        *out = rv_text("this goes too deep");
        return false;
    }
    bool from_dict = k.tag == RVK_TYPE && !(v.kind == RV_RECORD && v.as.r->type == k.type);
    if (v.kind == RV_NOTHING && k.or_nothing) {
        *out = v;
        return true;
    }
    if (from_dict ? v.kind != RV_DICT : !rv_fits_kind(v, k)) {
        *out = rv_misfit(part, " should be ", rv_kind_word(k), ", but it's ", rv_brief(v));
        return false;
    }
    if (from_dict) {
        const RvType *t = k.type;
        RvDict *made = t->is_dict ? rv_dict_new(t->nfields) : NULL;
        RV *fields = made ? NULL : rv_alloc(sizeof(RV) * (size_t)(t->nfields + 1));
        for (int i = 0; i < t->nfields; i++) {
            RvPart key = {part, t->fields[i], 0};
            int64_t at = rv_dict_find_name(v.as.dict, t->fields[i]);
            RV value = rv_nothing();
            if (at < 0 && t->defaults && t->defaults[i] == '1') {
                value = rv_unset();
            } else if (at < 0 && !t->kinds[i].or_nothing) {
                *out = rv_misfit(&key, " is missing", "", "", "");
                return false;
            }
            if (at >= 0 && !rv_make_fit(v.as.dict->values[at], t->kinds[i], &key, depth + 1, w, &value)) {
                *out = value;
                return false;
            }
            if (made) rv_dict_put(made, rv_text(t->fields[i]), value);
            else fields[i] = value;
        }
        *out = made ? (RV){.kind = RV_DICT, .as.dict = made} : t->make(fields, w);
        return true;
    }
    if (k.tag == RVK_LIST && k.of) {
        int64_t len = v.as.l->len;
        RvList *made = rv_list_new(len);
        for (int64_t i = 0; i < len; i++) {
            RvPart item = {part, NULL, i};
            RV value;
            if (!rv_make_fit(rv_item(v.as.l, i), *k.of, &item, depth + 1, w, &value)) {
                *out = value;
                return false;
            }
            made->at.any[made->len++] = value;
        }
        *out = rv_list_value(made);
        return true;
    }
    *out = rv_owned(v);
    return true;
}

static RV rv_result(bool ok, RV value);

/* `Message.from(value)`: ok(message), or err("title is missing"). `list`:
 * a whole list of them, `Message.list_from(value)`. */
static RV_SLOW RV rv_from_outside(RV v, const RvType *t, bool list, RvWhere w) {
    RV made;
    RvFieldKind one = {RVK_TYPE, t, false, NULL, NULL};
    RvFieldKind all = {RVK_LIST, NULL, false, NULL, &one};
    bool fits = rv_make_fit(v, list ? all : one, NULL, 0, w, &made);
    return rv_result(fits, made);
}

/* A value for a name that says what it holds, like `let price: number = x`. */
static inline RV rv_keeps_kind(RV v, RvFieldKind k, const char *name, RvWhere w) {
    if (!rv_fits_kind(v, k))
        rv_stop(w, NULL, "%s should be %s, but it was given %s%s.", name, rv_kind_word(k), rv_brief(v), rv_why_not(v, k));
    return v;
}

/* A value that isn't the kind a function's parameter says it takes. The
 * report points at the call, when that's known. */
static RV_SLOW void rv_wrong_kind(const char *function, const char *param, RvFieldKind k, RV v, RvWhere from, RvWhere w) {
    rv_broke = RV_BROKE_NEEDS;
    rv_broke_depth = rv_depth;
    rv_broke_kind = true;
    rv_stop(from.line > 0 ? from : w, NULL, "%s needs %s for %s, but it was given %s%s.", function, rv_kind_word(k), param,
            rv_brief(v), rv_why_not(v, k));
}

/* A new record; every field's value is checked against its kind. */
static RV rv_record_new(const RvType *t, const RV *values, RvWhere w) {
    for (int i = 0; i < t->nfields; i++)
        if (!rv_fits_kind(values[i], t->kinds[i]))
            rv_stop(w, NULL, "%s's %s should be %s, but it was given %s%s.", t->name, t->fields[i],
                    rv_kind_word(t->kinds[i]), rv_brief(values[i]), rv_why_not(values[i], t->kinds[i]));
    RvRecord *r = rv_alloc(sizeof(RvRecord) + sizeof(RV) * (size_t)t->nfields);
    r->type = t;
    memcpy(r->fields, values, sizeof(RV) * (size_t)t->nfields);
    return (RV){.kind = RV_RECORD, .as.r = r};
}

static inline int rv_field_index(RV v, const char *name) {
    /* The same name written twice is usually one text in the finished
     * program, so its address alone finds most fields. */
    for (int i = 0; i < v.as.r->type->nfields; i++)
        if (v.as.r->type->fields[i] == name) return i;
    for (int i = 0; i < v.as.r->type->nfields; i++)
        if (strcmp(v.as.r->type->fields[i], name) == 0) return i;
    return -1;
}

static void rv_no_field(RV v, const char *name, RvWhere w) {
    if (v.kind == RV_RECORD)
        rv_stop(w, NULL, "%s doesn't have a field called \"%s\".", v.as.r->type->described, name);
    if (v.kind == RV_TASK)
        rv_stop(w, "wait for its answer first, in brackets: (await task).name", "a task doesn't have anything called \".%s\".", name);
    bool counts = strcmp(name, "len") == 0 || strcmp(name, "size") == 0 || strcmp(name, "count") == 0;
    rv_stop(w, counts && (v.kind == RV_LIST || v.kind == RV_TEXT) ? "lists, text and dictionaries have .length" : NULL,
            "%s doesn't have anything called \".%s\".", rv_type_name(v), name);
}

/* `row.total` is row["total"] when row is a dictionary. */
static RV_SLOW RV rv_dict_field(RV v, const char *name, RvWhere w) {
    if (v.kind != RV_DICT) rv_no_field(v, name, w);
    int64_t at = rv_dict_find_name(v.as.dict, name);
    if (at >= 0) return v.as.dict->values[at];
    if (strcmp(name, "keys") == 0 || strcmp(name, "values") == 0 || strcmp(name, "items") == 0) {
        RvBuf fix;
        rv_buf_init(&fix);
        rv_buf_cstr(&fix, "to get all of them, add (), like d.");
        rv_buf_cstr(&fix, name);
        rv_buf_cstr(&fix, "()");
        rv_stop(w, rv_buf_done(&fix).as.t->data, "there's no key \"%s\" in this dictionary.", name);
    }
    rv_no_key(v.as.dict, rv_text(name), w);
    return rv_nothing();
}

/* `p.score` */
static RV rv_get_field(RV v, const char *name, RvWhere w) {
    if (RV_LIKELY(v.kind == RV_RECORD)) {
        int i = rv_field_index(v, name);
        if (RV_LIKELY(i >= 0)) return v.as.r->fields[i];
    }
    return rv_dict_field(v, name, w);
}

static RV_SLOW void rv_set_dict_field(RV v, const char *name, RV value, RvWhere w) {
    if (v.kind != RV_DICT) rv_no_field(v, name, w);
    RvDict *d = rv_changeable_dict(v, w);
    int64_t at = rv_dict_find_name(d, name);
    if (at >= 0) d->values[at] = rv_owned(value);
    else rv_dict_put(d, rv_text(name), rv_owned(value));
}

/* `p.score = 5` */
static void rv_set_field(RV v, const char *name, RV value, RvWhere w) {
    int i = v.kind == RV_RECORD ? rv_field_index(v, name) : -1;
    if (i < 0) {
        rv_set_dict_field(v, name, value, w);
        return;
    }
    const RvType *t = v.as.r->type;
    if (!rv_may_change(&v.as.r->locked, v.as.r->copied))
        rv_stop(w, "if it needs to change, make it with var instead of let.",
                "this %s was made with let, so its fields can't change.", t->name);
    if (!rv_fits_kind(value, t->kinds[i]))
        rv_stop(w, NULL, "%s's %s should be %s, but it was given %s%s.", t->name, t->fields[i], rv_kind_word(t->kinds[i]),
                rv_brief(value), rv_why_not(value, t->kinds[i]));
    v.as.r->fields[i] = rv_owned(value);
}

/* Each `p.score` in a program remembers the type it last met and where that
 * type keeps the field, because the next value there is nearly always the
 * same type. Then it needn't look for the name again. */
typedef struct {
    const RvType *type; /* NULL until it has met a record with this field */
    int field;
} RvSpot;

static RV_SLOW RV rv_get_new_spot(RV v, const char *name, RvSpot *spot, RvWhere w) {
    if (v.kind == RV_RECORD) {
        int i = rv_field_index(v, name);
        if (i >= 0) *spot = (RvSpot){v.as.r->type, i};
    }
    return rv_get_field(v, name, w);
}
static RV_SLOW void rv_set_new_spot(RV v, const char *name, RV value, RvSpot *spot, RvWhere w) {
    rv_set_field(v, name, value, w);
    if (v.kind == RV_RECORD) *spot = (RvSpot){v.as.r->type, rv_field_index(v, name)};
}

static inline RV rv_get_at_spot(RV v, const char *name, RvSpot *spot, RvWhere w) {
    if (RV_LIKELY(v.kind == RV_RECORD && v.as.r->type == spot->type)) return v.as.r->fields[spot->field];
    return rv_get_new_spot(v, name, spot, w);
}
/* Numbers are the values that change in a busy loop, and they need nothing
 * but the check that the field takes them. */
static inline void rv_set_at_spot(RV v, const char *name, RV value, RvSpot *spot, RvWhere w) {
    if (RV_LIKELY(v.kind == RV_RECORD && v.as.r->type == spot->type && !v.as.r->locked && rv_is_number(value) &&
                  v.as.r->type->kinds[spot->field].tag <= RVK_NUMBER))
        v.as.r->fields[spot->field] = value;
    else rv_set_new_spot(v, name, value, spot, w);
}

/* Most field names are in one type of the program, so the translator can say
 * which type `p.score` is likely to meet and where it keeps the field. `its`
 * is the type the value really has, which a line above may have looked up:
 * it never changes, so C keeps it at hand. When the guess is wrong, the field
 * is found the usual way. */
static inline const RvType *rv_record_type(RV v) { return v.kind == RV_RECORD ? v.as.r->type : NULL; }

/* What the translator writes for a field. A board has little memory to
 * remember things in, so there it looks for the name each time. */
#ifdef RV_BOARD
#define rv_field_get(v, name, w) rv_get_field(v, name, w)
#define rv_field_set(v, name, value, w) rv_set_field(v, name, value, w)
#define RV_NEW_SPOT NULL
#define rv_get_at_spot(v, name, spot, w) rv_get_field(v, name, w)
#define rv_set_at_spot(v, name, value, spot, w) rv_set_field(v, name, value, w)
#else
#define rv_field_get(v, name, w) ({ static RvSpot _spot; rv_get_at_spot(v, name, &_spot, w); })
#define rv_field_set(v, name, value, w) ({ static RvSpot _spot; rv_set_at_spot(v, name, value, &_spot, w); })
#define RV_NEW_SPOT ({ static RvSpot _spot; &_spot; })
#endif

static inline RV rv_get_likely(RV v, const RvType *its, const RvType *type, int i, const char *name, RvSpot *spot,
                               RvWhere w) {
    if (RV_LIKELY(its == type)) return v.as.r->fields[i];
    return rv_get_at_spot(v, name, spot, w);
}
/* Only for a field that takes any number. */
static inline void rv_set_likely(RV v, const RvType *its, const RvType *type, int i, const char *name, RV value,
                                 RvSpot *spot, RvWhere w) {
    if (RV_LIKELY(its == type && !v.as.r->locked && rv_is_number(value))) v.as.r->fields[i] = value;
    else rv_set_at_spot(v, name, value, spot, w);
}
#define rv_field_likely(v, its, type, i, name, w) rv_get_likely(v, its, type, i, name, RV_NEW_SPOT, w)
#define rv_field_set_likely(v, its, type, i, name, value, w) \
    rv_set_likely(v, its, type, i, name, value, RV_NEW_SPOT, w)

static inline bool rv_is_type(RV v, const RvType *t) { return v.kind == RV_RECORD && v.as.r->type == t; }

/* ---------------------------------------------------------------- match */

static bool rv_in_range(RV v, RV low, RV high) {
    if (!rv_is_number(v) || rv_is_nan(v)) return false;
    bool ok;
    return rv_order(low, v, &ok) <= 0 && rv_order(v, high, &ok) <= 0;
}

/* The items of a list from position k on, for `[first, ...rest]`. */
static RV rv_list_rest(RV list, int64_t k) {
    RvList *l = list.as.l, *rest = rv_list_part(l, k, l->len - k);
    rest->locked = l->locked == RV_LOCKED;
    return (RV){.kind = RV_LIST, .as.l = rest};
}

static void rv_no_match(RV v, RvWhere w) {
    rv_stop(w, "add a case for it, or one that fits everything else:  _ => ...", "no case in this match fits %s.",
            rv_brief(v));
}

static RV_SLOW void rv_set_index_slow(RV items, RV index, RV value, RvWhere w) {
    if (items.kind == RV_TEXT)
        rv_stop(w, "build new text instead, with + or {}", "text can't be changed one letter at a time.");
    if (items.kind == RV_DICT) {
        rv_check_key(index, w);
        rv_dict_put(rv_changeable_dict(items, w), index, rv_owned(value));
        return;
    }
    if (items.kind != RV_LIST) rv_position(items, index, w, 0);
    if (!rv_may_change(&items.as.l->locked, items.as.l->copied))
        rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so its items can't change.");
    rv_put(items.as.l, rv_position(items, index, w, items.as.l->len), rv_owned(value));
}

static inline void rv_set_index(RV items, RV index, RV value, RvWhere w) {
    if (RV_LIKELY(items.kind == RV_LIST && index.kind == RV_WHOLE && (uint64_t)index.as.i < (uint64_t)items.as.l->len &&
                  !items.as.l->locked && !rv_can_change(value)))
        rv_put(items.as.l, index.as.i, value);
    else rv_set_index_slow(items, index, value, w);
}

static RV rv_get_field(RV v, const char *name, RvWhere w);

static RV_SLOW RV rv_length_slow(RV v, RvWhere w) {
    if (v.kind == RV_RECORD) return rv_get_field(v, "length", w);
    if (v.kind == RV_DICT) return rv_whole(v.as.dict->len - v.as.dict->dead);
    if (v.kind == RV_TEXT) return rv_whole(rv_letters(v.as.t));
    if (v.kind == RV_TASK) rv_get_field(v, "length", w);
    rv_stop(w, NULL, "%s doesn't have anything called \".length\".", rv_type_name(v));
    return rv_nothing();
}
static inline RV rv_length(RV v, RvWhere w) {
    return RV_LIKELY(v.kind == RV_LIST) ? rv_whole(v.as.l->len) : rv_length_slow(v, w);
}

/* ------------------------------------------------------------- methods */

/* `thing.name(...)` on a record calls the function kept in its field. */
static RV rv_call(RV f, int argc, RV *argv, RvWhere w);
#define RV_FIELD_CALL(target, name, argc, ...)                                                   \
    if ((target).kind == RV_RECORD) return rv_call(rv_get_field((target), (name), w), (argc), (RV[]){__VA_ARGS__}, w)

static void rv_no_method(RV target, const char *name, RvWhere w) {
    rv_stop(w, NULL, "%s doesn't have an action called \".%s()\".", rv_type_name(target), name);
}

/* `cart.add(a, b)`, where add with two values can only be a field's. */
static RV rv_action_field(RV target, const char *name, RvWhere w) {
    if (target.kind == RV_RECORD) return rv_get_field(target, name, w);
    rv_stop(w, NULL, "%s has no \".%s()\" that takes this many values.", rv_type_name(target), name);
    return rv_nothing();
}

static RV_SLOW RV rv_m_add_slow(RV target, RV value, RvWhere w) {
    RV_FIELD_CALL(target, "add", 1, value);
    if (target.kind != RV_LIST)
        rv_stop(w, NULL, "%s doesn't have an action called \".add()\".", rv_type_name(target));
    if (!rv_may_change(&target.as.l->locked, target.as.l->copied))
        rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so nothing can be added to it.");
    rv_list_push(target.as.l, rv_owned(value));
    return rv_nothing();
}

static inline RV rv_m_add(RV target, RV value, RvWhere w) {
    if (target.kind == RV_LIST && !target.as.l->locked && target.as.l->len < target.as.l->cap && !rv_can_change(value)) {
        rv_put(target.as.l, target.as.l->len, value);
        target.as.l->len++;
        return rv_nothing();
    }
    return rv_m_add_slow(target, value, w);
}

/* Where part is in t, from a byte on, or -1. Computers' own memmem looks at
 * many bytes at a time, so a long page is searched in a moment. */
static int64_t rv_text_search(RV t, RV part, int64_t from) {
    int64_t n = t.as.t->len, m = part.as.t->len;
    if (from + m > n) return -1;
    if (m == 0) return from;
    const char *data = t.as.t->data, *want = part.as.t->data, *at = data + from;
#if defined(__linux__) || defined(__APPLE__)
    at = memmem(at, (size_t)(n - from), want, (size_t)m);
    return at ? at - data : -1;
#else
    const char *last = data + n - m;
    while (at <= last && (at = memchr(at, want[0], (size_t)(last - at + 1)))) {
        if (memcmp(at, want, (size_t)m) == 0) return at - data;
        at++;
    }
    return -1;
#endif
}

static RV rv_m_contains(RV target, RV value, RvWhere w) {
    RV_FIELD_CALL(target, "contains", 1, value);
    if (target.kind == RV_LIST) {
        for (int64_t i = 0; i < target.as.l->len; i++)
            if (rv_equal(rv_item(target.as.l, i), value)) return rv_bool(true);
        return rv_bool(false);
    }
    if (target.kind == RV_DICT) {
        rv_check_key(value, w);
        return rv_bool(rv_dict_find(target.as.dict, value) >= 0);
    }
    if (target.kind == RV_TEXT) {
        if (value.kind != RV_TEXT) rv_stop(w, NULL, "text can only contain other text.");
        if (value.as.t->len == 0) return rv_bool(true);
        return rv_bool(rv_text_search(target, value, 0) >= 0);
    }
    rv_stop(w, NULL, "%s doesn't have an action called \".contains()\".", rv_type_name(target));
    return rv_nothing();
}

static RV rv_m_case(RV target, bool upper, RvWhere w) {
    if (target.kind != RV_TEXT)
        rv_stop(w, NULL, "%s doesn't have an action called \".%s()\".", rv_type_name(target), upper ? "upper" : "lower");
    /* Character by character, for every language: "héllo" becomes
     * "HÉLLO", and "ß" becomes "SS" as it does in German. */
    const unsigned char *s = (const unsigned char *)target.as.t->data;
    int64_t n = target.as.t->len;
    /* Most text is plain letters, a byte each. */
    unsigned char first = upper ? 'a' : 'A', plain = 0;
    bool changes = false;
    for (int64_t i = 0; i < n; i++) {
        plain |= s[i];
        changes |= (unsigned char)(s[i] - first) < 26;
    }
    if (plain < 128) {
        if (!changes) return target;
        RvText *t = rv_text_space(n);
        for (int64_t i = 0; i < n; i++) t->data[i] = (char)((unsigned char)(s[i] - first) < 26 ? s[i] ^ 32 : s[i]);
        return rv_text_of(t);
    }
    RvBuf b;
    rv_buf_init(&b);
    for (int64_t i = 0; i < n;) {
        unsigned char c = s[i];
        if (c < 128) {
            char one = (char)((unsigned char)(c - first) < 26 ? c ^ 32 : c);
            rv_buf_add(&b, &one, 1);
            i++;
            continue;
        }
        uint32_t code;
        int len = rv_utf8_take((const char *)s + i, n - i, &code);
        if (len == 0) { /* not UTF-8, like an é from an old Windows file: kept as it is */
            rv_buf_add(&b, (const char *)s + i, 1);
            i++;
            continue;
        }
        if (upper && code == 0xDF) rv_buf_cstr(&b, "SS");
        else rv_utf8_put(&b, (uint32_t)(upper ? towupper((wint_t)code) : towlower((wint_t)code)));
        i += len;
    }
    return rv_buf_done(&b);
}

static RV rv_m_upper(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "upper", 0, rv_nothing());
    return rv_m_case(target, true, w);
}
static RV rv_m_lower(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "lower", 0, rv_nothing());
    return rv_m_case(target, false, w);
}

static RvList *rv_changeable_list(RV target, const char *name, RvWhere w) {
    if (target.kind != RV_LIST) rv_no_method(target, name, w);
    if (!rv_may_change(&target.as.l->locked, target.as.l->copied))
        rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so it can't change.");
    return target.as.l;
}

static RV rv_m_pop(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "pop", 0, rv_nothing());
    RvList *l = rv_changeable_list(target, "pop", w);
    if (l->len == 0) rv_stop(w, "check .length first, or that the list isn't [].", "this list is empty, so .pop() has nothing to take.");
    return rv_item(l, --l->len);
}

static RV rv_m_remove(RV target, RV value, RvWhere w) {
    RV_FIELD_CALL(target, "remove", 1, value);
    if (target.kind == RV_DICT) return rv_dict_remove(target, value, w);
    RvList *l = rv_changeable_list(target, "remove", w);
    for (int64_t i = 0; i < l->len; i++) {
        if (rv_equal(rv_item(l, i), value)) {
            size_t size = rv_item_size(l);
            char *place = (char *)l->at.any + size * (size_t)i;
            memmove(place, place + size, size * (size_t)(l->len - i - 1));
            l->len--;
            return rv_nothing();
        }
    }
    rv_stop(w, "check with .contains() first.", "this list doesn't have %s in it, so it can't be removed.", rv_brief(value));
    return rv_nothing();
}

static RvDict *rv_dict_target(RV target, const char *name, RvWhere w) {
    if (target.kind != RV_DICT) rv_no_method(target, name, w);
    return rv_tidy(target.as.dict);
}

/* The value for a key, or `otherwise` when the key isn't there. */
static RV rv_m_get(RV target, RV key, RV otherwise, RvWhere w) {
    RV_FIELD_CALL(target, "get", 2, key, otherwise);
    RvDict *d = rv_dict_target(target, "get", w);
    rv_check_key(key, w);
    int64_t at = rv_dict_find(d, key);
    return at < 0 ? otherwise : d->values[at];
}

static RV rv_m_keys(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "keys", 0, rv_nothing());
    RvDict *d = rv_dict_target(target, "keys", w);
    return rv_list_of(d->len, d->keys);
}

static RV rv_m_values(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "values", 0, rv_nothing());
    RvDict *d = rv_dict_target(target, "values", w);
    return rv_list_of(d->len, d->values);
}

/* Each key with its value, as [key, value], so they can be sorted or matched. */
static RV rv_m_items(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "items", 0, rv_nothing());
    RvDict *d = rv_dict_target(target, "items", w);
    RvList *out = rv_list_new(d->len);
    for (int64_t i = 0; i < d->len; i++) rv_list_push(out, rv_list_of(2, (RV[]){d->keys[i], d->values[i]}));
    return rv_list_value(out);
}

static RV rv_text_arg(RV v, const char *method, RvWhere w) {
    if (v.kind != RV_TEXT) rv_stop(w, NULL, ".%s() needs text, but got %s.", method, rv_type_name(v));
    return v;
}

static RV rv_m_find(RV target, RV value, RvWhere w) {
    RV_FIELD_CALL(target, "find", 1, value);
    if (target.kind == RV_LIST) {
        for (int64_t i = 0; i < target.as.l->len; i++)
            if (rv_equal(rv_item(target.as.l, i), value)) return rv_whole(i);
        return rv_nothing();
    }
    if (target.kind != RV_TEXT) rv_no_method(target, "find", w);
    int64_t at = rv_text_search(target, rv_text_arg(value, "find", w), 0);
    return at < 0 ? rv_nothing() : rv_whole(rv_utf8_count(target.as.t->data, at));
}

/* A position for slice: negative counts from the end, and anything past
 * either end stops at that end. */
static int64_t rv_slice_position(RV index, int64_t count, const char *method, RvWhere w) {
    if (index.kind == RV_DECIMAL && index.as.d == (double)(int64_t)index.as.d) index = rv_whole((int64_t)index.as.d);
    if (index.kind != RV_WHOLE) rv_stop(w, NULL, ".%s() needs whole numbers for positions, but got %s.", method, rv_brief(index));
    int64_t i = index.as.i < 0 ? count + index.as.i : index.as.i;
    return i < 0 ? 0 : i > count ? count : i;
}

static RV rv_m_slice(RV target, RV from, RV to, RvWhere w) {
    RV_FIELD_CALL(target, "slice", 2, from, to);
    if (target.kind == RV_LIST) {
        int64_t n = target.as.l->len, a = rv_slice_position(from, n, "slice", w), b = rv_slice_position(to, n, "slice", w);
        return rv_list_value(rv_list_part(target.as.l, a, b > a ? b - a : 0));
    }
    if (target.kind != RV_TEXT) rv_no_method(target, "slice", w);
    const char *s = target.as.t->data;
    int64_t len = target.as.t->len, count = rv_letters(target.as.t);
    int64_t a = rv_slice_position(from, count, "slice", w), b = rv_slice_position(to, count, "slice", w);
    if (b <= a) return rv_text_n("", 0);
    if (b - a == count) return target;
    if (count == len) return rv_text_n(s + a, b - a); /* a byte each */
    int64_t start = rv_letter_at(target.as.t, a), end = rv_letter_at(target.as.t, b);
    return rv_text_n(s + start, end - start);
}

/* `xs.slice(2)`: from there to the end. */
static RV rv_m_slice_from(RV target, RV from, RvWhere w) {
    RV_FIELD_CALL(target, "slice", 1, from);
    return rv_m_slice(target, from, rv_whole(INT64_MAX), w);
}

/* Positions count bytes: for what a file holds when it isn't text. */
static RV rv_m_slice_bytes(RV target, RV from, RV to, RvWhere w) {
    RV_FIELD_CALL(target, "slice_bytes", 2, from, to);
    if (target.kind != RV_TEXT) rv_no_method(target, "slice_bytes", w);
    int64_t n = target.as.t->len;
    int64_t a = rv_slice_position(from, n, "slice_bytes", w), b = rv_slice_position(to, n, "slice_bytes", w);
    return b <= a ? rv_text_n("", 0) : rv_text_n(target.as.t->data + a, b - a);
}

static RV rv_m_slice_bytes_from(RV target, RV from, RvWhere w) {
    RV_FIELD_CALL(target, "slice_bytes", 1, from);
    return rv_m_slice_bytes(target, from, rv_whole(INT64_MAX), w);
}

/* Text can also carry a file's bytes: this says if it's really text, in
 * UTF-8 and without the zeros that only other files have. */
static RV rv_m_is_text(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "is_text", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "is_text", w);
    const char *s = target.as.t->data;
    int64_t n = target.as.t->len;
    uint32_t code;
    for (int64_t i = 0; i < n;) {
        int size = rv_utf8_take(s + i, n - i, &code);
        if (size == 0 || code == 0) return rv_bool(false);
        i += size;
    }
    return rv_bool(true);
}

/* Each byte as a number from 0 to 255. */
static RV rv_m_bytes(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "bytes", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "bytes", w);
    int64_t n = target.as.t->len;
    RvList *l = rv_list_new(n);
    for (int64_t i = 0; i < n; i++) rv_list_push(l, rv_whole((unsigned char)target.as.t->data[i]));
    return rv_list_value(l);
}

static RV rv_m_starts_with(RV target, RV part, RvWhere w) {
    RV_FIELD_CALL(target, "starts_with", 1, part);
    if (target.kind != RV_TEXT) rv_no_method(target, "starts_with", w);
    rv_text_arg(part, "starts_with", w);
    int64_t m = part.as.t->len;
    return rv_bool(m <= target.as.t->len && memcmp(target.as.t->data, part.as.t->data, (size_t)m) == 0);
}

static RV rv_m_ends_with(RV target, RV part, RvWhere w) {
    RV_FIELD_CALL(target, "ends_with", 1, part);
    if (target.kind != RV_TEXT) rv_no_method(target, "ends_with", w);
    rv_text_arg(part, "ends_with", w);
    int64_t n = target.as.t->len, m = part.as.t->len;
    return rv_bool(m <= n && memcmp(target.as.t->data + n - m, part.as.t->data, (size_t)m) == 0);
}

static RV rv_m_replace(RV target, RV old, RV new_text, RvWhere w) {
    RV_FIELD_CALL(target, "replace", 2, old, new_text);
    if (target.kind != RV_TEXT) rv_no_method(target, "replace", w);
    rv_text_arg(old, "replace", w);
    rv_text_arg(new_text, "replace", w);
    if (old.as.t->len == 0) rv_stop(w, NULL, ".replace() needs some text to look for, not \"\".");
    int64_t from = 0, at = rv_text_search(target, old, 0);
    if (at < 0) return rv_shared(target); /* nothing to change */
    RvBuf b;
    rv_buf_init(&b);
    for (; at >= 0; at = rv_text_search(target, old, from)) {
        rv_buf_add(&b, target.as.t->data + from, at - from);
        rv_buf_add(&b, new_text.as.t->data, new_text.as.t->len);
        from = at + old.as.t->len;
    }
    rv_buf_add(&b, target.as.t->data + from, target.as.t->len - from);
    return rv_buf_done(&b);
}

static bool rv_is_space(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r'; }

static RV rv_m_trim(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "trim", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "trim", w);
    const char *s = target.as.t->data;
    int64_t a = 0, b = target.as.t->len;
    while (a < b && rv_is_space(s[a])) a++;
    while (b > a && rv_is_space(s[b - 1])) b--;
    if (b - a == target.as.t->len) return target;
    return rv_text_n(s + a, b - a);
}

static RV rv_m_split(RV target, RV sep, RvWhere w) {
    RV_FIELD_CALL(target, "split", 1, sep);
    if (target.kind != RV_TEXT) rv_no_method(target, "split", w);
    rv_text_arg(sep, "split", w);
    if (sep.as.t->len == 0)
        rv_stop(w, "to go through each character, use: for c in text", ".split() needs something to split at, not \"\".");
    RvList *out = rv_list_new(4);
    int64_t from = 0, at;
    while ((at = rv_text_search(target, sep, from)) >= 0) {
        rv_list_push(out, rv_text_n(target.as.t->data + from, at - from));
        from = at + sep.as.t->len;
    }
    rv_list_push(out, rv_text_n(target.as.t->data + from, target.as.t->len - from));
    return rv_list_value(out);
}

static RV rv_m_words(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "words", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "words", w);
    const char *s = target.as.t->data;
    int64_t n = target.as.t->len, i = 0;
    RvList *out = rv_list_new(4);
    while (i < n) {
        while (i < n && rv_is_space(s[i])) i++;
        int64_t start = i;
        while (i < n && !rv_is_space(s[i])) i++;
        if (i > start) rv_list_push(out, rv_text_n(s + start, i - start));
    }
    return rv_list_value(out);
}

/* Lines, without their "\n" (or "\r\n"). A last empty line isn't one. */
static RV rv_lines_of(const char *s, int64_t n) {
    RvList *out = rv_list_new(8);
    int64_t start = 0;
    for (int64_t i = 0; i <= n; i++) {
        if (i == n || s[i] == '\n') {
            if (i == n && start == n) break;
            int64_t end = i > start && s[i - 1] == '\r' ? i - 1 : i;
            rv_list_push(out, rv_text_n(s + start, end - start));
            start = i + 1;
        }
    }
    return rv_list_value(out);
}

static RV rv_m_repeat(RV target, RV times, RvWhere w) {
    RV_FIELD_CALL(target, "repeat", 1, times);
    if (target.kind != RV_TEXT) rv_no_method(target, "repeat", w);
    if (times.kind != RV_WHOLE || times.as.i < 0)
        rv_stop(w, NULL, ".repeat() needs a whole number that's 0 or more, but got %s.", rv_brief(times));
    if (target.as.t->len > 0 && times.as.i > ((int64_t)1 << 32) / target.as.t->len)
        rv_stop(w, NULL, "that would make text too long to keep (%lld copies).", (long long)times.as.i);
    RvBuf b;
    rv_buf_init(&b);
    for (int64_t i = 0; i < times.as.i; i++) rv_buf_add(&b, target.as.t->data, target.as.t->len);
    return rv_buf_done(&b);
}

/* A pattern, compiled once and kept: a program usually checks the same few
 * patterns again and again. Rove reads and runs them itself, so that they
 * mean the same on every computer, on boards and in JavaScript (and in
 * Python): `a|b` takes the first choice that fits, `*` takes as much as it
 * can, and `.` is anything but the end of a line.
 *
 * A pattern becomes a short program of RvStep. Running it tries one way,
 * and goes back to the last choice when that doesn't fit. Once that takes
 * long, it writes down which step was tried where, and never tries the same
 * one in the same place twice. So no pattern can take for ever. */
typedef enum {
    RV_P_CHAR,   /* this character */
    RV_P_SET,    /* one from a [...] set */
    RV_P_RUN,    /* the step after this, `a` to `b` times (b is -1 for any number), as often as it can */
    RV_P_SPLIT,  /* try `a` first, and `b` if that doesn't fit */
    RV_P_JUMP,
    RV_P_SAVE,   /* a group starts or ends here, for \1 */
    RV_P_CLEAR,  /* groups a to b haven't been found yet */
    RV_P_BACK,   /* the same as group a found */
    RV_P_MARK,   /* keep where this is, for RV_P_MOVED */
    RV_P_MOVED,  /* only go on if something was taken since RV_P_MARK */
    RV_P_START, RV_P_END, RV_P_EDGE, RV_P_NOT_EDGE,
    RV_P_DONE
} RvStepKind;

typedef struct {
    uint8_t kind;
    int32_t a, b;     /* places to go to are counted from this step */
    int32_t memo;     /* which mark says it was tried, or -1 */
    int32_t inside;   /* the last RV_P_MARK it's in, or -1 */
} RvStep;

typedef struct {
    uint32_t plain[4];  /* the first 128 characters */
    uint32_t *ranges;   /* from, to, from, to, ... */
    int count;
    uint8_t classes;    /* \w and the like, for letters past those 128 */
    uint8_t not_classes;
    bool negated;
} RvPatternSet;

typedef struct {
    char *source;
    RvStep *steps;
    int count, room, memos, groups, marks;
    int32_t *outer;     /* for each RV_P_MARK, the one around it, or -1 */
    RvPatternSet *sets;
    int set_count;
    bool looks_back;    /* it has a \1, so where it has been says too little */
    bool starts[256];   /* the bytes a match can start with */
} RvPattern;

enum { RV_CLASS_ALNUM = 1, RV_CLASS_ALPHA = 2, RV_CLASS_LOWER = 4, RV_CLASS_UPPER = 8, RV_CLASS_SPACE = 16, RV_CLASS_PRINT = 32 };

/* Patterns with more steps than this, like (a{1000}){1000}, are refused. */
#ifdef RV_BOARD
#define RV_PATTERN_STEPS 2000
#else
#define RV_PATTERN_STEPS 200000
#endif

static bool rv_is_class(uint32_t c, int cls) {
    switch (cls) {
    case RV_CLASS_ALNUM: return c < 128 ? isalnum((int)c) != 0 : iswalnum((wint_t)c) != 0;
    case RV_CLASS_ALPHA: return c < 128 ? isalpha((int)c) != 0 : iswalpha((wint_t)c) != 0;
    case RV_CLASS_LOWER: return c < 128 ? islower((int)c) != 0 : iswlower((wint_t)c) != 0;
    case RV_CLASS_UPPER: return c < 128 ? isupper((int)c) != 0 : iswupper((wint_t)c) != 0;
    case RV_CLASS_SPACE:
        return c == ' ' || (c >= '\t' && c <= '\r') || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A) ||
               c == 0x2028 || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000 || c == 0xFEFF;
    default: return c >= 0xA0;
    }
}

static bool rv_is_word(uint32_t c) { return c == '_' || rv_is_class(c, RV_CLASS_ALNUM); }

static void rv_set_range(RvPatternSet *set, uint32_t from, uint32_t to) {
    for (uint32_t c = from; c <= to && c < 128; c++) set->plain[c / 32] |= 1u << (c % 32);
    if (to < 128) return;
    uint32_t *bigger = realloc(set->ranges, sizeof(uint32_t) * 2 * (size_t)(set->count + 1));
    if (!bigger) rv_out_of_memory();
    set->ranges = bigger;
    bigger[set->count * 2] = from;
    bigger[set->count * 2 + 1] = to;
    set->count++;
}

static void rv_set_class(RvPatternSet *set, int cls, bool opposite) {
    for (uint32_t c = 0; c < 128; c++)
        if (rv_is_class(c, cls) != opposite) set->plain[c / 32] |= 1u << (c % 32);
    if (opposite) set->not_classes |= (uint8_t)cls;
    else set->classes |= (uint8_t)cls;
}

static bool rv_set_has(const RvPatternSet *set, uint32_t c) {
    bool found = false;
    if (c < 128) found = set->plain[c / 32] >> (c % 32) & 1;
    else {
        for (int i = 0; i < set->count && !found; i++) found = c >= set->ranges[i * 2] && c <= set->ranges[i * 2 + 1];
        for (int cls = 1; cls <= RV_CLASS_PRINT && !found; cls *= 2)
            found = (set->classes & cls && rv_is_class(c, cls)) || (set->not_classes & cls && !rv_is_class(c, cls));
    }
    return found != set->negated;
}

/* \d \w \s and their opposites, added to a set. False for any other letter. */
static bool rv_set_short(RvPatternSet *set, char c) {
    bool opposite = c == 'D' || c == 'W' || c == 'S';
    if (c == 'd') rv_set_range(set, '0', '9');
    else if (c == 'D') {
        rv_set_range(set, 0, '0' - 1);
        rv_set_range(set, '9' + 1, 0x10FFFF);
    } else if (c == 's' || c == 'S') rv_set_class(set, RV_CLASS_SPACE, opposite);
    else if (c == 'w') {
        rv_set_class(set, RV_CLASS_ALNUM, false);
        rv_set_range(set, '_', '_');
    } else if (c == 'W') {
        bool line = set->plain['_' / 32] >> ('_' % 32) & 1;
        rv_set_class(set, RV_CLASS_ALNUM, true);
        if (!line) set->plain['_' / 32] &= ~(1u << ('_' % 32));
    } else return false;
    return true;
}

static int rv_hex_digits(const char *p, int count) {
    int value = 0;
    for (int i = 0; i < count; i++) {
        if (!isxdigit((unsigned char)p[i])) return -1;
        value = value * 16 + (isdigit((unsigned char)p[i]) ? p[i] - '0' : tolower((unsigned char)p[i]) - 'a' + 10);
    }
    return value;
}

/* The character at p in a pattern, past a \ if it has one, and how long it
 * is written. */
static uint32_t rv_pattern_char(const char **p) {
    uint32_t c = 0;
    const char *at = *p;
    if (*at == '\\' && at[1]) {
        at++;
        int size = *at == 'x' ? 2 : *at == 'u' ? 4 : 0, code = size ? rv_hex_digits(at + 1, size) : -1;
        if (code >= 0) {
            *p = at + 1 + size;
            return (uint32_t)code;
        }
        static const char letters[] = "ntrfv0", means[] = "\n\t\r\f\v";
        const char *found = strchr(letters, *at);
        if (found && *found) {
            *p = at + 1;
            return (unsigned char)means[found - letters];
        }
    }
    int size = rv_utf8_take(at, (int64_t)strlen(at), &c);
    if (size == 0) {
        c = 0xDC00u + (unsigned char)*at; /* a byte that isn't text */
        size = 1;
    }
    *p = at + size;
    return c;
}

/* What is wrong with a pattern, or "" when nothing is known to be. In
 * Rove's own words, so it reads the same on every computer and in
 * JavaScript: rove.js has the same function. It also refuses a second
 * * + or ? after the first, like .*? (in some languages that takes as
 * little as it can, and here it would quietly take as much as it can). */
static void rv_pattern_trouble(const char *p, char *why, size_t size) {
    int open = 0;
    enum { NOTHING, SOMETHING, REPEATED } before = NOTHING; /* what a * or + here would repeat */
    why[0] = 0;
    for (; *p; p++) {
        if (*p == '\\' || *p == '[') {
            const bool set = *p == '[';
            if (set) {
                p++;
                if (*p == '^') p++;
            }
            const char *start = p;
            while (*p && (!set || *p != ']' || p == start)) {
                const char *named = set && p[0] == '[' && p[1] == ':' ? strstr(p + 2, ":]") : NULL;
                if (named) p = named + 1; /* like [:alpha:] */
                else if (*p == '\\' && !p[1]) {
                    snprintf(why, size, ": it ends with a \\, which needs something after it");
                    return;
                } else if (*p == '\\') {
                    p++;
                    if ((*p == 'x' && rv_hex_digits(p + 1, 2) < 0) || (*p == 'u' && rv_hex_digits(p + 1, 4) < 0)) {
                        snprintf(why, size, ": \\%c needs %d of 0-9 and a-f after it, like \\%s", *p, *p == 'x' ? 2 : 4,
                                 *p == 'x' ? "x7f" : "u00e9");
                        return;
                    }
                    if (isalnum((unsigned char)*p) && !strchr(set ? "dDwWsSntrfv0xu" : "dDwWsSntrfv0xubB123456789", *p)) {
                        snprintf(why, size, ": \\%c doesn't mean anything here%s", *p,
                                 *p == 'A'                ? ". For the start of the text, write ^"
                                 : *p == 'Z' || *p == 'z' ? ". For the end of the text, write $"
                                                          : "");
                        return;
                    }
                } else if (set && isalnum((unsigned char)p[0]) && p[1] == '-' && isalnum((unsigned char)p[2]) && p[0] > p[2]) {
                    snprintf(why, size, ": %.3s is the wrong way round", p);
                    return;
                }
                if (!set) break;
                p++;
            }
            if (!*p) {
                snprintf(why, size, ": a [ is never closed with a ]");
                return;
            }
            if (!set && (*p == 'b' || *p == 'B')) {
                before = NOTHING;
                continue;
            }
        } else if (*p == '(' || *p == '|' || *p == '^' || *p == '$') {
            if (*p == '(') open++;
            if (*p == '(' && p[1] == '?' && p[2] == ':') p += 2; /* a group that \1 doesn't count */
            else if (*p == '(' && p[1] == '?') {
                snprintf(why, size, ": (? isn't something patterns here can do. Only (?: ) is, and a plain ( ) groups");
                return;
            }
            before = NOTHING;
            continue;
        } else if (*p == ')') {
            if (open-- == 0) {
                snprintf(why, size, ": a ) has no ( before it. To look for a ), write [)]");
                return;
            }
        } else if (*p == '*' || *p == '+' || *p == '?' || *p == '{') {
            const char *sign = p;
            if (*p == '{') {
                size_t n = strspn(p + 1, "0123456789,");
                if (n == 0 || p[n + 1] != '}') {
                    snprintf(why, size, ": a { needs a count, like {3} or {1,3}. To look for a {, write [\\{]");
                    return;
                }
                p += n + 1;
            }
            if (before != SOMETHING) {
                snprintf(why, size,
                         before == NOTHING ? ": there's nothing before the %c for it to repeat"
                                           : ": the %c comes after something that already repeats",
                         *sign);
                return;
            }
            before = REPEATED;
            continue;
        }
        before = SOMETHING;
    }
    if (open > 0) snprintf(why, size, ": a ( is never closed with a )");
}

/* ---- Reading a pattern ---- */

/* Reading stops at the first thing it can't do: p is NULL from then on. */
typedef struct {
    RvPattern *out;
    const char *p;
    int depth;
} RvPatternReader;

static int rv_step_add(RvPatternReader *r, RvStepKind kind, int a, int b) {
    RvPattern *out = r->out;
    if (out->count >= RV_PATTERN_STEPS) {
        r->p = NULL;
        return 0;
    }
    if (out->count == out->room) {
        out->room = out->room ? out->room * 2 : 16;
        RvStep *bigger = realloc(out->steps, sizeof(RvStep) * (size_t)out->room);
        if (!bigger) rv_out_of_memory();
        out->steps = bigger;
    }
    out->steps[out->count] = (RvStep){(uint8_t)kind, a, b, -1, -1};
    return out->count++;
}

/* Make room for one step at `at`, moving what comes after it. */
static void rv_step_insert(RvPatternReader *r, int at, RvStepKind kind, int a, int b) {
    rv_step_add(r, kind, a, b);
    if (!r->p) return;
    RvStep *steps = r->out->steps, last = steps[r->out->count - 1];
    memmove(steps + at + 1, steps + at, sizeof(RvStep) * (size_t)(r->out->count - 1 - at));
    steps[at] = last;
}

static RvPatternSet *rv_set_new(RvPatternReader *r) {
    RvPattern *out = r->out;
    RvPatternSet *bigger = realloc(out->sets, sizeof(RvPatternSet) * (size_t)(out->set_count + 1));
    if (!bigger) rv_out_of_memory();
    out->sets = bigger;
    memset(&bigger[out->set_count], 0, sizeof(RvPatternSet));
    rv_step_add(r, RV_P_SET, out->set_count, 0);
    return &bigger[out->set_count++];
}

static void rv_read_set(RvPatternReader *r) {
    static const struct { const char *name; int cls; } names[] = {
        {"[:alnum:]", RV_CLASS_ALNUM}, {"[:alpha:]", RV_CLASS_ALPHA}, {"[:lower:]", RV_CLASS_LOWER},
        {"[:upper:]", RV_CLASS_UPPER}, {"[:space:]", RV_CLASS_SPACE},
    };
    static const struct { const char *name, *ranges; } plain[] = {
        {"[:digit:]", "09"}, {"[:punct:]", "!/:@[`{~"}, {"[:xdigit:]", "09AFaf"}, {"[:blank:]", "  \t\t"}, {"[:cntrl:]", "\001\037\177\177"},
        {"[:print:]", " ~"}, {"[:graph:]", "!~"},
    };
    RvPatternSet *set = rv_set_new(r);
    if (!r->p) return;
    const char *p = r->p + 1;
    if (*p == '^') {
        set->negated = true;
        p++;
    }
    for (bool first = true; *p && (first || *p != ']'); first = false) {
        bool named = false;
        for (size_t i = 0; i < sizeof names / sizeof *names && !named; i++)
            if (strncmp(p, names[i].name, strlen(names[i].name)) == 0) {
                rv_set_class(set, names[i].cls, false);
                p += strlen(names[i].name);
                named = true;
            }
        for (size_t i = 0; i < sizeof plain / sizeof *plain && !named; i++)
            if (strncmp(p, plain[i].name, strlen(plain[i].name)) == 0) {
                for (const char *c = plain[i].ranges; *c; c += 2) rv_set_range(set, (unsigned char)c[0], (unsigned char)c[1]);
                if (plain[i].name[2] == 'c') rv_set_range(set, 0, 0);
                if (plain[i].name[2] == 'p' && plain[i].name[3] == 'r') set->classes |= RV_CLASS_PRINT;
                if (plain[i].name[2] == 'g') rv_set_range(set, 0xA1, 0x10FFFF);
                p += strlen(plain[i].name);
                named = true;
            }
        if (named) continue;
        if (*p == '\\' && p[1] && rv_set_short(set, p[1])) {
            p += 2;
            continue;
        }
        uint32_t from = rv_pattern_char(&p), to = from;
        if (*p == '-' && p[1] && p[1] != ']' && !(p[1] == '\\' && p[2] && strchr("dDwWsS", p[2]))) {
            p++;
            to = rv_pattern_char(&p);
            if (to < from) {
                r->p = NULL;
                return;
            }
        }
        rv_set_range(set, from, to);
    }
    r->p = *p ? p + 1 : NULL;
}

static void rv_read_choices(RvPatternReader *r);

/* One thing that can be repeated: a letter, a set, or a group. */
static void rv_read_one(RvPatternReader *r) {
    const char *p = r->p;
    switch (*p) {
    case '^': r->p++; rv_step_add(r, RV_P_START, 0, 0); return;
    case '$': r->p++; rv_step_add(r, RV_P_END, 0, 0); return;
    case '[': rv_read_set(r); return;
    case '.': {
        RvPatternSet *set = rv_set_new(r);
        rv_set_range(set, '\n', '\n');
        rv_set_range(set, '\r', '\r');
        rv_set_range(set, 0x2028, 0x2029);
        set->negated = true;
        if (r->p) r->p++;
        return;
    }
    case '(': {
        const bool kept = r->p[1] != '?'; /* not for (?: ) */
        int group = kept ? ++r->out->groups : 0;
        if (++r->depth > 200) {
            r->p = NULL;
            return;
        }
        r->p += kept ? 1 : 3;
        if (kept) rv_step_add(r, RV_P_SAVE, group * 2, 0);
        if (r->p) rv_read_choices(r);
        if (!r->p || *r->p != ')') {
            r->p = NULL;
            return;
        }
        r->p++;
        r->depth--;
        if (kept) rv_step_add(r, RV_P_SAVE, group * 2 + 1, 0);
        return;
    }
    case '\\':
        if (p[1] == 'b' || p[1] == 'B') {
            r->p += 2;
            rv_step_add(r, p[1] == 'b' ? RV_P_EDGE : RV_P_NOT_EDGE, 0, 0);
            return;
        }
        if (p[1] >= '1' && p[1] <= '9') {
            r->p += 2;
            r->out->looks_back = true;
            rv_step_add(r, RV_P_BACK, p[1] - '0', 0);
            return;
        }
        if (p[1] && strchr("dDwWsS", p[1])) {
            rv_set_short(rv_set_new(r), p[1]);
            if (r->p) r->p += 2;
            return;
        }
        break;
    default: break;
    }
    rv_step_add(r, RV_P_CHAR, (int)rv_pattern_char(&p), 0);
    if (r->p) r->p = p;
}

/* The steps from `from` on, once more at the end. */
static void rv_steps_again(RvPatternReader *r, const RvStep *steps, int count) {
    for (int i = 0; i < count && r->p; i++) rv_step_add(r, (RvStepKind)steps[i].kind, steps[i].a, steps[i].b);
}

static void rv_read_repeat(RvPatternReader *r, int from, int first_group) {
    int least = 0, most = -1;
    const char *p = r->p;
    if (*p == '+') least = 1;
    else if (*p == '?') most = 1;
    else if (*p == '{') {
        char *end;
        long low = p[1] == ',' ? 0 : strtol(p + 1, &end, 10);
        if (p[1] == ',') end = (char *)p + 1;
        long high = low;
        if (*end == ',') high = end[1] == '}' ? -1 : strtol(end + 1, &end, 10);
        if (high == -1 && *end == ',') end++;
        if (*end != '}' || low > RV_PATTERN_STEPS || high > RV_PATTERN_STEPS || (high >= 0 && high < low)) {
            r->p = NULL;
            return;
        }
        least = (int)low;
        most = (int)high;
        p = end;
    }
    r->p = p + 1;
    int count = r->out->count - from;
    uint8_t kind = r->out->steps[from].kind;
    if (count == 1 && (kind == RV_P_CHAR || kind == RV_P_SET)) {
        rv_step_insert(r, from, RV_P_RUN, least, most);
        return;
    }
    RvStep *body = rv_malloc(sizeof(RvStep) * (size_t)(count ? count : 1));
    memcpy(body, r->out->steps + from, sizeof(RvStep) * (size_t)count);
    r->out->count = from;
    for (int i = 0; i < least && r->p; i++) rv_steps_again(r, body, count);
    if (most < 0) {
        int mark = r->out->marks++, clear = r->out->groups > first_group;
        rv_step_add(r, RV_P_SPLIT, 1, count + 4 + clear);
        rv_step_add(r, RV_P_MARK, mark, 0);
        if (clear) rv_step_add(r, RV_P_CLEAR, first_group + 1, r->out->groups);
        rv_steps_again(r, body, count);
        rv_step_add(r, RV_P_MOVED, mark, 0);
        rv_step_add(r, RV_P_JUMP, -(count + 3 + clear), 0);
    } else {
        for (int left = most - least; left > 0 && r->p; left--) {
            /* One more that takes nothing isn't one more, as in JavaScript. */
            int mark = r->out->marks++;
            rv_step_add(r, RV_P_SPLIT, 1, left * (count + 3));
            rv_step_add(r, RV_P_MARK, mark, 0);
            rv_steps_again(r, body, count);
            rv_step_add(r, RV_P_MOVED, mark, 0);
        }
    }
    free(body);
}

/* `this|that|another`, up to a ) or the end. */
static void rv_read_choices(RvPatternReader *r) {
    int start = r->out->count, jumps = -1; /* the last jump to the end, and through it the ones before */
    while (r->p) {
        while (r->p && *r->p && *r->p != '|' && *r->p != ')') {
            int from = r->out->count, groups = r->out->groups;
            rv_read_one(r);
            if (r->p && *r->p && strchr("*+?{", *r->p)) rv_read_repeat(r, from, groups);
        }
        if (!r->p || *r->p != '|') break;
        r->p++;
        rv_step_insert(r, start, RV_P_SPLIT, 1, r->out->count - start + 2);
        jumps = rv_step_add(r, RV_P_JUMP, 0, jumps);
        start = r->out->count;
    }
    if (!r->p) return;
    for (int end = r->out->count; jumps >= 0;) {
        int before = r->out->steps[jumps].b;
        r->out->steps[jumps].a = end - jumps;
        jumps = before;
    }
}

/* Which bytes a match can start with, from this step on. */
static void rv_pattern_starts(RvPattern *out, int at, bool *seen) {
    while (!seen[at]) {
        seen[at] = true;
        const RvStep *s = &out->steps[at];
        switch (s->kind) {
        case RV_P_RUN:
            if (s->a == 0) rv_pattern_starts(out, at + 2, seen);
            at++;
            continue;
        case RV_P_CHAR:
        case RV_P_SET:
            for (int c = 0; c < 256; c++)
                if (c >= 128 ? s->kind == RV_P_SET || s->a >= 128
                             : s->kind == RV_P_SET ? rv_set_has(&out->sets[s->a], (uint32_t)c) : s->a == c)
                    out->starts[c] = true;
            return;
        case RV_P_SPLIT:
            rv_pattern_starts(out, at + s->b, seen);
            at += s->a;
            continue;
        case RV_P_JUMP: at += s->a; continue;
        case RV_P_DONE:
        case RV_P_BACK: memset(out->starts, true, sizeof out->starts); return;
        default: at++; continue;
        }
    }
}

static void rv_pattern_free(RvPattern *p) {
    for (int i = 0; i < p->set_count; i++) free(p->sets[i].ranges);
    free(p->sets);
    free(p->outer);
    free(p->steps);
    free(p->source);
    memset(p, 0, sizeof *p);
}

static bool rv_pattern_read(RvPattern *out, const char *source) {
    memset(out, 0, sizeof *out);
    RvPatternReader r = {out, source, 0};
    rv_read_choices(&r);
    bool whole = r.p && !*r.p;
    if (whole) rv_step_add(&r, RV_P_DONE, 0, 0);
    out->outer = rv_malloc(sizeof(int32_t) * (size_t)(out->marks + 1));
    for (int i = 0, inside = -1, deep = 0; i < out->count && r.p; i++) {
        RvStep *s = &out->steps[i];
        s->inside = inside;
        if (s->kind == RV_P_MARK) {
            out->outer[s->a] = inside;
            inside = s->a;
            deep++;
        } else if (s->kind == RV_P_MOVED) {
            inside = out->outer[inside];
            deep--;
        }
        /* What comes of trying it depends on how many of the repeats around
         * it have taken nothing yet, so there's one for each number. */
        if (s->kind == RV_P_SPLIT || s->kind == RV_P_RUN) {
            s->memo = out->memos;
            out->memos += deep + 1;
        }
        /* \2 where there's only one group */
        if (s->kind == RV_P_BACK && s->a > out->groups) r.p = NULL;
    }
    if (!whole || !r.p) {
        rv_pattern_free(out);
        return false;
    }
    bool *seen = calloc((size_t)out->count, sizeof(bool));
    if (!seen) rv_out_of_memory();
    rv_pattern_starts(out, 0, seen);
    free(seen);
    return true;
}

/* ---- Running one ---- */

#define RV_TRIED_PAGE 256 /* positions in each piece of what was tried */

/* Something to go back to: a step to try from a place, a run that can be
 * shorter (down to `least`), or what a group's place was before. */
typedef struct { int32_t step; int32_t slot; int64_t at, least; } RvBack;

/* A run with no end takes all from `from` up to `to`. What comes after it was
 * tried from every place from `low` on, so those needn't be tried again. */
typedef struct { int64_t from, to, low; } RvStretch;

typedef struct {
    const RvPattern *p;
    const char *s;
    int64_t n;
    bool whole;          /* a match has to reach the end */
    RvStretch *stretches; /* the last one of each run, while `tried` is used */
    RvBack *back;
    size_t used, room;
    int64_t *slots;      /* where groups start and end, and then the marks */
    int64_t work;        /* steps since the last match */
    uint64_t **tried;    /* by page, or NULL while it's going quickly */
    size_t tried_words;  /* for each position */
    /* Most patterns need no more than these. */
    int64_t few_slots[8];
    RvBack few_back[16];
} RvMatcher;

static void rv_match_start(RvMatcher *m, const RvPattern *p, const char *s, int64_t n, bool whole) {
    memset(m, 0, offsetof(RvMatcher, few_slots));
    m->back = m->few_back;
    m->room = sizeof m->few_back / sizeof m->few_back[0];
    m->p = p;
    m->s = s;
    m->n = n;
    m->whole = whole;
    size_t slots = (size_t)(p->groups * 2 + 2 + p->marks);
    m->slots = slots <= sizeof m->few_slots / sizeof m->few_slots[0] ? m->few_slots : rv_malloc(sizeof(int64_t) * slots);
    m->tried_words = (size_t)(p->memos + 63) / 64;
}

static void rv_match_end(RvMatcher *m) {
    if (m->tried)
        for (int64_t i = 0; i <= m->n / RV_TRIED_PAGE; i++) free(m->tried[i]);
    free(m->tried);
    free(m->stretches);
    if (m->back != m->few_back) free(m->back);
    if (m->slots != m->few_slots) free(m->slots);
}

static void rv_match_back(RvMatcher *m, int step, int slot, int64_t at, int64_t least) {
    if (m->used == m->room) {
        m->room *= 2;
        bool few = m->back == m->few_back;
        RvBack *bigger = realloc(few ? NULL : m->back, sizeof(RvBack) * m->room);
        if (!bigger) rv_out_of_memory();
        if (few) memcpy(bigger, m->few_back, sizeof m->few_back);
        m->back = bigger;
    }
    m->back[m->used++] = (RvBack){step, slot, at, least};
}

/* Was this step tried at this place before? It's marked as tried now. */
static bool rv_match_tried(RvMatcher *m, int memo, int64_t at) {
    uint64_t **page = &m->tried[at / RV_TRIED_PAGE];
    if (!*page && !(*page = calloc(RV_TRIED_PAGE * m->tried_words, sizeof(uint64_t)))) rv_out_of_memory();
    uint64_t *word = &(*page)[(size_t)(at % RV_TRIED_PAGE) * m->tried_words + (size_t)memo / 64], bit = UINT64_C(1) << (memo % 64);
    bool tried = (*word & bit) != 0;
    *word |= bit;
    return tried;
}

/* The character at `at`, and where the next one starts. */
static inline uint32_t rv_match_char(const RvMatcher *m, int64_t at, int64_t *next) {
    unsigned char c = (unsigned char)m->s[at];
    *next = at + 1;
    if (c < 128) return c;
    uint32_t code;
    int size = rv_utf8_take(m->s + at, m->n - at, &code);
    if (size == 0) return 0xDC00u + c; /* a byte that isn't text */
    *next = at + size;
    return code;
}

static bool rv_match_edge(const RvMatcher *m, int64_t at) {
    bool before = false, after = false;
    int64_t next, start = at;
    if (at > 0) {
        do start--;
        while (start > 0 && at - start < 4 && ((unsigned char)m->s[start] & 0xC0) == 0x80);
        before = rv_is_word(rv_match_char(m, start, &next));
        if (next != at) before = false;
    }
    if (at < m->n) after = rv_is_word(rv_match_char(m, at, &next));
    return before != after;
}

/* Where a match that starts at `at` ends, or -1. *ran says how far the
 * first step reached, when it is a run that failed. */
static int64_t rv_match_at(RvMatcher *m, int64_t at, int64_t *ran) {
    const RvPattern *p = m->p;
    const RvStep *steps = p->steps;
    for (int i = 0; i < p->groups * 2 + 2 + p->marks; i++) m->slots[i] = -1;
    m->used = 0;
    *ran = -1;
    int step = 0;
    for (;;) {
        const RvStep *s = &steps[step];
        bool fits = true;
        int64_t next;
        m->work++;
        if (s->memo >= 0) {
            int still = 0; /* repeats around it that have taken nothing */
            if (m->tried)
                for (int i = s->inside; i >= 0 && m->slots[p->groups * 2 + 2 + i] == at; i = p->outer[i]) still++;
            if (m->tried && rv_match_tried(m, s->memo + still, at)) {
                fits = false;
                goto decided;
            }
            if (!m->tried && m->work > 20000 && !p->looks_back) {
                m->tried = calloc((size_t)(m->n / RV_TRIED_PAGE) + 1, sizeof(uint64_t *));
                m->stretches = calloc((size_t)p->memos, sizeof(RvStretch));
                if (!m->tried || !m->stretches) rv_out_of_memory();
                for (int i = 0; i < p->memos; i++) m->stretches[i].to = -1;
            }
        }
        switch (s->kind) {
        case RV_P_CHAR:
            fits = at < m->n && rv_match_char(m, at, &next) == (uint32_t)s->a;
            if (fits) at = next;
            step++;
            break;
        case RV_P_SET:
            fits = at < m->n && rv_set_has(&p->sets[s->a], rv_match_char(m, at, &next));
            if (fits) at = next;
            step++;
            break;
        case RV_P_RUN: {
            const RvStep *one = s + 1;
            const RvPatternSet *set = one->kind == RV_P_SET ? &p->sets[one->a] : NULL;
            int64_t least = s->a == 0 ? at : -1, count = 0, from = at;
            RvStretch *known = m->tried && s->b < 0 ? &m->stretches[s->memo] : NULL;
            while (at < m->n && (s->b < 0 || count < s->b)) {
                if (known && count >= s->a && at >= known->from && at <= known->to) {
                    m->work -= (known->to - at) / 8;
                    at = known->to;
                    break;
                }
                uint32_t c = rv_match_char(m, at, &next);
                if (set ? !rv_set_has(set, c) : c != (uint32_t)one->a) break;
                at = next;
                if (++count == s->a) least = at;
            }
            m->work += (at - from) / 8;
            if (from == at && s->a > 0) least = -1;
            if (step == 0) *ran = at;
            fits = least >= 0;
            if (fits && known && at > from) {
                if (known->to == at) {
                    if (known->from > from) known->from = from;
                    /* Taking nothing is for this run to try by itself. */
                    fits = s->a == 0 && known->low <= least;
                    at = fits ? least : known->low;
                } else *known = (RvStretch){from, at, at};
            }
            if (at > least && least >= 0) rv_match_back(m, step + 2, -2, at, least);
            step += 2;
            break;
        }
        case RV_P_SPLIT:
            rv_match_back(m, step + s->b, -1, at, 0);
            step += s->a;
            break;
        case RV_P_JUMP: step += s->a; break;
        case RV_P_SAVE:
            if (p->looks_back) {
                rv_match_back(m, 0, s->a, m->slots[s->a], 0);
                m->slots[s->a] = at;
            }
            step++;
            break;
        case RV_P_CLEAR:
            if (p->looks_back)
                for (int i = s->a * 2; i <= s->b * 2 + 1; i++) {
                    rv_match_back(m, 0, i, m->slots[i], 0);
                    m->slots[i] = -1;
                }
            step++;
            break;
        case RV_P_BACK: {
            int64_t from = m->slots[s->a * 2], to = m->slots[s->a * 2 + 1];
            if (from >= 0 && to >= from) {
                fits = m->n - at >= to - from && memcmp(m->s + at, m->s + from, (size_t)(to - from)) == 0;
                if (fits) at += to - from;
            }
            step++;
            break;
        }
        case RV_P_MARK: {
            int slot = p->groups * 2 + 2 + s->a;
            rv_match_back(m, 0, slot, m->slots[slot], 0);
            m->slots[slot] = at;
            step++;
            break;
        }
        case RV_P_MOVED:
            fits = m->slots[p->groups * 2 + 2 + s->a] != at;
            step++;
            break;
        case RV_P_START: fits = at == 0; step++; break;
        case RV_P_END: fits = at == m->n; step++; break;
        case RV_P_EDGE: fits = rv_match_edge(m, at); step++; break;
        case RV_P_NOT_EDGE: fits = !rv_match_edge(m, at); step++; break;
        default: /* done */
            if (!m->whole || at == m->n) return at;
            fits = false;
        }
    decided:
        while (!fits) {
            if (m->used == 0) return -1;
            RvBack *b = &m->back[m->used - 1];
            if (b->slot >= 0) {
                m->slots[b->slot] = b->at;
                m->used--;
                continue;
            }
            if (b->slot == -2) { /* the run, one character shorter */
                const RvStep *run = &steps[b->step - 2];
                RvStretch *known = m->tried && run->b < 0 ? &m->stretches[run->memo] : NULL;
                if (known && (b->at > known->to || b->at < known->from)) known = NULL;
                if (known && known->low < b->at) b->at = known->low;
                if (b->at <= b->least && run->a > 0) {
                    m->used--;
                    continue;
                }
                int64_t start = b->at > b->least ? b->at : b->least + 1;
                b->at = start;
                uint32_t code;
                do start--;
                while (start > b->least && b->at - start < 4 && ((unsigned char)m->s[start] & 0xC0) == 0x80);
                if (b->at - start > 1 && rv_utf8_take(m->s + start, b->at - start, &code) != b->at - start) start = b->at - 1;
                b->at = start;
                if (known && (start > b->least || run->a > 0)) known->low = start;
                step = b->step;
                at = start;
                if (start <= b->least) m->used--;
            } else {
                step = b->step;
                at = b->at;
                m->used--;
            }
            fits = true;
        }
    }
}

static RvPattern rv_patterns[16];
static int rv_patterns_used, rv_patterns_next;

static const RvPattern *rv_pattern(RV pattern, const char *method, RvWhere w) {
    if (pattern.kind != RV_TEXT) rv_stop(w, NULL, ".%s() needs a pattern as text, but got %s.", method, rv_brief(pattern));
    rv_uncut_text(pattern, "a pattern", w);
    const char *source = pattern.as.t->data;
    for (int i = 0; i < rv_patterns_used; i++)
        if (strcmp(rv_patterns[i].source, source) == 0) return &rv_patterns[i];
#if !defined(_WIN32) && !defined(RV_BOARD)
    static bool utf8 = false;
    if (!utf8) { /* so \w means the letters of every language */
        utf8 = true;
        if (!setlocale(LC_CTYPE, "C.UTF-8")) setlocale(LC_CTYPE, "en_US.UTF-8");
    }
#endif
    char why[256];
    RvPattern made;
    rv_pattern_trouble(source, why, sizeof why);
    if (why[0] || !rv_pattern_read(&made, source))
        rv_stop(w, "patterns are like \"[0-9]+\" (digits), \"a|b\" (either), \".*\" (anything).",
                "%s isn't a pattern I can read%s.", rv_brief(pattern), why);
    size_t size = strlen(source) + 1;
    made.source = memcpy(rv_malloc(size), source, size);
    /* Keep it, replacing the oldest when all the places are full. */
    int at = rv_patterns_used < 16 ? rv_patterns_used++ : (rv_patterns_next++ % 16);
    if (rv_patterns[at].source) rv_pattern_free(&rv_patterns[at]);
    rv_patterns[at] = made;
    return &rv_patterns[at];
}

/* True if all of the text fits the pattern: "2024".matches("[0-9]+"). */
static RV rv_m_matches(RV target, RV pattern, RvWhere w) {
    RV_FIELD_CALL(target, "matches", 1, pattern);
    if (target.kind != RV_TEXT) rv_no_method(target, "matches", w);
    RvMatcher m;
    int64_t ran;
    const RvPattern *p = rv_pattern(pattern, "matches", w);
    if (target.as.t->len > 0 && !p->starts[(unsigned char)target.as.t->data[0]]) return rv_bool(false);
    rv_match_start(&m, p, target.as.t->data, target.as.t->len, true);
    bool fits = rv_match_at(&m, 0, &ran) >= 0;
    rv_match_end(&m);
    return rv_bool(fits);
}

/* Every piece of the text that fits the pattern, in order. */
static RV rv_m_find_all(RV target, RV pattern, RvWhere w) {
    RV_FIELD_CALL(target, "find_all", 1, pattern);
    if (target.kind != RV_TEXT) rv_no_method(target, "find_all", w);
    const RvPattern *p = rv_pattern(pattern, "find_all", w);
    const char *s = target.as.t->data;
    int64_t n = target.as.t->len;
    RvList *out = rv_list_new(4);
    RvMatcher m;
    rv_match_start(&m, p, s, n, false);
    bool runs = p->steps[0].kind == RV_P_RUN && p->steps[0].b < 0 && !p->looks_back;
    for (int64_t at = 0; at <= n;) {
        if (at < n && !p->starts[(unsigned char)s[at]]) {
            at++;
            continue;
        }
        int64_t ran, end = rv_match_at(&m, at, &ran);
        if (end < 0) {
            /* A run that failed from here fails from further along it too. */
            if (runs && ran > at) at = ran;
            else
                do at++;
                while (at < n && ((unsigned char)s[at] & 0xC0) == 0x80);
            continue;
        }
        m.work = 0;
        if (m.stretches)
            for (int i = 0; i < p->memos; i++) m.stretches[i].to = -1;
        rv_list_push(out, rv_text_n(s + at, end - at));
        if (m.tried && m.tried[end / RV_TRIED_PAGE])
            memset(m.tried[end / RV_TRIED_PAGE] + (size_t)(end % RV_TRIED_PAGE) * m.tried_words, 0, sizeof(uint64_t) * m.tried_words);
        if (end > at) at = end;
        else
            do at++;
            while (at < n && ((unsigned char)s[at] & 0xC0) == 0x80);
    }
    rv_match_end(&m);
    return rv_list_value(out);
}

/* A character's number (its Unicode code point): "A".code() is 65. */
static RV rv_m_code(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "code", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "code", w);
    const unsigned char *s = (const unsigned char *)target.as.t->data;
    int64_t n = target.as.t->len;
    int64_t count = rv_utf8_count((const char *)s, n);
    if (count != 1)
        rv_stop(w, "take one character first, like word[0].code()",
                ".code() needs exactly one character, but got %s, which is %" PRId64 " characters.", rv_brief(target), count);
    int64_t code = n == 1 ? s[0] : n == 2 ? s[0] & 0x1F : n == 3 ? s[0] & 0x0F : s[0] & 0x07;
    for (int64_t i = 1; i < n; i++) code = (code << 6) | (s[i] & 0x3F);
    return rv_whole(code);
}

static RV rv_m_lines(RV target, RvWhere w) {
    RV_FIELD_CALL(target, "lines", 0, rv_nothing());
    if (target.kind != RV_TEXT) rv_no_method(target, "lines", w);
    return rv_lines_of(target.as.t->data, target.as.t->len);
}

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
        if (!rv_is_number(rv_item(list.as.l, i)))
            rv_stop(w, NULL, "%s only works on numbers, but the list has %s in it.", fn, rv_brief(rv_item(list.as.l, i)));
}

/* print: end is 0 new_line, 1 space, 2 nothing */
/* Where print writes: the output, or with <to: errors> standard error. */
static void rv_print_out(const char *data, size_t n, int to) {
    if (to == 0 || rv_testing) {
        rv_out(data, n);
        return;
    }
    fflush(stdout); /* so the two stay in order on a screen */
    fwrite(data, 1, n, stderr);
}

static RV rv_print(int argc, const RV *argv, int end, int to) {
    for (int i = 0; i < argc; i++) {
        if (i) rv_print_out(" ", 1, to);
        RV v = argv[i];
        if (v.kind == RV_TEXT) {
            rv_print_out(v.as.t->data, (size_t)v.as.t->len, to);
        } else {
            RvBuf b;
            rv_buf_init(&b);
            rv_show_into(&b, v, false);
            rv_print_out(b.data, (size_t)b.len, to);
            rv_buf_free(&b);
        }
    }
    if (end == 0) rv_print_out("\n", 1, to);
    else if (end == 1) rv_print_out(" ", 1, to);
    /* A line that isn't finished, like a question or a status, shows now. */
    if (end != 0 && !rv_testing) fflush(to == 0 ? stdout : stderr);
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
    if (!ok && (a->key.kind == RV_RECORD || b->key.kind == RV_RECORD)) {
        RV r = a->key.kind == RV_RECORD ? a->key : b->key;
        rv_stop(how->where, "say what to sort by, like <by: fn(p) = p.name>",
                "I don't know how to put %s values in order.", r.as.r->type->name);
    }
    if (!ok)
        rv_stop(how->where, NULL, "I can't sort this list, because %s.", rv_no_order(a->key, b->key, "it mixes kinds of values (like text and numbers)"));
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
            signed char *side = rv_alloc_atomic((size_t)n);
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
            rv_free(parts);
            rv_free(side);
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

/* LSD radix sort on 64-bit keys that sort the same way as the values,
 * 8 bits at a time. Stable. */
static void rv_radix_u64(RvPair *items, uint64_t *keys, int64_t n, bool high_first) {
    RvPair *scratch = rv_alloc(sizeof(RvPair) * (size_t)(n ? n : 1));
    uint64_t *kscratch = rv_alloc_atomic(sizeof(uint64_t) * (size_t)(n ? n : 1));
    if (high_first)
        for (int64_t i = 0; i < n; i++) keys[i] = ~keys[i];
    for (int shift = 0; shift < 64; shift += 8) {
        int64_t count[257] = {0};
        for (int64_t i = 0; i < n; i++) count[((keys[i] >> shift) & 0xFF) + 1]++;
        if (count[(keys[0] >> shift & 0xFF) + 1] == n) continue; /* every key has the same byte here */
        for (int b = 0; b < 256; b++) count[b + 1] += count[b];
        for (int64_t i = 0; i < n; i++) {
            int64_t at = count[(keys[i] >> shift) & 0xFF]++;
            scratch[at] = items[i];
            kscratch[at] = keys[i];
        }
        memcpy(items, scratch, sizeof(RvPair) * (size_t)n);
        memcpy(keys, kscratch, sizeof(uint64_t) * (size_t)n);
    }
    rv_free(scratch);
    rv_free(kscratch);
}

/* MSD radix sort on text, one byte at a time from `depth`. Bytes of UTF-8
 * sort the same way as the letters they stand for. Stable. */
static void rv_radix_text(RvPair *items, RvPair *scratch, int64_t n, int64_t depth, const RvSortHow *how) {
    while (n > 1) {
        if (n <= 32) {
            rv_insertion_sort(items, n, how);
            return;
        }
        /* Bucket 0 is "the text ends here", which comes first. */
        int64_t count[258] = {0};
        for (int64_t i = 0; i < n; i++) {
            RvText *t = items[i].key.as.t;
            int b = depth < t->len ? (unsigned char)t->data[depth] + 1 : 0;
            if (how->high_first) b = 256 - b;
            count[b + 1]++;
        }
        int64_t start[257];
        start[0] = 0;
        for (int b = 0; b < 256; b++) start[b + 1] = start[b] + count[b + 1];
        int64_t at[257];
        memcpy(at, start, sizeof at);
        for (int64_t i = 0; i < n; i++) {
            RvText *t = items[i].key.as.t;
            int b = depth < t->len ? (unsigned char)t->data[depth] + 1 : 0;
            if (how->high_first) b = 256 - b;
            scratch[at[b]++] = items[i];
        }
        memcpy(items, scratch, sizeof(RvPair) * (size_t)n);
        /* Texts that ended are all equal; sort each other bucket by the
         * next byte. The biggest bucket loops instead of recursing. */
        int ended = how->high_first ? 256 : 0;
        int64_t big = -1, big_n = 0;
        for (int b = 0; b <= 256; b++) {
            int64_t m = count[b + 1];
            if (b == ended || m < 2) continue;
            if (m > big_n) {
                if (big >= 0) rv_radix_text(items + start[big], scratch, big_n, depth + 1, how);
                big = b;
                big_n = m;
            } else {
                rv_radix_text(items + start[b], scratch, m, depth + 1, how);
            }
        }
        if (big < 0) return;
        items += start[big];
        n = big_n;
        depth++;
    }
}

/* Radix sort: for numbers (whole and decimal) and for text. Always stable. */
static void rv_radix_sort(RvPair *items, int64_t n, const RvSortHow *how) {
    if (n < 2) return;
    bool numbers = true, texts = true, wholes = true;
    for (int64_t i = 0; i < n; i++) {
        RV k = items[i].key;
        if (!rv_is_number(k)) numbers = false;
        if (k.kind != RV_WHOLE) wholes = false;
        if (k.kind != RV_TEXT) texts = false;
        if (!numbers && !texts) {
            bool ok;
            rv_order(items[0].key, k, &ok);
            if (!ok)
                rv_stop(how->where, NULL, "I can't sort this list, because %s.", rv_no_order(items[0].key, k, "it mixes kinds of values (like text and numbers)"));
            rv_stop(how->where, "use method merge or quick for other values.",
                    "radix sort works on numbers and text, but the list has %s in it.", rv_brief(k));
        }
    }
    if (texts) {
        RvPair *scratch = rv_alloc(sizeof(RvPair) * (size_t)n);
        rv_radix_text(items, scratch, n, 0, how);
        rv_free(scratch);
        return;
    }
    uint64_t *keys = rv_alloc_atomic(sizeof(uint64_t) * (size_t)n);
    for (int64_t i = 0; i < n; i++) {
        RV k = items[i].key;
        if (wholes) {
            keys[i] = (uint64_t)k.as.i ^ (1ULL << 63);
            continue;
        }
        if (k.kind == RV_WHOLE && (k.as.i > (1LL << 53) || k.as.i < -(1LL << 53))) {
            /* Too big to stand for exactly as a decimal: merge sort keeps
             * the exact order. */
            rv_free(keys);
            RvPair *scratch = rv_alloc(sizeof(RvPair) * (size_t)n);
            rv_merge_sort(items, scratch, n, how);
            rv_free(scratch);
            return;
        }
        double d = rv_as_double(k);
        if (d == 0) d = 0; /* -0 and 0 are the same number */
        uint64_t bits;
        memcpy(&bits, &d, sizeof bits);
        keys[i] = d != d ? ~0ULL : (bits >> 63) ? ~bits : bits ^ (1ULL << 63); /* nan comes last */
    }
    rv_radix_u64(items, keys, n, how->high_first);
    rv_free(keys);
}

/* Sort a long packed list of one kind of number where it is, or say false
 * and leave it as it was. Equal numbers look the same, so no one can tell
 * which method did it. Radix sort, 11 bits at a time from the lowest: each
 * number is moved a few times and never compared with another. */
#define RV_SORT_PACKED_FROM 200
static bool rv_sort_packed(RvList *l, bool high_first) {
#ifdef RV_BOARD
    return false; /* its counts take 96 KB, and a board has little more */
#endif
    int64_t n = l->len;
    if ((l->packed != RV_WHOLE && l->packed != RV_DECIMAL) || n < RV_SORT_PACKED_FROM) return false;
    if (l->packed == RV_DECIMAL)
        for (int64_t i = 0; i < n; i++) {
            double d = l->at.number[i].d;
            /* These two do look different from what they are equal to. */
            if (d != d || (d == 0 && signbit(d))) return false;
        }
    rv_may_change(&l->locked, l->copied);
    enum { BITS = 11, PARTS = 6, SLOTS = 1 << BITS };
    uint64_t *from = rv_alloc_atomic(sizeof(uint64_t) * (size_t)n), *to = rv_alloc_atomic(sizeof(uint64_t) * (size_t)n);
    int64_t(*count)[SLOTS] = rv_alloc_atomic(sizeof(int64_t) * PARTS * SLOTS);
    /* Turn each number into one that is in the same order without a sign. */
    uint64_t turn = high_first ? ~0ULL : 0;
    for (int64_t i = 0; i < n; i++) {
        uint64_t key = (uint64_t)l->at.number[i].i;
        if (l->packed == RV_DECIMAL && key >> 63) key = ~key;
        else key ^= 1ULL << 63;
        from[i] = key ^= turn;
        for (int part = 0; part < PARTS; part++) count[part][key >> (part * BITS) & (SLOTS - 1)]++;
    }
    for (int part = 0; part < PARTS; part++) {
        int64_t *c = count[part], at = 0;
        if (c[from[0] >> (part * BITS) & (SLOTS - 1)] == n) continue; /* the same in all of them */
        for (int i = 0; i < SLOTS; i++) {
            int64_t here = c[i];
            c[i] = at;
            at += here;
        }
        for (int64_t i = 0; i < n; i++) to[c[from[i] >> (part * BITS) & (SLOTS - 1)]++] = from[i];
        uint64_t *swap = from;
        from = to;
        to = swap;
    }
    for (int64_t i = 0; i < n; i++) {
        uint64_t key = from[i] ^ turn;
        l->at.number[i].i = (int64_t)(l->packed == RV_DECIMAL && !(key >> 63) ? ~key : key ^ 1ULL << 63);
    }
    rv_free(from);
    rv_free(to);
    rv_free(count);
    return true;
}

/* sort. method: 0 auto, 1 quick, 2 merge, 3 insertion, 4 radix.
 * stable: 0 yes, 1 no. Sorts the list in place and gives it back; a let
 * list is copied first, and the sorted copy given back. */
/* `sort(xs)` on a line of its own is there to change xs. */
static RV rv_in_place(RV list, const char *what, const char *copy, RvWhere w) {
    if (list.kind == RV_LIST && list.as.l->locked == RV_LOCKED) {
        char fix[120];
        snprintf(fix, sizeof fix, "make it with var, or keep the copy this gives back:\n    let %s = %s(...)", copy, what);
        rv_stop(w, fix, "this list was made with let, so %s can't change it in place.", what);
    }
    return list;
}

static RV rv_sort(RV list, int high_first, int method, int stable, RV by, RvWhere w) {
    rv_need_list(list, "sort", w);
    if (by.kind != RV_NOTHING && by.kind != RV_FUNC)
        rv_stop(w, NULL, "the by setting needs a function, like <by: fn(x) = x * 2>.");
    RvList *l = list.as.l;
    if (l->locked == RV_LOCKED) {
        /* A let list stays as it is: sort a copy and give that back. */
        RvList *copy = rv_list_part(l, 0, l->len);
        l = copy;
        list.as.l = copy;
    }
    if (method == 0 && by.kind == RV_NOTHING && rv_sort_packed(l, high_first != 0)) return list;
    int64_t n = l->len;
    RvPair *pairs = rv_alloc(sizeof(RvPair) * (size_t)(n ? n : 1));
    for (int64_t i = 0; i < n; i++) {
        pairs[i].item = rv_item(l, i);
        pairs[i].key = by.kind == RV_FUNC ? rv_call1(by, rv_item(l, i), w) : rv_item(l, i);
        if (l->len != n)
            rv_stop(w, "let the function only look at the item, and change the list before or after.",
                    "the <by> function changed how long the list is while it was being sorted.");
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
        rv_free(scratch);
    }
    }
    rv_may_change(&l->locked, l->copied);
    for (int64_t i = 0; i < n; i++) rv_put(l, i, pairs[i].item);
    rv_free(pairs);
    return list;
}

static RV rv_sum_of(RV list, RvWhere w) {
    int64_t whole = 0;
    double decimal = 0;
    bool is_decimal = false;
    for (int64_t i = 0; i < list.as.l->len; i++) {
        RV v = rv_item(list.as.l, i);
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
    RV best = rv_item(list.as.l, 0);
    for (int64_t i = 1; i < list.as.l->len; i++) {
        bool ok;
        int c = rv_order(rv_item(list.as.l, i), best, &ok);
        if (!ok)
            rv_stop(w, NULL, "%s can't compare the items in this list, because %s.", fn, rv_no_order(best, rv_item(list.as.l, i), "they are different kinds of values"));
        /* With nan in it, a list has no biggest or smallest number. */
        if (rv_is_nan(best)) continue;
        if ((biggest ? c > 0 : c < 0) || rv_is_nan(rv_item(list.as.l, i))) best = rv_item(list.as.l, i);
    }
    return best;
}

static RV rv_min(RV list, RvWhere w) { return rv_extreme(list, false, w); }
static RV rv_max(RV list, RvWhere w) { return rv_extreme(list, true, w); }

/* The same for a list written out in the call, as in min([a, b]): when they
 * are whole numbers, or decimals, no list is made. */
static inline RV rv_extreme_of(int64_t n, const RV *items, bool biggest, RvWhere w) {
    RV best = items[0];
    if (best.kind == RV_WHOLE) {
        for (int64_t i = 1; i < n; i++) {
            if (items[i].kind != RV_WHOLE) return rv_extreme(rv_list_of(n, items), biggest, w);
            if (biggest ? items[i].as.i > best.as.i : items[i].as.i < best.as.i) best = items[i];
        }
        return best;
    }
    for (int64_t i = 0; i < n; i++) {
        if (items[i].kind != RV_DECIMAL || rv_is_nan(items[i])) return rv_extreme(rv_list_of(n, items), biggest, w);
        if (biggest ? items[i].as.d > best.as.d : items[i].as.d < best.as.d) best = items[i];
    }
    return best;
}
static inline RV rv_min_of(int64_t n, const RV *items, RvWhere w) { return rv_extreme_of(n, items, false, w); }
static inline RV rv_max_of(int64_t n, const RV *items, RvWhere w) { return rv_extreme_of(n, items, true, w); }

/* A number setting like digits or width: whole, and 0 or more. */
static int64_t rv_places(RV v, const char *setting, RvWhere w) {
    if (!rv_is_number(v) || (v.kind == RV_DECIMAL && v.as.d != floor(v.as.d)) || rv_as_double(v) < 0)
        rv_stop(w, NULL, "the %s setting needs a whole number that is 0 or more, like <%s: 2>.", setting, setting);
    return v.kind == RV_WHOLE ? v.as.i : (int64_t)v.as.d;
}

static RV rv_round(RV x, RV digits, RvWhere w) {
    if (!rv_is_number(x)) rv_stop(w, NULL, "round needs a number, but got %s.", rv_type_name(x));
    int64_t places = rv_places(digits, "digits", w);
    if (x.kind == RV_WHOLE) return x;
    if (isnan(x.as.d) || isinf(x.as.d)) return x;
    if (x.as.d == floor(x.as.d)) /* nothing after the point to round */
        return places == 0 && x.as.d >= -RV_PAST_WHOLE && x.as.d < RV_PAST_WHOLE ? rv_whole((int64_t)x.as.d) : x;
    if (places >= 0 && places <= 9 && fabs(x.as.d) < 1e6) {
        /* The quick way, for all but the few that are too close to halfway
         * to tell. The last division gives the nearest decimal, just as
         * reading the digits would. */
        double moved = x.as.d * rv_tens[places], near = nearbyint(moved);
        if (fabs(moved) < 1e9 && fabs(fabs(moved - near) - 0.5) > 1e-6)
            return places == 0 ? rv_whole((int64_t)near) : rv_decimal(near / rv_tens[places]);
    }
    RvBuf b;
    rv_buf_init(&b);
    rv_fixed(x, places, &b);
    RV result = rv_decimal(strtod(b.data, NULL));
    if (places == 0) {
        errno = 0;
        long long whole = strtoll(b.data, NULL, 10);
        if (errno != ERANGE) result = rv_whole(whole);
    }
    rv_buf_free(&b);
    return result;
}

static RV rv_filter(RV list, RV f, RvWhere w) {
    rv_need_list(list, "filter", w);
    RvList *src = rv_list_part(list.as.l, 0, list.as.l->len); /* f may change the list */
    RvList *out = rv_list_new(src->len);
    for (int64_t i = 0; i < src->len; i++)
        if (rv_truthy(rv_call1(f, rv_item(src, i), w))) rv_list_push(out, rv_item(src, i));
    return rv_list_value(out);
}

static RV rv_map(RV list, RV f, RvWhere w) {
    rv_need_list(list, "map", w);
    RvList *src = rv_list_part(list.as.l, 0, list.as.l->len); /* f may change the list */
    RvList *out = rv_list_new(src->len);
    for (int64_t i = 0; i < src->len; i++) rv_list_push(out, rv_call1(f, rv_item(src, i), w));
    return rv_list_value(out);
}

/* take: items of a list or letters of text; from_end is 0 for start, 1 for end */
static RV rv_take(RV list, RV count, int from_end, RvWhere w) {
    if (list.kind != RV_TEXT) rv_need_list(list, "take", w);
    if (!rv_is_number(count) || rv_as_double(count) < 0) rv_stop(w, NULL, "take needs a count that is 0 or more.");
    if (count.kind == RV_DECIMAL && floor(count.as.d) != count.as.d) rv_stop(w, NULL, "take needs a whole number of items, but got %s.", rv_brief(count));
    int64_t n = count.kind == RV_WHOLE ? count.as.i : rv_as_double(count) >= 9e18 ? INT64_MAX : (int64_t)count.as.d;
    if (list.kind == RV_TEXT) {
        const char *s = list.as.t->data;
        int64_t len = list.as.t->len, letters = rv_utf8_count(s, len);
        if (n >= letters) return list;
        int64_t cut = rv_utf8_offset(s, len, from_end ? letters - n : n);
        return from_end ? rv_text_n(s + cut, len - cut) : rv_text_n(s, cut);
    }
    RvList *src = list.as.l;
    if (n > src->len) n = src->len;
    return rv_list_value(rv_list_part(src, from_end ? src->len - n : 0, n));
}

static RV rv_join(RV list, RV with, RvWhere w) {
    rv_need_list(list, "join", w);
    if (with.kind != RV_TEXT) rv_stop(w, NULL, "the with setting needs text in quotes, like <with: \", \">.");
    RvBuf b;
    rv_buf_init(&b);
    for (int64_t i = 0; i < list.as.l->len; i++) {
        if (i) rv_buf_add(&b, with.as.t->data, with.as.t->len);
        rv_show_into(&b, rv_item(list.as.l, i), false);
    }
    return rv_buf_done(&b);
}

static RV rv_to_text(RV v) { return rv_show(v, false); }

/* Is a whole number past 64 bits, written out, exactly this decimal? Two
 * ids that differ would become the same number if it were only rounded. */
static bool rv_digits_kept(const char *digits, double d) {
    char buf[400];
    if (*digits == '+') digits++;
    bool negative = *digits == '-';
    if (negative) digits++;
    while (*digits == '0') digits++;
    snprintf(buf, sizeof buf, "%.0f", fabs(d));
    size_t n = strspn(digits, "0123456789");
    return strlen(buf) == n && memcmp(buf, digits, n) == 0;
}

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
            const char *text_end = v.as.t->data + v.as.t->len; /* a \u{0} isn't the end */
            if (rest == text_end && errno == 0) return rv_whole(whole);
            /* Decimal digits only: strtod alone would also read "0x10" as 16. */
            const char *stop = s + strspn(s, "0123456789+-.eE");
            const char *after = stop;
            while (isspace((unsigned char)*after)) after++;
            if (after == text_end) {
                double d = strtod(s, &end);
                if (end == stop) {
                    if (isinf(d)) rv_stop(w, NULL, "%s is too big to be a number (the most is about 1.8e308).", rv_brief(v));
                    if (rest == text_end && !rv_digits_kept(s, d))
                        rv_stop(w, "keep it as text, or write it with a point if it may be rounded.",
                                "%s has more digits than a number can hold exactly.", rv_brief(v));
                    return rv_decimal(d);
                }
            }
        }
    }
    rv_stop(w, NULL, "%s is not a number.", rv_brief(v));
    return rv_nothing();
}

#ifdef RV_BOARD
static int rv_hw_getc(void) {
    int c;
    while ((c = rv_hw_read()) < 0) rv_hw_delay(1);
    return c;
}
#endif

static bool rv_input_has_ended;

/* ------------------------------------------------------------ keys
 *
 * system.read_key: one key at a time, as it's pressed, for line editors
 * and menus. The first call puts the terminal in key mode (nothing typed
 * shows, Ctrl-C arrives as a key); input(), running a program and the
 * end of the program put it back. */

#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)

static struct termios rv_keys_before;
static bool rv_keys_on, rv_keys_cleanup_set;

static void rv_keys_pause(void) {
    if (!rv_keys_on) return;
    tcsetattr(0, TCSADRAIN, &rv_keys_before);
    rv_keys_on = false;
}

static void rv_keys_begin(void) {
    if (rv_keys_on || !isatty(0) || tcgetattr(0, &rv_keys_before) != 0) return;
    struct termios keys = rv_keys_before;
    keys.c_lflag &= ~(tcflag_t)(ICANON | ECHO | ISIG | IEXTEN);
    keys.c_iflag &= ~(tcflag_t)(IXON | ICRNL | INLCR);
    keys.c_cc[VMIN] = 1;
    keys.c_cc[VTIME] = 0;
    if (tcsetattr(0, TCSADRAIN, &keys) != 0) return;
    rv_keys_on = true;
    if (!rv_keys_cleanup_set) {
        rv_keys_cleanup_set = true;
        atexit(rv_keys_pause);
    }
}

/* Bytes stdio has read ahead and not given out yet. */
static bool rv_stdin_buffered(void) {
#if defined(__GLIBC__)
    return stdin->_IO_read_ptr < stdin->_IO_read_end;
#elif defined(__APPLE__) || defined(__FreeBSD__)
    return stdin->_r > 0;
#else
    return false;
#endif
}

/* The next byte, or -1 if none comes within a tenth of a second (the rest
 * of a key like an arrow arrives at once; Escape alone has no rest). */
static int rv_key_byte_soon(void) {
    if (!rv_stdin_buffered()) {
        struct pollfd p = {0, POLLIN, 0};
        if (poll(&p, 1, 100) <= 0) return -1;
    }
    int c = fgetc(stdin);
    return c == EOF ? -1 : c;
}

static RV rv_key_named(const char *mods, const char *name) {
    char both[64];
    snprintf(both, sizeof both, "%s%s", mods, name);
    return rv_text(both);
}

/* After Escape: an arrow or another key with a name, or Alt with a key. */
static RV rv_key_escape(void) {
    int c = rv_key_byte_soon();
    if (c < 0) return rv_text("escape");
    if (c != '[' && c != 'O') {
        if (c == 27) return rv_text("escape");
        if (c >= 32 && c < 127) {
            char alt[8] = "alt-";
            alt[4] = (char)c;
            alt[5] = 0;
            return rv_text(alt);
        }
        return rv_text("escape");
    }
    /* ESC [ numbers ; modifier final */
    int numbers[2] = {0, 0}, count = 0;
    int final = -1;
    for (int i = 0; i < 16; i++) {
        int b = rv_key_byte_soon();
        if (b < 0) break;
        if (b >= '0' && b <= '9') {
            if (count == 0) count = 1;
            numbers[count - 1] = numbers[count - 1] * 10 + (b - '0');
        } else if (b == ';') {
            if (count == 0) count = 1;
            if (count < 2) count++;
        } else {
            final = b;
            break;
        }
    }
    int modifier = count == 2 ? numbers[1] : 1;
    const char *mods = modifier == 2 ? "shift-" : modifier == 3 ? "alt-" : modifier == 5 ? "ctrl-"
                     : modifier == 6 ? "ctrl-shift-" : "";
    switch (final) {
    case 'A': return rv_key_named(mods, "up");
    case 'B': return rv_key_named(mods, "down");
    case 'C': return rv_key_named(mods, "right");
    case 'D': return rv_key_named(mods, "left");
    case 'H': return rv_key_named(mods, "home");
    case 'F': return rv_key_named(mods, "end");
    case 'Z': return rv_text("shift-tab");
    case 'P': return rv_key_named(mods, "f1");
    case 'Q': return rv_key_named(mods, "f2");
    case 'R': return rv_key_named(mods, "f3");
    case 'S': return rv_key_named(mods, "f4");
    case '~':
        switch (numbers[0]) {
        case 1: case 7: return rv_key_named(mods, "home");
        case 2: return rv_key_named(mods, "insert");
        case 3: return rv_key_named(mods, "delete");
        case 4: case 8: return rv_key_named(mods, "end");
        case 5: return rv_key_named(mods, "page_up");
        case 6: return rv_key_named(mods, "page_down");
        case 15: return rv_key_named(mods, "f5");
        case 17: return rv_key_named(mods, "f6");
        case 18: return rv_key_named(mods, "f7");
        case 19: return rv_key_named(mods, "f8");
        case 20: return rv_key_named(mods, "f9");
        case 21: return rv_key_named(mods, "f10");
        case 23: return rv_key_named(mods, "f11");
        case 24: return rv_key_named(mods, "f12");
        }
    }
    return rv_text("unknown");
}

static RV rv_system_read_key(RvWhere w) {
    (void)w;
    fflush(stdout);
    rv_keys_begin();
    int c = fgetc(stdin);
    if (c == EOF) {
        rv_input_has_ended = true;
        return rv_nothing();
    }
    if (c == '\r' || c == '\n') return rv_text("enter");
    if (c == '\t') return rv_text("tab");
    if (c == 127 || c == 8) return rv_text("backspace");
    if (c == 27) return rv_key_escape();
    if (c == 0) return rv_text("ctrl-space");
    if (c < 27) {
        char name[8] = "ctrl-";
        name[5] = (char)('a' + c - 1);
        name[6] = 0;
        return rv_text(name);
    }
    if (c < 32) return rv_text("unknown");
    /* A character: one byte, or the lead byte and the rest of its UTF-8. */
    char ch[5] = {(char)c, 0, 0, 0, 0};
    int more = (c & 0xE0) == 0xC0 ? 1 : (c & 0xF0) == 0xE0 ? 2 : (c & 0xF8) == 0xF0 ? 3 : 0;
    for (int i = 1; i <= more; i++) {
        int b = fgetc(stdin);
        if (b == EOF) break;
        ch[i] = (char)b;
    }
    return rv_text(ch);
}

#else

static void rv_keys_pause(void) {}
static RV rv_system_read_key(RvWhere w) {
    rv_stop(w, NULL, "system.read_key doesn't work " RV_NOT_HERE " yet.");
    return rv_nothing();
}

#endif

static RV rv_input(int argc, RV prompt) {
    rv_keys_pause();
    if (argc > 0) {
        RV shown = rv_show(prompt, false);
        rv_out(shown.as.t->data, (size_t)shown.as.t->len);
    }
    fflush(stdout);
    RvBuf b;
    rv_buf_init(&b);
    int c;
#ifdef RV_BOARD
    /* A line typed into the serial monitor: wait for each byte. */
#define fgetc(f) rv_hw_getc()
#endif
    while ((c = fgetc(stdin)) != EOF && c != '\n') {
        char ch = (char)c;
        rv_buf_add(&b, &ch, 1);
    }
    if (c == EOF && b.len == 0) rv_input_has_ended = true;
    if (b.len > 0 && b.data[b.len - 1] == '\r') b.len--;
    return rv_buf_done(&b);
}

/* 1234567.5 as 1,234,567.5, or with lakhs as 12,34,567.5. A number with
 * an e in it, like 1e+20, stays as it is. */
static void rv_add_commas(RvBuf *number, bool lakhs) {
    int64_t start = number->len > 0 && number->data[0] == '-', end = start;
    while (end < number->len && number->data[end] >= '0' && number->data[end] <= '9') end++;
    if (end - start < 4 || memchr(number->data, 'e', (size_t)number->len)) return;
    RvBuf out;
    rv_buf_init(&out);
    for (int64_t i = 0; i < number->len; i++) {
        int64_t left = end - i;
        if (i > start && i < end && (left == 3 || (left > 3 && (lakhs ? (left - 3) % 2 == 0 : left % 3 == 0)))) rv_buf_cstr(&out, ",");
        rv_buf_add(&out, number->data + i, 1);
    }
    number->len = 0;
    rv_buf_add(number, out.data, out.len);
    rv_buf_free(&out);
}

/* A value inside { } in text, with its digits, width, align and commas settings.
 * digits is nothing for "as many as needed". */
static void rv_buf_slot(RvBuf *b, RV v, RV digits, RV width, int align, int commas, int using, RvWhere w) {
    /* `using text <digits: 2>` is for the numbers after it, and leaves the rest as they are. */
    if (using && !rv_is_number(v)) {
        if (using & 1) digits = rv_nothing();
        if (using & 2) commas = 0;
    }
    if (!commas && digits.kind == RV_NOTHING && width.kind == RV_WHOLE && width.as.i == 0) {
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
    if (commas) {
        if (!rv_is_number(v)) rv_stop(w, NULL, "<commas: ...> only works on numbers, but this is %s.", rv_type_name(v));
        rv_add_commas(&piece, commas == 2);
    }
    int64_t wanted = rv_places(width, "width", w);
    int64_t have = rv_utf8_count(piece.data, piece.len);
    int64_t pad = wanted > have ? wanted - have : 0;
    int64_t before = align == 1 ? pad : align == 2 ? pad / 2 : 0;
    for (int64_t i = 0; i < before; i++) rv_buf_add(b, " ", 1);
    rv_buf_add(b, piece.data, piece.len);
    for (int64_t i = before; i < pad; i++) rv_buf_add(b, " ", 1);
    rv_buf_free(&piece);
}

/* --- built-ins used as values, like map(xs, text) or <by: round> --- */

#define RV_UNUSED (void)self, (void)argc, (void)s
static RV rvb_print(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_print(argc, argv, 0, 0); }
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
/* The character with this number: character(65) is "A". */
static RV rv_character(RV code, RvWhere w) {
    if (code.kind == RV_DECIMAL && code.as.d >= 0 && code.as.d <= 0x10FFFF && code.as.d == floor(code.as.d)) code = rv_whole((int64_t)code.as.d);
    if (code.kind != RV_WHOLE || code.as.i < 0 || code.as.i > 0x10FFFF)
        rv_stop(w, NULL, "character needs a character's number, 0 to 1114111, but got %s.", rv_brief(code));
    if (code.as.i >= 0xD800 && code.as.i <= 0xDFFF)
        rv_stop(w, NULL, "%s isn't a character: 55296 to 57343 are kept for UTF-16's surrogate pairs.", rv_brief(code));
    RvBuf b;
    rv_buf_init(&b);
    rv_utf8_put(&b, (uint32_t)code.as.i);
    return rv_buf_done(&b);
}
/* kind(v): the name of the kind of value, in the words types use. */
static RV rv_kind(RV v) {
    switch (v.kind) {
    case RV_BOOL: return rv_text("bool");
    case RV_WHOLE:
    case RV_DECIMAL: return rv_text("number");
    case RV_TEXT: return rv_text("text");
    case RV_LIST: return rv_text("list");
    case RV_DICT: return rv_text("dict");
    case RV_RESULT: return rv_text("result");
    case RV_FUNC: return rv_text("function");
    case RV_RECORD: return rv_text(v.as.r->type->name);
    case RV_POINTER:
    case RV_OWNED: return rv_text("pointer");
    case RV_TASK: return rv_text("task");
    default: return rv_text("nothing");
    }
}
static RV rvb_kind(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_kind(argv[0]); }
static RV rvb_character(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_character(argv[0], RV_NOWHERE); }
static RV rvb_number(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_to_number(argv[0], RV_NOWHERE); }
/* stop("message"): a program or library stopping on purpose. */
static RV rv_stop_with(RV message, RvWhere w) {
    RV shown = rv_show(message, false);
    rv_stop(w, NULL, "%s", shown.as.t->data);
    return rv_nothing();
}
static RV rvb_stop(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_stop_with(argv[0], RV_NOWHERE); }

static RV rvb_input(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_input(argc, argc ? argv[0] : rv_nothing()); }

static RV rv_builtin(RvCode code, const char *name, const char *params, int nparams, int nrequired) {
    RV f = rv_closure(code, name, params, nparams, nrequired, 0, NULL);
    f.as.f->builtin = true;
    return f;
}

/* ---------------------------------------------------- errors as values */

static RV rv_result(bool ok, RV value) {
    RvResult *r = rv_alloc(sizeof(RvResult));
    r->ok = ok;
    r->value = value;
    RV v;
    v.kind = RV_RESULT;
    v.as.res = r;
    return v;
}

static RV rv_ok(RV value) { return rv_result(true, value); }
static RV rv_err(RV message) { return rv_result(false, message); }

static inline bool rv_is_result(RV v, bool ok) { return v.kind == RV_RESULT && v.as.res->ok == ok; }

/* For `value?` in a function: an err(...) or nothing goes straight back to
 * the caller. */
static inline bool rv_passes_up(RV v) { return v.kind == RV_NOTHING || rv_is_result(v, false); }

/* For `value?`: what's inside an ok(...). Any other value (not nothing)
 * is there, so it's itself. */
static RV rv_try_value(RV v, RvWhere w) {
    (void)w;
    return v.kind == RV_RESULT ? v.as.res->value : v;
}

/* `value?` outside any function: there's no caller to give an err(...)
 * to, so the program stops with it. */
static RV rv_try_top(RV v, RvWhere w) {
    if (v.kind == RV_NOTHING) rv_stop(w, NULL, "this is nothing, so ? stopped the program here.");
    if (rv_is_result(v, false)) {
        RV message = rv_show(v.as.res->value, false);
        rv_stop(w, NULL, "%s", message.as.t->data);
    }
    return rv_try_value(v, w);
}

/* A call on a line of its own, whose value nothing looks at. An err(...)
 * thrown away would let the program carry on as if it had worked, so it
 * stops here instead. (The checker finds most of these before running.) */
static void rv_heard(RV v, RvWhere w) {
    if (!rv_is_result(v, false)) return;
    RV message = rv_show(v.as.res->value, false);
    rv_stop(w, "look at the result with match, or pass the failure on with ?.\nTo ignore it on purpose, write: let _ = ...",
            "this failed, and nothing looked at the result: %s", message.as.t->data);
}

/* map(items, save) as a line of its own: a failure of one of them. */
static void rv_heard_each(RV v, RvWhere w) {
    if (v.kind != RV_LIST) return;
    for (int64_t i = 0; i < v.as.l->len; i++) rv_heard(rv_item(v.as.l, i), w);
}

/* attempt(f): run f, and give back ok(what it gives back), or err(why) if
 * it stopped, so any mistake can be handled instead of ending the program.
 * A result f gives back is passed on as it is. */

#ifdef RV_WEB
typedef struct {
    RV f, got;
    RvWhere w;
} RvAttemptCall;
/* The page calls this inside a JavaScript try, and gives back 1 if a stop
 * threw instead of it finishing. */
RV_WEB_IMPORT("attempt") int rv_web_attempt(RvAttemptCall *call);
RV_WEB_EXPORT("rove_attempt_run") void rove_attempt_run(RvAttemptCall *call) {
    call->got = rv_call(call->f, 0, NULL, call->w);
}
#endif

static RV rv_attempt_failed(RvAttempt *a) {
    if (a->place[0] == 0) return rv_err(rv_text(a->message));
    char why[sizeof a->message + sizeof a->place];
    snprintf(why, sizeof why, "%s%s", a->message, a->place);
    return rv_err(rv_text(why));
}

static RV rv_attempt(RV f, int show_place, RvWhere w) {
    if (f.kind != RV_FUNC)
        rv_stop(w, "put fn() = in front, so attempt is what runs it, like: attempt(fn() = number(t))",
                "attempt needs a function to run, but got %s.", rv_type_name(f));
    RvAttempt *a = rv_alloc(sizeof(RvAttempt));
    a->show_place = show_place;
    a->place[0] = 0;
    a->outer = rv_attempts;
    a->depth = rv_depth;
    a->library_depth = rv_library_depth;
    a->set_aside = rv_set_aside_count;
    a->sections = rv_section_depth;
    a->lines = rv_open_lines;
    a->tasks = rv_task_mark();
    a->task = NULL;
#ifdef RV_LIBRARY
    a->outermost = false;
#endif
    rv_attempts = a;
#ifdef RV_WEB
    RvAttemptCall *call = rv_alloc(sizeof(RvAttemptCall));
    call->f = f;
    call->w = w;
    if (rv_web_attempt(call) != 0) {
        rv_attempts = a->outer;
        rv_depth = a->depth;
        rv_library_depth = a->library_depth;
        rv_stand_ins_back_to(a->set_aside);
        rv_section_depth = a->sections;
        rv_lines_close_to(a->lines);
        rv_tasks_cancel(a->tasks);
        return rv_attempt_failed(a);
    }
    rv_attempts = a->outer;
    return call->got.kind == RV_RESULT ? call->got : rv_ok(call->got);
#endif
    if (setjmp(a->jump) != 0) {
        rv_attempts = a->outer;
        rv_depth = a->depth;
        rv_library_depth = a->library_depth;
        rv_stand_ins_back_to(a->set_aside);
        rv_section_depth = a->sections;
        rv_lines_close_to(a->lines);
        rv_tasks_cancel(a->tasks);
        return rv_attempt_failed(a);
    }
    RV got = rv_call(f, 0, NULL, w);
    rv_attempts = a->outer;
    return got.kind == RV_RESULT ? got : rv_ok(got);
}

/* ------------------------------------------------------------- tasks */

/* Keep a new task with the one that started it. */
static void rv_task_keep(RvTask *t) {
    RvRunner *me = rv_runner;
    if (me->started_count == me->started_cap) {
        me->started_cap = me->started_cap ? me->started_cap * 2 : 16;
        me->started = rv_malloc_realloc(me->started, me->started_cap * sizeof(RvTask *));
    }
    me->started[me->started_count++] = t;
}

/* A task that ended well needs no looking after, nor does one that
 * something waited for. */
static void rv_tasks_tidy(RvRunner *r) {
    size_t kept = 0;
    for (size_t i = 0; i < r->started_count; i++) {
        RvTask *t = r->started[i];
        bool well = t->done && (t->looked || t->cancelled || (!t->stopped && !(t->value.kind == RV_RESULT && !t->value.as.res->ok)));
        if (!well) r->started[kept++] = t;
    }
    r->started_count = kept;
}

/* Run a task's call, here and now. Whatever stops it stays in the task. */
static void rv_task_run(RvTask *t) {
    RvAttempt *a = rv_alloc(sizeof(RvAttempt));
    a->show_place = false;
    a->place[0] = 0;
    a->outer = rv_attempts;
    a->depth = rv_depth;
    a->library_depth = rv_library_depth;
    a->set_aside = rv_set_aside_count;
    a->sections = rv_section_depth;
    a->lines = rv_open_lines;
    a->tasks = rv_task_mark();
    a->task = t;
#ifdef RV_LIBRARY
    a->outermost = false;
#endif
    rv_attempts = a;
    bool stopped;
#ifdef RV_WEB
    RvAttemptCall *call = rv_alloc(sizeof(RvAttemptCall));
    call->f = t->f;
    call->w = t->from;
    stopped = rv_web_attempt(call) != 0;
    if (!stopped) t->value = call->got;
#else
    stopped = setjmp(a->jump) != 0;
    if (!stopped) t->value = rv_call(t->f, 0, NULL, t->from);
#endif
    rv_attempts = a->outer;
    if (stopped) {
        rv_depth = a->depth;
        rv_library_depth = a->library_depth;
        rv_stand_ins_back_to(a->set_aside);
        rv_section_depth = a->sections;
        rv_lines_close_to(a->lines);
        rv_tasks_cancel(a->tasks);
        t->stopped = !t->cancelled;
        t->message = rv_kept_words(a->message);
    }
}

#ifdef RV_TASKS
/* How deep functions in a task can call each other: its stack is smaller
 * than the program's own, by as much. */
#ifdef RV_LIBRARY
#define RV_TASK_DEPTH RV_MAX_DEPTH
#else
#define RV_TASK_DEPTH (RV_MAX_DEPTH / 16)
#endif
#define RV_TASK_STACK ((size_t)1 << 26)

static pthread_mutex_t rv_turn_lock = PTHREAD_MUTEX_INITIALIZER;
static RvRunner *rv_has_turn = &rv_program_runner; /* or NULL: everyone waits for something */
static RvRunner *rv_line_first = NULL, *rv_line_last = NULL;
static int rv_waiting_outside = 0; /* for something that isn't a task */
static bool rv_program_over = false;
/* Cancelled tasks that only need the turn to end. A program that starts and
 * cancels tasks without ever waiting lets these go first, or their threads
 * would pile up. */
#define RV_MOST_ENDING 32
static int rv_tasks_ending = 0;

/* These have rv_turn_lock. */
static void rv_turn_join(RvRunner *r) {
    if (r->task && r->task->cancelled) { /* it only has to end: that first, so they don't pile up */
        r->after = rv_line_first;
        rv_line_first = r;
        if (!rv_line_last) rv_line_last = r;
        return;
    }
    r->after = NULL;
    if (rv_line_last) rv_line_last->after = r;
    else rv_line_first = r;
    rv_line_last = r;
}

static void rv_turn_give(void) {
    /* If all that's left waits for a task, wake one, which then says so. */
    if (!rv_line_first && !rv_waiting_outside)
        for (RvRunner *r = rv_runners; r && !rv_line_first; r = r->next)
            if (r->waiting) {
                r->waiting = false;
                rv_turn_join(r);
            }
    RvRunner *r = rv_line_first;
    __atomic_store_n(&rv_has_turn, r, __ATOMIC_RELEASE);
    if (!r) return;
    rv_line_first = r->after;
    if (!rv_line_first) rv_line_last = NULL;
    pthread_cond_signal(&r->my_turn);
}

/* The turn often comes back within microseconds, as when a task never waits.
 * Waking a thread on another processor core takes longer than that, so this
 * looks for a moment before it sleeps. */
static void rv_turn_wait(RvRunner *me) {
    static int cores = 0;
    if (!cores) cores = (int)sysconf(_SC_NPROCESSORS_ONLN);
    if (cores > 1 && rv_has_turn != me) {
        pthread_mutex_unlock(&rv_turn_lock);
        for (int i = 0; i < 4000 && __atomic_load_n(&rv_has_turn, __ATOMIC_ACQUIRE) != me; i++) {
#if defined(__x86_64__)
            __asm__ volatile("pause");
#elif defined(__aarch64__)
            __asm__ volatile("isb");
#endif
        }
        pthread_mutex_lock(&rv_turn_lock);
    }
    while (rv_has_turn != me) pthread_cond_wait(&me->my_turn, &rv_turn_lock);
}

/* Put away what belongs to this one, before another gets the turn. What
 * its functions keep on the stack or in registers stays where the
 * collector finds it. */
static void __attribute__((noinline)) rv_runner_leaves(RvRunner *me) {
    volatile char here = 0;
    me->stack_bottom = (char *)&here;
    me->frame = rv_hidden_register();
    setjmp(me->registers);
    me->stack_top = rv_stack_top;
    me->depth = rv_depth;
    me->library_depth = rv_library_depth;
    int calls = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
    if (calls > me->library_cap) {
        me->library_cap = calls * 2;
        me->library_calls = rv_malloc_realloc(me->library_calls, (size_t)me->library_cap * sizeof(RvWhere));
    }
    if (calls) memcpy(me->library_calls, rv_library_calls, (size_t)calls * sizeof(RvWhere));
    /* What it set aside stands in again for the others. */
    int aside = rv_set_aside_count;
    if (aside > me->set_aside_cap) {
        me->set_aside_cap = aside * 2;
        me->set_aside = rv_malloc_realloc(me->set_aside, (size_t)me->set_aside_cap * sizeof(int));
    }
    if (aside) memcpy(me->set_aside, rv_set_aside, (size_t)aside * sizeof(int));
    me->set_aside_count = aside;
    rv_stand_ins_back_to(0);
    me->section_stack = rv_section_stack;
    me->section_depth = rv_section_depth;
    me->section_cap = rv_section_cap;
    me->attempts = rv_attempts;
    me->open_lines = rv_open_lines;
    me->called_from = rv_called_from;
    me->in_test = rv_in_test;
}

static void rv_runner_returns(RvRunner *me) {
    rv_runner = me;
    rv_stack_top = me->stack_top;
    rv_depth = me->depth;
    rv_library_depth = me->library_depth;
    int calls = rv_library_depth < RV_MAX_LIBRARY_CALLS ? rv_library_depth : RV_MAX_LIBRARY_CALLS;
    if (calls) memcpy(rv_library_calls, me->library_calls, (size_t)calls * sizeof(RvWhere));
    for (int i = 0; i < me->set_aside_count; i++) {
        rv_set_aside[i] = me->set_aside[i];
        rv_pretending[me->set_aside[i]] = false;
    }
    rv_set_aside_count = me->set_aside_count;
    rv_section_stack = me->section_stack;
    rv_section_depth = me->section_depth;
    rv_section_cap = me->section_cap;
    rv_attempts = me->attempts;
    rv_open_lines = me->open_lines;
    rv_called_from = me->called_from;
    /* What a task prints during a test belongs to the test. */
    if (!me->task) rv_in_test = me->in_test;
}

/* A task that was cancelled ends at the first place where it would get the
 * turn back: straight to the end of rv_task_run, past any attempt(...). */
static void rv_task_check_cancelled(void) {
    RvTask *t = rv_runner->task;
    if (!t || !t->cancelled) return;
    while (rv_attempts->task != t) rv_attempts = rv_attempts->outer;
    longjmp(rv_attempts->jump, 1);
}

/* Before waiting for something outside the program, let another task run.
 * Gives back whether it did, for rv_turn_back. In between, nothing may
 * touch a Rove value or anything in this file that can change. */
static bool rv_turn_away(void) {
    if (!rv_tasks_alive || rv_program_over) return false;
    rv_runner_leaves(rv_runner);
    pthread_mutex_lock(&rv_turn_lock);
    rv_waiting_outside++;
    rv_turn_give();
    pthread_mutex_unlock(&rv_turn_lock);
    return true;
}

/* The same, for one that has something to clean up when it's cancelled. */
static void rv_turn_back_first(bool went, RvRunner *me) {
    if (!went) return;
    pthread_mutex_lock(&rv_turn_lock);
    rv_waiting_outside--;
    rv_turn_join(me);
    if (!rv_has_turn) rv_turn_give();
    rv_turn_wait(me);
    pthread_mutex_unlock(&rv_turn_lock);
    rv_runner_returns(me);
}

static void rv_turn_back(bool went, RvRunner *me) {
    int why = errno;
    rv_turn_back_first(went, me);
    if (went) rv_task_check_cancelled();
    errno = why;
}

/* poll, for a task: it also ends when the task is cancelled. That sends
 * the thread a signal, SIGURG, which is held back except while it waits
 * here, so it can't come just before the wait and be missed. Where there's
 * no ppoll for that, it also looks once a second. Less than 0 seconds is as
 * long as it takes. */
static void rv_woken(int signal) { (void)signal; }

static int rv_task_poll(struct pollfd *watch, nfds_t n, double seconds) {
    RvRunner *me = rv_runner;
    static bool ready = false;
    if (!ready) {
        ready = true;
        struct sigaction woken;
        memset(&woken, 0, sizeof woken);
        woken.sa_handler = rv_woken;
        sigemptyset(&woken.sa_mask);
        sigaction(SIGURG, &woken, NULL);
    }
#ifdef __linux__
    sigset_t held, before;
    sigemptyset(&held);
    sigaddset(&held, SIGURG);
    pthread_sigmask(SIG_BLOCK, &held, &before);
#endif
    me->outside = true;
    double until = seconds < 0 ? 0 : rv_now() + seconds;
    bool went = rv_turn_away();
    int got;
    while (true) {
        double left = seconds < 0 ? 3600 : until - rv_now();
        if (left < 0) left = 0;
#ifdef __linux__
        if (left > 3600) left = 3600;
        struct timespec t = {(time_t)left, (long)((left - (double)(time_t)left) * 1e9)};
        got = ppoll(watch, n, &t, &before);
#else
        if (left > 1) left = 1;
        got = poll(watch, n, (int)ceil(left * 1000));
#endif
        if (got != 0 && !(got < 0 && errno == EINTR)) break;
        if (__atomic_load_n(&me->task->cancelled, __ATOMIC_ACQUIRE)) break;
        if (seconds >= 0 && rv_now() >= until) {
            got = 0;
            break;
        }
    }
    int why = errno;
    rv_turn_back_first(went, me);
    me->outside = false;
#ifdef __linux__
    /* One that was sent comes now, and does nothing. */
    pthread_sigmask(SIG_SETMASK, &before, NULL);
#endif
    rv_task_check_cancelled();
    errno = why;
    return got;
}

/* nanosleep and poll, with the others going on meanwhile. */
static void rv_wait_time(double seconds) {
    if (rv_runner->task) {
        rv_task_poll(NULL, 0, seconds > 0 ? seconds : 0);
        return;
    }
    struct timespec t;
    t.tv_sec = (time_t)seconds;
    t.tv_nsec = (long)((seconds - (double)t.tv_sec) * 1e9);
    RvRunner *me = rv_runner;
    bool went = rv_turn_away();
    while (nanosleep(&t, &t) != 0 && errno == EINTR) {}
    rv_turn_back(went, me);
}

static int rv_wait_poll(struct pollfd *watch, nfds_t n, int ms) {
    RvRunner *me = rv_runner;
    if (me->task && ms != 0) return rv_task_poll(watch, n, ms < 0 ? -1 : ms / 1000.0);
    bool went = ms != 0 && rv_turn_away();
    int got = poll(watch, n, ms);
    rv_turn_back(went, me);
    return got;
}

/* Wait until a task is done: this one, or any if it's NULL. False when that
 * can never happen, as everything left waits for a task too. */
static bool rv_wait_task(RvTask *t) {
    RvRunner *me = rv_runner;
    fflush(stdout); /* show what was printed before waiting */
    rv_runner_leaves(me);
    pthread_mutex_lock(&rv_turn_lock);
    if (!rv_line_first && !rv_waiting_outside) {
        pthread_mutex_unlock(&rv_turn_lock);
        rv_runner_returns(me);
        return false;
    }
    me->waiting = true;
    me->waiting_for = t;
    rv_turn_give();
    rv_turn_wait(me);
    pthread_mutex_unlock(&rv_turn_lock);
    rv_runner_returns(me);
    rv_task_check_cancelled();
    return true;
}

static void rv_net_drop_task(int64_t number);
static void rv_jobs_drop_task(RvTask *t);

/* Threads whose task is done, waiting for another: starting a thread takes
 * longer than many tasks do. Linked by `after`. */
#define RV_MOST_IDLE 64
static RvRunner *rv_idle = NULL;
static int rv_idle_count = 0;

static void __attribute__((noinline)) rv_task_go(RvRunner *me, char *top) {
    rv_runner = me;
    rv_stack_top = me->stack_top = top;
    rv_depth = RV_MAX_DEPTH - RV_TASK_DEPTH;
    rv_library_depth = 0;
    rv_section_stack = NULL;
    rv_section_depth = rv_section_cap = 0;
    rv_attempts = NULL;
    rv_open_lines = NULL;
    rv_called_from = RV_NOWHERE;
    RvTask *t = me->task;
    rv_task_run(t);
    if (t->cancelled) rv_net_drop_task(t->number);
    t->done = true;
    t->f = rv_nothing();
    t->runner = NULL;

    free(rv_section_stack);
    free(me->started);
    me->started = NULL;
    me->started_count = me->started_cap = 0;
    pthread_mutex_lock(&rv_turn_lock);
    for (RvRunner **at = &rv_runners; *at; at = &(*at)->next)
        if (*at == me) { *at = me->next; break; }
    for (RvRunner *r = rv_runners; r; r = r->next)
        if (r->waiting && (!r->waiting_for || r->waiting_for == t)) {
            r->waiting = false;
            rv_turn_join(r);
        }
    rv_tasks_alive--;
    if (t->ending) rv_tasks_ending--;
}

static void *rv_task_main(void *runner) {
    RvRunner *me = runner;
    me->thread = pthread_self();
    volatile char top = 0;
    while (true) {
        rv_task_go(me, (char *)&top + sizeof top); /* leaves with rv_turn_lock */
        if (rv_idle_count >= RV_MOST_IDLE) break;
        me->task = NULL;
        me->after = rv_idle;
        rv_idle = me;
        rv_idle_count++;
        rv_turn_give();
        rv_turn_wait(me);
        pthread_mutex_unlock(&rv_turn_lock);
    }
    pthread_cond_destroy(&me->my_turn);
    free(me->library_calls);
    free(me->set_aside);
    free(me);
    rv_turn_give();
    pthread_mutex_unlock(&rv_turn_lock);
    return NULL;
}

static void rv_task_cancel(RvTask *t) {
    if (t->done || t->cancelled) return;
    RvRunner *r = t->runner;
    __atomic_store_n(&t->cancelled, true, __ATOMIC_RELEASE);
    rv_jobs_drop_task(t);
    for (size_t i = 0; i < r->started_count; i++) rv_task_cancel(r->started[i]);
    pthread_mutex_lock(&rv_turn_lock);
    if (r->waiting || r->outside) {
        t->ending = true; /* as soon as it gets the turn */
        rv_tasks_ending++;
    }
    if (r->waiting) {
        r->waiting = false;
        rv_turn_join(r);
    } else if (r->outside) {
        pthread_kill(r->thread, SIGURG);
    }
    pthread_mutex_unlock(&rv_turn_lock);
}

/* The new task runs at once. The one that started it goes on as soon as the
 * task waits for something, before anyone else in line. */
static void rv_task_start(RvTask *t, RvWhere w) {
    while (rv_tasks_ending > RV_MOST_ENDING && rv_wait_task(NULL)) {}
    RvRunner *me = rv_runner, *r = rv_idle;
    if (!r) {
        r = rv_malloc(sizeof *r);
        memset(r, 0, sizeof *r);
        pthread_cond_init(&r->my_turn, NULL);
    }
    rv_runner_leaves(me);
    pthread_mutex_lock(&rv_turn_lock);
    bool again = r == rv_idle;
    if (again) {
        rv_idle = r->after;
        rv_idle_count--;
    }
    r->task = t;
    t->runner = r;
    me->after = rv_line_first;
    rv_line_first = me;
    if (!rv_line_last) rv_line_last = me;
    r->next = rv_runners;
    rv_runners = r;
    rv_tasks_alive++;
    __atomic_store_n(&rv_has_turn, r, __ATOMIC_RELEASE);
    int failed = 0;
    if (again) {
        pthread_cond_signal(&r->my_turn);
    } else {
        pthread_attr_t attr;
        pthread_t thread;
        pthread_attr_init(&attr);
        pthread_attr_setstacksize(&attr, RV_TASK_STACK);
        pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
        failed = pthread_create(&thread, &attr, rv_task_main, r);
        pthread_attr_destroy(&attr);
    }
    if (failed) {
        rv_runners = r->next;
        rv_tasks_alive--;
        rv_turn_give(); /* to me: first in line */
    } else {
        rv_turn_wait(me);
    }
    pthread_mutex_unlock(&rv_turn_lock);
    rv_runner_returns(me);
    if (failed) {
        pthread_cond_destroy(&r->my_turn);
        free(r);
        t->done = t->cancelled = true;
        rv_stop(w, "await some of them before you start more.", "the computer couldn't start another task: %d are going on already.",
                rv_tasks_alive);
    }
    rv_task_check_cancelled();
}
#else
static bool rv_wait_task(RvTask *t) { (void)t; return false; }
static void rv_task_cancel(RvTask *t) { (void)t; }
#ifndef RV_BOARD
static void __attribute__((unused)) rv_wait_time(double seconds) {
    struct timespec t;
    t.tv_sec = (time_t)seconds;
    t.tv_nsec = (long)((seconds - (double)t.tv_sec) * 1e9);
    while (nanosleep(&t, &t) != 0 && errno == EINTR) {}
}
#endif

/* Here a task can't go on while something else does, so it runs from start
 * to end where it's started. */
static void rv_task_start(RvTask *t, RvWhere w) {
    (void)w;
    rv_task_run(t);
    t->done = true;
    t->f = rv_nothing();
}
#endif

/* spawn fetch(url): `f` makes the call. */
static RV rv_spawn(RV f, RvWhere w) {
    if (f.kind != RV_FUNC) rv_stop(w, "like: spawn fetch(url)", "spawn starts a call, but got %s.", rv_type_name(f));
    RvTask *t = rv_alloc(sizeof(RvTask));
    memset(t, 0, sizeof *t);
    t->f = f;
    t->value = rv_nothing();
    t->from = w;
    t->number = ++rv_task_number;
    t->by = rv_runner->task;
    if (rv_runner->started_count >= 64 && (rv_runner->started_count & (rv_runner->started_count - 1)) == 0) rv_tasks_tidy(rv_runner);
    rv_task_keep(t);
    rv_task_start(t, w);
    RV v;
    v.kind = RV_TASK;
    v.as.task = t;
    return v;
}

/* For the C of a package that gives tasks turns, like cellar. */

/* The task going on now, as a number: 0 for the program itself. */
static int64_t __attribute__((unused)) rv_task_now(void) { return rv_runner->task ? rv_runner->task->number : 0; }

/* Is the one going on now `owner`, or a task that came from it after the
 * last was number `after`? */
static bool __attribute__((unused)) rv_task_within(int64_t owner, int64_t after) {
#ifdef RV_TASKS
    for (RvTask *t = rv_runner->task; t; t = t->by) {
        if (t->number == owner) return true;
        if ((t->by ? t->by->number : 0) == owner) return t->number > after;
    }
    return owner == 0;
#else
    (void)owner, (void)after;
    return true;
#endif
}

/* Is that task still going? */
static bool __attribute__((unused)) rv_task_going(int64_t number) {
    for (RvRunner *r = rv_runners; r; r = r->next)
        if ((r->task ? r->task->number : 0) == number) return true;
    return number == 0;
}

/* What a task that's done gave back. If it stopped, so does this. */
static RV rv_task_value(RvTask *t, RvWhere w) {
    t->looked = true;
    if (t->cancelled) rv_stop(w, NULL, "this task was cancelled, so it has nothing to give back.");
    if (t->stopped) rv_stop(t->where.line > 0 ? t->where : w, t->fix, "%s", t->message);
    return t->value;
}

static RvTask *rv_task_of(RV v, const char *what, RvWhere w) {
    if (v.kind != RV_TASK)
        rv_stop(w, "start one with spawn, like: let page = spawn fetch(url)", "%s needs a task, but got %s.", what, rv_type_name(v));
    return v.as.task;
}

static RV_RARE void rv_waits_for_itself(RvWhere w) {
    rv_stop(w, "a task can't wait for itself, or for one that waits for it.", "this would wait forever: every task is waiting for another.");
}

/* await task, or await tasks: what it gives back, or a list of what each
 * of them does. */
static RV rv_await(RV what, RvWhere w) {
    if (what.kind == RV_LIST) {
        int64_t n = what.as.l->len;
        for (int64_t i = 0; i < n; i++) rv_task_of(rv_item(what.as.l, i), "await", w)->looked = true;
        RvList *out = rv_list_new(n);
        for (int64_t i = 0; i < n && i < what.as.l->len; i++) rv_list_push(out, rv_await(rv_item(what.as.l, i), w));
        return rv_list_value(out);
    }
    RvTask *t = rv_task_of(what, "await", w);
    t->looked = true;
    while (!t->done)
        if (!rv_wait_task(t)) rv_waits_for_itself(w);
    return rv_task_value(t, w);
}

/* await first(tasks): what the first to be done gives back. The others are
 * cancelled. */
static RV rv_await_first(RV tasks, RvWhere w) {
    if (tasks.kind != RV_LIST)
        rv_stop(w, "like: await first([a, b])", "await first needs a list of tasks, but got %s.", rv_type_name(tasks));
    int64_t n = tasks.as.l->len;
    if (n == 0) rv_stop(w, NULL, "await first needs at least one task, but the list is empty.");
    for (int64_t i = 0; i < n; i++) rv_task_of(rv_item(tasks.as.l, i), "await first", w);
    RvTask *first = NULL;
    while (!first) {
        for (int64_t i = 0; i < n && i < tasks.as.l->len && !first; i++)
            if (rv_item(tasks.as.l, i).as.task->done) first = rv_item(tasks.as.l, i).as.task;
        if (!first && !rv_wait_task(NULL)) rv_waits_for_itself(w);
    }
    for (int64_t i = 0; i < n && i < tasks.as.l->len; i++) {
        rv_item(tasks.as.l, i).as.task->looked = true;
        rv_task_cancel(rv_item(tasks.as.l, i).as.task);
    }
    return rv_task_value(first, w);
}

/* `await task` as a line of its own: an err(...) would go unseen. */
static void rv_await_line(RV got, RvWhere w) {
    if (got.kind == RV_LIST) {
        for (int64_t i = 0; i < got.as.l->len; i++) {
            RV one = rv_item(got.as.l, i);
            if (rv_is_result(one, false))
                rv_stop(w, "keep the list and look at each: let answers = await ...\nTo ignore them on purpose, write: let _ = await ...",
                        "a task gave back err(%s), and nothing looks at it.", rv_brief(one.as.res->value));
        }
        return;
    }
    if (got.kind != RV_RESULT || got.as.res->ok) return;
    rv_stop(w, "look at it with match, or pass it up with: (await task)?", "the task gave back err(%s), and nothing looks at it.",
            rv_brief(got.as.res->value));
}

/* Cancel the tasks started after `mark` that are still going. */
static void rv_tasks_cancel(int64_t mark) {
    RvRunner *me = rv_runner;
    if (rv_task_number == mark) return;
    while (me->started_count && me->started[me->started_count - 1]->number > mark) {
        RvTask *t = me->started[--me->started_count];
        rv_task_cancel(t);
    }
}

/* Every function that starts tasks ends with this, and so do a test and the
 * program: wait for those that nothing waited for. One that failed is told
 * about here, or nobody would ever know. */
static void rv_tasks_end(int64_t mark) {
    RvRunner *me = rv_runner;
    if (rv_task_number == mark) return;
    size_t at = 0;
    while (at < me->started_count && me->started[at]->number <= mark) at++;
    while (at < me->started_count) {
        RvTask *t = me->started[at];
        while (!t->done && !t->cancelled)
            if (!rv_wait_task(t)) rv_waits_for_itself(t->from);
        memmove(me->started + at, me->started + at + 1, (--me->started_count - at) * sizeof(RvTask *));
        if (t->looked || t->cancelled) continue;
        t->looked = true;
        if (t->stopped) {
            rv_tasks_cancel(mark);
            rv_task_value(t, t->from);
        }
        if (t->value.kind == RV_RESULT && !t->value.as.res->ok) {
            rv_tasks_cancel(mark);
            rv_stop(t->from, "look at what it gives back, with await.", "this task gave back err(%s), and nothing waited for it.",
                    rv_brief(t->value.as.res->value));
        }
    }
}

static RV rvb_spawn(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_spawn(argv[0], RV_NOWHERE); }
static RV rvb_await(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_await(argv[0], RV_NOWHERE); }
static RV rvb_await_first(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_await_first(argv[0], RV_NOWHERE); }

/* From here to the end of the test, `f` stands in for function `slot`. */
static void rv_start_pretending(int slot, const char *name, RV f) {
    static bool kept = false;
    if (!kept) rv_add_root(rv_stand_ins, sizeof rv_stand_ins);
    kept = true;
    rv_stand_ins[slot] = f;
    rv_stand_in_names[slot] = name;
    rv_pretending[slot] = true;
}

/* Call what stands in for function `slot`. Values the call left out are
 * nothing. `gives` is the kind of value the real one always gives back, as
 * the rest of the program counts on it: 'n' a number, 't' text, 'b' true or
 * false, 'l' a list, 'd' a dictionary, '-' anything. */
static RV rv_stand_in(int slot, int argc, RV *argv, char gives, RvWhere w) {
    RV f = rv_stand_ins[slot];
    int n = f.as.f->nparams;
    RV given[n > 0 ? n : 1];
    for (int i = 0; i < n; i++) given[i] = i < argc && argv[i].kind != RV_UNSET ? argv[i] : rv_nothing();
    int before = rv_set_aside_count;
    rv_pretending[slot] = false;
    rv_set_aside[rv_set_aside_count++] = slot;
    RV got = rv_call(f, n, given, w);
    rv_stand_ins_back_to(before);
    bool fits = gives == 'n'   ? got.kind == RV_WHOLE || got.kind == RV_DECIMAL
                : gives == 't' ? got.kind == RV_TEXT
                : gives == 'b' ? got.kind == RV_BOOL
                : gives == 'l' ? got.kind == RV_LIST
                : gives == 'd' ? got.kind == RV_DICT
                               : true;
    if (!fits) {
        const char *real = gives == 'n'   ? "a number"
                           : gives == 't' ? "text"
                           : gives == 'b' ? "true or false"
                           : gives == 'l' ? "a list"
                                          : "a dictionary";
        rv_stop(w, "give back the same kind of value. To pretend that it failed, use stop(\"...\").",
                "%s gives back %s, but the pretend one gave back %s.", rv_stand_in_names[slot], real, rv_type_name(got));
    }
    return got;
}

/* ok, err and attempt handed around as values, like map(xs, ok). */
static RV rvb_ok(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_ok(argv[0]); }
static RV rvb_err(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_err(argv[0]); }
static RV rvb_attempt(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_attempt(argv[0], 0, RV_NOWHERE); }

/* ------------------------------------------------------------- math */

static double rv_num(RV v, const char *fn, RvWhere w) {
    if (!rv_is_number(v)) rv_stop(w, NULL, "math.%s needs a number, but got %s.", fn, rv_type_name(v));
    return rv_as_double(v);
}

/* A result that is a whole number stays one, so math.abs(-3) shows 3. */
static RV rv_number_result(double d) {
    if (d == floor(d) && fabs(d) < 9e15) return rv_whole((int64_t)d);
    return rv_decimal(d);
}

static RV_SLOW RV rv_math_sqrt_slow(RV x, RvWhere w) {
    double d = rv_num(x, "sqrt", w);
    if (d < 0) rv_stop(w, NULL, "math.sqrt can't take the square root of a negative number (%s).", rv_brief(x));
    return rv_decimal(sqrt(d));
}
static inline RV rv_math_sqrt(RV x, RvWhere w) {
    return RV_LIKELY(x.kind == RV_DECIMAL && x.as.d >= 0) ? rv_decimal(sqrt(x.as.d)) : rv_math_sqrt_slow(x, w);
}
static RV rv_math_abs(RV x, RvWhere w) {
    if (x.kind == RV_WHOLE) return x.as.i < 0 ? rv_neg(x, w) : x;
    return rv_decimal(fabs(rv_num(x, "abs", w)));
}
/* A decimal with nothing after the point, as the whole number it is if it fits in one, like round's answer. */
static RV rv_whole_if_fits(double d) { return d >= -RV_PAST_WHOLE && d < RV_PAST_WHOLE ? rv_whole((int64_t)d) : rv_decimal(d); }
static RV rv_math_floor(RV x, RvWhere w) { return x.kind == RV_WHOLE ? x : rv_whole_if_fits(floor(rv_num(x, "floor", w))); }
static RV rv_math_ceil(RV x, RvWhere w) { return x.kind == RV_WHOLE ? x : rv_whole_if_fits(ceil(rv_num(x, "ceil", w))); }

/* `math.floor(a / b)` and `math.ceil(a / b)`. A decimal can't hold what two
 * huge whole numbers divide to, so for whole numbers these never make one.
 * `at` is where the / is. */
static RV rv_math_floor_of(RV a, RV b, RvWhere at, RvWhere w) {
    if (a.kind != RV_WHOLE || b.kind != RV_WHOLE || b.as.i == 0 || b.as.i == -1) return rv_math_floor(rv_div(a, b, at), w);
    int64_t q = a.as.i / b.as.i, left = a.as.i % b.as.i;
    return rv_whole(left != 0 && (left < 0) != (b.as.i < 0) ? q - 1 : q);
}
static RV rv_math_ceil_of(RV a, RV b, RvWhere at, RvWhere w) {
    if (a.kind != RV_WHOLE || b.kind != RV_WHOLE || b.as.i == 0 || b.as.i == -1) return rv_math_ceil(rv_div(a, b, at), w);
    int64_t q = a.as.i / b.as.i, left = a.as.i % b.as.i;
    return rv_whole(left != 0 && (left < 0) == (b.as.i < 0) ? q + 1 : q);
}
/* e^x and x^y, worked out the way Arm's optimized routines do (their exp.c and pow.c:
 * Copyright (c) 2018, Arm Limited, MIT licence), which is what glibc and musl
 * use too. Having them here gives a program the same last digit on every
 * computer, and in JavaScript.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions: the above copyright
 * notice and this permission notice shall be included in all copies or
 * substantial portions of the Software. The Software is provided "as is",
 * without warranty of any kind. */

/* For each k below 128, 2^(k/128) is about [1] * (1 + [0]). */
static const double rv_exp_table[128][2] = {
    {0x0.0p+0, 0x1.0000000000000p+0}, {0x1.b3b4f1a88bf6ep-54, 0x1.0163da9fb3335p+0},
    {-0x1.160139cd8dc5dp-56, 0x1.02c9a3e778061p+0}, {-0x1.05e7a108766d1p-54, 0x1.04315e86e7f85p+0},
    {0x1.cd2523567f613p-55, 0x1.059b0d3158574p+0}, {-0x1.bce8023f98efap-55, 0x1.0706b29ddf6dep+0},
    {0x1.0f74e61e6c861p-57, 0x1.0874518759bc8p+0}, {0x1.0a3e45b33d399p-54, 0x1.09e3ecac6f383p+0},
    {0x1.79aa65d837b6dp-54, 0x1.0b5586cf9890fp+0}, {0x1.eb51a92fdeffcp-55, 0x1.0cc922b7247f7p+0},
    {0x1.ebe3d702f9cd1p-60, 0x1.0e3ec32d3d1a2p+0}, {-0x1.a033489906e0bp-57, 0x1.0fb66affed31bp+0},
    {-0x1.556522a2fbd0ep-54, 0x1.11301d0125b51p+0}, {-0x1.080ef8c4eea55p-58, 0x1.12abdc06c31ccp+0},
    {-0x1.1c923b9d5f416p-54, 0x1.1429aaea92de0p+0}, {0x1.0d3e3e95c55afp-55, 0x1.15a98c8a58e51p+0},
    {-0x1.01b15eaa59348p-55, 0x1.172b83c7d517bp+0}, {-0x1.f1ff055de323dp-55, 0x1.18af9388c8deap+0},
    {0x1.b898c3f1353bfp-55, 0x1.1a35beb6fcb75p+0}, {-0x1.6d99c7611eb26p-54, 0x1.1bbe084045cd4p+0},
    {0x1.aecf73e3a2f60p-54, 0x1.1d4873168b9aap+0}, {-0x1.fe782cb86389dp-55, 0x1.1ed5022fcd91dp+0},
    {0x1.a6f4144a6c38dp-55, 0x1.2063b88628cd6p+0}, {0x1.07a05b0e4047dp-55, 0x1.21f49917ddc96p+0},
    {0x1.68efde3a8a894p-54, 0x1.2387a6e756238p+0}, {0x1.75e18f274487dp-55, 0x1.251ce4fb2a63fp+0},
    {0x1.0472b981fe7f2p-55, 0x1.26b4565e27cddp+0}, {-0x1.6b87b3f71085ep-54, 0x1.284dfe1f56381p+0},
    {0x1.2f7e16d09ab31p-55, 0x1.29e9df51fdee1p+0}, {-0x1.d219b1a6fbffap-60, 0x1.2b87fd0dad990p+0},
    {0x1.b3782720c0ab4p-55, 0x1.2d285a6e4030bp+0}, {0x1.e149289cecb8fp-57, 0x1.2ecafa93e2f56p+0},
    {0x1.34d754db0abb6p-55, 0x1.306fe0a31b715p+0}, {0x1.64201e2ac744cp-55, 0x1.32170fc4cd831p+0},
    {0x1.fdd395dd3f84ap-55, 0x1.33c08b26416ffp+0}, {-0x1.6a3803b8e5b04p-55, 0x1.356c55f929ff1p+0},
    {-0x1.24aedcc4b5068p-54, 0x1.371a7373aa9cbp+0}, {-0x1.907f81b512d8ep-54, 0x1.38cae6d05d866p+0},
    {-0x1.1d1e83e9436d2p-56, 0x1.3a7db34e59ff7p+0}, {-0x1.91919b3ce1b15p-54, 0x1.3c32dc313a8e5p+0},
    {0x1.59f48a72a4c6dp-55, 0x1.3dea64c123422p+0}, {-0x1.312607a28698ap-54, 0x1.3fa4504ac801cp+0},
    {-0x1.8a78f4817895bp-58, 0x1.4160a21f72e2ap+0}, {-0x1.c2c9b67499a1bp-56, 0x1.431f5d950a897p+0},
    {0x1.363ed60c2ac11p-59, 0x1.44e086061892dp+0}, {0x1.666093b0664efp-54, 0x1.46a41ed1d0057p+0},
    {0x1.ecce1daa10379p-57, 0x1.486a2b5c13cd0p+0}, {0x1.3ff8e3f0f1230p-54, 0x1.4a32af0d7d3dep+0},
    {0x1.690cebb7aafb0p-56, 0x1.4bfdad5362a27p+0}, {0x1.31dbdeb54e077p-54, 0x1.4dcb299fddd0dp+0},
    {-0x1.f94340071a38ep-55, 0x1.4f9b2769d2ca7p+0}, {-0x1.7deccdc93a349p-55, 0x1.516daa2cf6642p+0},
    {-0x1.8dec6bd0f385fp-56, 0x1.5342b569d4f82p+0}, {-0x1.61246ec7b5cf6p-55, 0x1.551a4ca5d920fp+0},
    {0x1.3350518fdd78ep-54, 0x1.56f4736b527dap+0}, {0x1.b98b72f8a9b05p-56, 0x1.58d12d497c7fdp+0},
    {0x1.063e1e21c5409p-54, 0x1.5ab07dd485429p+0}, {0x1.4c7855019c6eap-60, 0x1.5c9268a5946b7p+0},
    {0x1.432e62b64c035p-54, 0x1.5e76f15ad2148p+0}, {-0x1.ce44a6199769fp-55, 0x1.605e1b976dc09p+0},
    {-0x1.c33c53bef4da8p-55, 0x1.6247eb03a5585p+0}, {-0x1.45378892be9aep-55, 0x1.6434634ccc320p+0},
    {-0x1.3cedd78565858p-54, 0x1.6623882552225p+0}, {0x1.710aa807e1964p-58, 0x1.68155d44ca973p+0},
    {-0x1.3b3efbf5e2228p-54, 0x1.6a09e667f3bcdp+0}, {-0x1.a12ad8734b982p-57, 0x1.6c012750bdabfp+0},
    {-0x1.367efb86da9eep-57, 0x1.6dfb23c651a2fp+0}, {-0x1.0dc3d54e08851p-55, 0x1.6ff7df9519484p+0},
    {-0x1.81f647e5a3ecfp-56, 0x1.71f75e8ec5f74p+0}, {-0x1.6ee4ac08b7db0p-55, 0x1.73f9a48a58174p+0},
    {-0x1.619321e55e68ap-55, 0x1.75feb564267c9p+0}, {0x1.09ccb5e09d4d3p-54, 0x1.780694fde5d3fp+0},
    {-0x1.b32dcb94da51dp-56, 0x1.7a11473eb0187p+0}, {0x1.4ecfd5467c06bp-54, 0x1.7c1ed0130c132p+0},
    {0x1.5ebe1abd66c55p-57, 0x1.7e2f336cf4e62p+0}, {-0x1.8a1c52fb3cf42p-55, 0x1.80427543e1a12p+0},
    {-0x1.369b6f13b3734p-54, 0x1.82589994cce13p+0}, {-0x1.05e843a19ff1ep-55, 0x1.8471a4623c7adp+0},
    {-0x1.4d450d872576ep-54, 0x1.868d99b4492edp+0}, {0x1.0ad675b0e8a00p-54, 0x1.88ac7d98a6699p+0},
    {0x1.db72fc1f0eab4p-55, 0x1.8ace5422aa0dbp+0}, {-0x1.5b6609cc5e7ffp-57, 0x1.8cf3216b5448cp+0},
    {0x1.bf68359f35f44p-56, 0x1.8f1ae99157736p+0}, {-0x1.3091fa71e3d83p-54, 0x1.9145b0b91ffc6p+0},
    {-0x1.da9b88b6c1e29p-58, 0x1.93737b0cdc5e5p+0}, {-0x1.c23f97c90b959p-57, 0x1.95a44cbc8520fp+0},
    {-0x1.2434322f4f9aap-54, 0x1.97d829fde4e50p+0}, {-0x1.5ca6cd7668e4bp-55, 0x1.9a0f170ca07bap+0},
    {0x1.1affc2b91ce27p-56, 0x1.9c49182a3f090p+0}, {0x1.dd235e10a73bbp-57, 0x1.9e86319e32323p+0},
    {-0x1.7c50422622263p-55, 0x1.a0c667b5de565p+0}, {0x1.b1c86e3e231d5p-55, 0x1.a309bec4a2d33p+0},
    {-0x1.1bbd1d3bcbb15p-54, 0x1.a5503b23e255dp+0}, {0x1.0cc319cee31d2p-54, 0x1.a799e1330b358p+0},
    {0x1.469846e735ab3p-55, 0x1.a9e6b5579fdbfp+0}, {-0x1.2dfcd978e9db4p-55, 0x1.ac36bbfd3f37ap+0},
    {0x1.c1a7792cb3387p-55, 0x1.ae89f995ad3adp+0}, {-0x1.07b8f4ad1d9fap-54, 0x1.b0e07298db666p+0},
    {-0x1.5c3d956dcaebap-58, 0x1.b33a2b84f15fbp+0}, {-0x1.0a40e3da6f640p-54, 0x1.b59728de5593ap+0},
    {-0x1.8d6f438ad9334p-57, 0x1.b7f76f2fb5e47p+0}, {-0x1.1eee26b588a35p-54, 0x1.ba5b030a1064ap+0},
    {0x1.4ffd70a5fddcdp-56, 0x1.bcc1e904bc1d2p+0}, {-0x1.1bdfbfa9298acp-54, 0x1.bf2c25bd71e09p+0},
    {0x1.36eae30af0cb3p-56, 0x1.c199bdd85529cp+0}, {0x1.ee3325c9ffd94p-55, 0x1.c40ab5fffd07ap+0},
    {0x1.4e08fd10959acp-55, 0x1.c67f12e57d14bp+0}, {0x1.3cdaf384e1a67p-57, 0x1.c8f6d9406e7b5p+0},
    {0x1.76b2c6c921968p-57, 0x1.cb720dcef9069p+0}, {-0x1.08a1883ccb5d2p-55, 0x1.cdf0b555dc3fap+0},
    {-0x1.fad5d3ffffa6fp-55, 0x1.d072d4a07897cp+0}, {-0x1.00dae3875a949p-54, 0x1.d2f87080d89f2p+0},
    {0x1.4a385a63d07a7p-56, 0x1.d5818dcfba487p+0}, {-0x1.2919e2040220fp-55, 0x1.d80e316c98398p+0},
    {0x1.e5a50d5c192acp-55, 0x1.da9e603db3285p+0}, {0x1.43a59ac016b4bp-55, 0x1.dd321f301b460p+0},
    {-0x1.2d52107b43e1fp-55, 0x1.dfc97337b9b5fp+0}, {-0x1.92ab93b470dc9p-55, 0x1.e264614f5a129p+0},
    {0x1.4b604603a88d3p-56, 0x1.e502ee78b3ff6p+0}, {0x1.3c5ec519d7271p-55, 0x1.e7a51fbc74c83p+0},
    {-0x1.ff7128fd391f0p-55, 0x1.ea4afa2a490dap+0}, {-0x1.dae98e223747dp-55, 0x1.ecf482d8e67f1p+0},
    {0x1.ec3bc41aa2008p-55, 0x1.efa1bee615a27p+0}, {0x1.42b94c3a9eb32p-55, 0x1.f252b376bba97p+0},
    {0x1.a64a931d185eep-55, 0x1.f50765b6e4540p+0}, {-0x1.e37bae43be3edp-55, 0x1.f7bfdad9cbe14p+0},
    {0x1.7893b4d91cd9dp-56, 0x1.fa7c1819e90d8p+0}, {0x1.305c14160cc89p-58, 0x1.fd3c22b8f71f1p+0},
};

/* 1/c, and the log of c in two parts, for 128 c's from 0.7 to 1.4. */
static const double rv_log_table[128][3] = {
    {0x1.6a00000000000p+0, -0x1.62c82f2b9c800p-2, 0x1.ab42428375680p-48},
    {0x1.6800000000000p+0, -0x1.5d1bdbf580800p-2, -0x1.ca508d8e0f720p-46},
    {0x1.6600000000000p+0, -0x1.5767717455800p-2, -0x1.362a4d5b6506dp-45},
    {0x1.6400000000000p+0, -0x1.51aad872df800p-2, -0x1.684e49eb067d5p-49},
    {0x1.6200000000000p+0, -0x1.4be5f95777800p-2, -0x1.41b6993293ee0p-47},
    {0x1.6000000000000p+0, -0x1.4618bc21c6000p-2, 0x1.3d82f484c84ccp-46},
    {0x1.5e00000000000p+0, -0x1.404308686a800p-2, 0x1.c42f3ed820b3ap-50},
    {0x1.5c00000000000p+0, -0x1.3a64c55694800p-2, 0x1.0b1c686519460p-45},
    {0x1.5a00000000000p+0, -0x1.347dd9a988000p-2, 0x1.5594dd4c58092p-45},
    {0x1.5800000000000p+0, -0x1.2e8e2bae12000p-2, 0x1.67b1e99b72bd8p-45},
    {0x1.5600000000000p+0, -0x1.2895a13de8800p-2, 0x1.5ca14b6cfb03fp-46},
    {0x1.5600000000000p+0, -0x1.2895a13de8800p-2, 0x1.5ca14b6cfb03fp-46},
    {0x1.5400000000000p+0, -0x1.22941fbcf7800p-2, -0x1.65a242853da76p-46},
    {0x1.5200000000000p+0, -0x1.1c898c1699800p-2, -0x1.fafbc68e75404p-46},
    {0x1.5000000000000p+0, -0x1.1675cababa800p-2, 0x1.f1fc63382a8f0p-46},
    {0x1.4e00000000000p+0, -0x1.1058bf9ae4800p-2, -0x1.6a8c4fd055a66p-45},
    {0x1.4c00000000000p+0, -0x1.0a324e2739000p-2, -0x1.c6bee7ef4030ep-47},
    {0x1.4a00000000000p+0, -0x1.0402594b4d000p-2, -0x1.036b89ef42d7fp-48},
    {0x1.4a00000000000p+0, -0x1.0402594b4d000p-2, -0x1.036b89ef42d7fp-48},
    {0x1.4800000000000p+0, -0x1.fb9186d5e4000p-3, 0x1.d572aab993c87p-47},
    {0x1.4600000000000p+0, -0x1.ef0adcbdc6000p-3, 0x1.b26b79c86af24p-45},
    {0x1.4400000000000p+0, -0x1.e27076e2af000p-3, -0x1.72f4f543fff10p-46},
    {0x1.4200000000000p+0, -0x1.d5c216b4fc000p-3, 0x1.1ba91bbca681bp-45},
    {0x1.4000000000000p+0, -0x1.c8ff7c79aa000p-3, 0x1.7794f689f8434p-45},
    {0x1.4000000000000p+0, -0x1.c8ff7c79aa000p-3, 0x1.7794f689f8434p-45},
    {0x1.3e00000000000p+0, -0x1.bc286742d9000p-3, 0x1.94eb0318bb78fp-46},
    {0x1.3c00000000000p+0, -0x1.af3c94e80c000p-3, 0x1.a4e633fcd9066p-52},
    {0x1.3a00000000000p+0, -0x1.a23bc1fe2b000p-3, -0x1.58c64dc46c1eap-45},
    {0x1.3a00000000000p+0, -0x1.a23bc1fe2b000p-3, -0x1.58c64dc46c1eap-45},
    {0x1.3800000000000p+0, -0x1.9525a9cf45000p-3, -0x1.ad1d904c1d4e3p-45},
    {0x1.3600000000000p+0, -0x1.87fa06520d000p-3, 0x1.bbdbf7fdbfa09p-45},
    {0x1.3400000000000p+0, -0x1.7ab890210e000p-3, 0x1.bdb9072534a58p-45},
    {0x1.3400000000000p+0, -0x1.7ab890210e000p-3, 0x1.bdb9072534a58p-45},
    {0x1.3200000000000p+0, -0x1.6d60fe719d000p-3, -0x1.0e46aa3b2e266p-46},
    {0x1.3000000000000p+0, -0x1.5ff3070a79000p-3, -0x1.e9e439f105039p-46},
    {0x1.3000000000000p+0, -0x1.5ff3070a79000p-3, -0x1.e9e439f105039p-46},
    {0x1.2e00000000000p+0, -0x1.526e5e3a1b000p-3, -0x1.0de8b90075b8fp-45},
    {0x1.2c00000000000p+0, -0x1.44d2b6ccb8000p-3, 0x1.70cc16135783cp-46},
    {0x1.2c00000000000p+0, -0x1.44d2b6ccb8000p-3, 0x1.70cc16135783cp-46},
    {0x1.2a00000000000p+0, -0x1.371fc201e9000p-3, 0x1.178864d27543ap-48},
    {0x1.2800000000000p+0, -0x1.29552f81ff000p-3, -0x1.48d301771c408p-45},
    {0x1.2600000000000p+0, -0x1.1b72ad52f6000p-3, -0x1.e80a41811a396p-45},
    {0x1.2600000000000p+0, -0x1.1b72ad52f6000p-3, -0x1.e80a41811a396p-45},
    {0x1.2400000000000p+0, -0x1.0d77e7cd09000p-3, 0x1.a699688e85bf4p-47},
    {0x1.2400000000000p+0, -0x1.0d77e7cd09000p-3, 0x1.a699688e85bf4p-47},
    {0x1.2200000000000p+0, -0x1.fec9131dbe000p-4, -0x1.575545ca333f2p-45},
    {0x1.2000000000000p+0, -0x1.e27076e2b0000p-4, 0x1.a342c2af0003cp-45},
    {0x1.2000000000000p+0, -0x1.e27076e2b0000p-4, 0x1.a342c2af0003cp-45},
    {0x1.1e00000000000p+0, -0x1.c5e548f5bc000p-4, -0x1.d0c57585fbe06p-46},
    {0x1.1c00000000000p+0, -0x1.a926d3a4ae000p-4, 0x1.53935e85baac8p-45},
    {0x1.1c00000000000p+0, -0x1.a926d3a4ae000p-4, 0x1.53935e85baac8p-45},
    {0x1.1a00000000000p+0, -0x1.8c345d631a000p-4, 0x1.37c294d2f5668p-46},
    {0x1.1a00000000000p+0, -0x1.8c345d631a000p-4, 0x1.37c294d2f5668p-46},
    {0x1.1800000000000p+0, -0x1.6f0d28ae56000p-4, -0x1.69737c93373dap-45},
    {0x1.1600000000000p+0, -0x1.51b073f062000p-4, 0x1.f025b61c65e57p-46},
    {0x1.1600000000000p+0, -0x1.51b073f062000p-4, 0x1.f025b61c65e57p-46},
    {0x1.1400000000000p+0, -0x1.341d7961be000p-4, 0x1.c5edaccf913dfp-45},
    {0x1.1400000000000p+0, -0x1.341d7961be000p-4, 0x1.c5edaccf913dfp-45},
    {0x1.1200000000000p+0, -0x1.16536eea38000p-4, 0x1.47c5e768fa309p-46},
    {0x1.1000000000000p+0, -0x1.f0a30c0118000p-5, 0x1.d599e83368e91p-45},
    {0x1.1000000000000p+0, -0x1.f0a30c0118000p-5, 0x1.d599e83368e91p-45},
    {0x1.0e00000000000p+0, -0x1.b42dd71198000p-5, 0x1.c827ae5d6704cp-46},
    {0x1.0e00000000000p+0, -0x1.b42dd71198000p-5, 0x1.c827ae5d6704cp-46},
    {0x1.0c00000000000p+0, -0x1.77458f632c000p-5, -0x1.cfc4634f2a1eep-45},
    {0x1.0c00000000000p+0, -0x1.77458f632c000p-5, -0x1.cfc4634f2a1eep-45},
    {0x1.0a00000000000p+0, -0x1.39e87b9fec000p-5, 0x1.502b7f526feaap-48},
    {0x1.0a00000000000p+0, -0x1.39e87b9fec000p-5, 0x1.502b7f526feaap-48},
    {0x1.0800000000000p+0, -0x1.f829b0e780000p-6, -0x1.980267c7e09e4p-45},
    {0x1.0800000000000p+0, -0x1.f829b0e780000p-6, -0x1.980267c7e09e4p-45},
    {0x1.0600000000000p+0, -0x1.7b91b07d58000p-6, -0x1.88d5493faa639p-45},
    {0x1.0400000000000p+0, -0x1.fc0a8b0fc0000p-7, -0x1.f1e7cf6d3a69cp-50},
    {0x1.0400000000000p+0, -0x1.fc0a8b0fc0000p-7, -0x1.f1e7cf6d3a69cp-50},
    {0x1.0200000000000p+0, -0x1.fe02a6b100000p-8, -0x1.9e23f0dda40e4p-46},
    {0x1.0200000000000p+0, -0x1.fe02a6b100000p-8, -0x1.9e23f0dda40e4p-46},
    {0x1.0000000000000p+0, 0x0.0p+0, 0x0.0p+0}, {0x1.0000000000000p+0, 0x0.0p+0, 0x0.0p+0},
    {0x1.fc00000000000p-1, 0x1.0101575890000p-7, -0x1.0c76b999d2be8p-46},
    {0x1.f800000000000p-1, 0x1.0205658938000p-6, -0x1.3dc5b06e2f7d2p-45},
    {0x1.f400000000000p-1, 0x1.8492528c90000p-6, -0x1.aa0ba325a0c34p-45},
    {0x1.f000000000000p-1, 0x1.0415d89e74000p-5, 0x1.111c05cf1d753p-47},
    {0x1.ec00000000000p-1, 0x1.466aed42e0000p-5, -0x1.c167375bdfd28p-45},
    {0x1.e800000000000p-1, 0x1.894aa149fc000p-5, -0x1.97995d05a267dp-46},
    {0x1.e400000000000p-1, 0x1.ccb73cdddc000p-5, -0x1.a68f247d82807p-46},
    {0x1.e200000000000p-1, 0x1.eea31c006c000p-5, -0x1.e113e4fc93b7bp-47},
    {0x1.de00000000000p-1, 0x1.1973bd1466000p-4, -0x1.5325d560d9e9bp-45},
    {0x1.da00000000000p-1, 0x1.3bdf5a7d1e000p-4, 0x1.cc85ea5db4ed7p-45},
    {0x1.d600000000000p-1, 0x1.5e95a4d97a000p-4, -0x1.c69063c5d1d1ep-45},
    {0x1.d400000000000p-1, 0x1.700d30aeac000p-4, 0x1.c1e8da99ded32p-49},
    {0x1.d000000000000p-1, 0x1.9335e5d594000p-4, 0x1.3115c3abd47dap-45},
    {0x1.cc00000000000p-1, 0x1.b6ac88dad6000p-4, -0x1.390802bf768e5p-46},
    {0x1.ca00000000000p-1, 0x1.c885801bc4000p-4, 0x1.646d1c65aacd3p-45},
    {0x1.c600000000000p-1, 0x1.ec739830a2000p-4, -0x1.dc068afe645e0p-45},
    {0x1.c400000000000p-1, 0x1.fe89139dbe000p-4, -0x1.534d64fa10afdp-45},
    {0x1.c000000000000p-1, 0x1.1178e8227e000p-3, 0x1.1ef78ce2d07f2p-45},
    {0x1.be00000000000p-1, 0x1.1aa2b7e23f000p-3, 0x1.ca78e44389934p-45},
    {0x1.ba00000000000p-1, 0x1.2d1610c868000p-3, 0x1.39d6ccb81b4a1p-47},
    {0x1.b800000000000p-1, 0x1.365fcb0159000p-3, 0x1.62fa8234b7289p-51},
    {0x1.b400000000000p-1, 0x1.4913d8333b000p-3, 0x1.5837954fdb678p-45},
    {0x1.b200000000000p-1, 0x1.527e5e4a1b000p-3, 0x1.633e8e5697dc7p-45},
    {0x1.ae00000000000p-1, 0x1.6574ebe8c1000p-3, 0x1.9cf8b2c3c2e78p-46},
    {0x1.ac00000000000p-1, 0x1.6f0128b757000p-3, -0x1.5118de59c21e1p-45},
    {0x1.aa00000000000p-1, 0x1.7898d85445000p-3, -0x1.c661070914305p-46},
    {0x1.a600000000000p-1, 0x1.8beafeb390000p-3, -0x1.73d54aae92cd1p-47},
    {0x1.a400000000000p-1, 0x1.95a5adcf70000p-3, 0x1.7f22858a0ff6fp-47},
    {0x1.a000000000000p-1, 0x1.a93ed3c8ae000p-3, -0x1.8724350562169p-45},
    {0x1.9e00000000000p-1, 0x1.b31d8575bd000p-3, -0x1.c358d4eace1aap-47},
    {0x1.9c00000000000p-1, 0x1.bd087383be000p-3, -0x1.d4bc4595412b6p-45},
    {0x1.9a00000000000p-1, 0x1.c6ffbc6f01000p-3, -0x1.1ec72c5962bd2p-48},
    {0x1.9600000000000p-1, 0x1.db13db0d49000p-3, -0x1.aff2af715b035p-45},
    {0x1.9400000000000p-1, 0x1.e530effe71000p-3, 0x1.212276041f430p-51},
    {0x1.9200000000000p-1, 0x1.ef5ade4dd0000p-3, -0x1.a211565bb8e11p-51},
    {0x1.9000000000000p-1, 0x1.f991c6cb3b000p-3, 0x1.bcbecca0cdf30p-46},
    {0x1.8c00000000000p-1, 0x1.07138604d5800p-2, 0x1.89cdb16ed4e91p-48},
    {0x1.8a00000000000p-1, 0x1.0c42d67616000p-2, 0x1.7188b163ceae9p-45},
    {0x1.8800000000000p-1, 0x1.1178e8227e800p-2, -0x1.c210e63a5f01cp-45},
    {0x1.8600000000000p-1, 0x1.16b5ccbacf800p-2, 0x1.b9acdf7a51681p-45},
    {0x1.8400000000000p-1, 0x1.1bf99635a6800p-2, 0x1.ca6ed5147bdb7p-45},
    {0x1.8200000000000p-1, 0x1.214456d0eb800p-2, 0x1.a87deba46baeap-47},
    {0x1.7e00000000000p-1, 0x1.2bef07cdc9000p-2, 0x1.a9cfa4a5004f4p-45},
    {0x1.7c00000000000p-1, 0x1.314f1e1d36000p-2, -0x1.8e27ad3213cb8p-45},
    {0x1.7a00000000000p-1, 0x1.36b6776be1000p-2, 0x1.16ecdb0f177c8p-46},
    {0x1.7800000000000p-1, 0x1.3c25277333000p-2, 0x1.83b54b606bd5cp-46},
    {0x1.7600000000000p-1, 0x1.419b423d5e800p-2, 0x1.8e436ec90e09dp-47},
    {0x1.7400000000000p-1, 0x1.4718dc271c800p-2, -0x1.f27ce0967d675p-45},
    {0x1.7200000000000p-1, 0x1.4c9e09e173000p-2, -0x1.e20891b0ad8a4p-45},
    {0x1.7000000000000p-1, 0x1.522ae0738a000p-2, 0x1.ebe708164c759p-45},
    {0x1.6e00000000000p-1, 0x1.57bf753c8d000p-2, 0x1.fadedee5d40efp-46},
    {0x1.6c00000000000p-1, 0x1.5d5bddf596000p-2, -0x1.a0b2a08a465dcp-47},
};

static inline uint64_t rv_double_bits(double d) { uint64_t n; memcpy(&n, &d, sizeof n); return n; }
static inline double rv_bits_double(uint64_t n) { double d; memcpy(&d, &n, sizeof d); return d; }

/* sign * e^(x + more), where more is far smaller than x. */
static double rv_exp_of(double x, double more, double sign) {
    double size = fabs(x);
    if (size < 0x1p-54) return sign;
    if (size >= 1024) return sign * (x > 0 ? INFINITY : 0.0);
    double whole = 0x1.71547652b82fep0 * 128 * x + 0x1.8p52;
    int64_t k = (int32_t)rv_double_bits(whole);
    whole -= 0x1.8p52;
    double r = x + whole * -0x1.62e42fefa0000p-8 + whole * -0x1.cf79abc9e3b3ap-47;
    r += more;
    const double *near = rv_exp_table[k & 127];
    int64_t twos = k >> 7;
    double r2 = r * r;
    double rest = near[0] + r + r2 * (0x1.ffffffffffdbdp-2 + r * 0x1.555555555543cp-3) +
                  r2 * r2 * (0x1.55555cf172b91p-5 + r * 0x1.1111167a4d017p-7);
    uint64_t bits = rv_double_bits(near[1]);
    if (size < 512) {
        double scale = rv_bits_double(bits + ((uint64_t)twos << 52));
        return sign * (scale + scale * rest);
    }
    if (k >= 0) {
        double scale = rv_bits_double(bits + ((uint64_t)(twos - 1009) << 52));
        return sign * (0x1p1009 * (scale + scale * rest));
    }
    /* The smallest numbers have fewer digits, so it's rounded for those. */
    double scale = rv_bits_double(bits + ((uint64_t)(twos + 1022) << 52));
    double y = scale + scale * rest;
    if (y < 1) {
        double low = scale - y + scale * rest;
        double high = 1 + y;
        low = 1 - high + y + low;
        y = (high + low) - 1;
    }
    return sign * (0x1p-1022 * y);
}

static double rv_exp(double x) {
    return x - x == 0 ? rv_exp_of(x, 0, 1) : exp(x);
}

static inline double rv_two_to(int n) { return rv_bits_double((uint64_t)(n + 1023) << 52); }
/* d with the last 27 of its bits dropped, so a product of two is exact. */
static inline double rv_top_half(double d) { return rv_bits_double(rv_double_bits(d) & ~0x7ffffffull); }

/* log(x), in full as the number given back and *low. */
static double rv_log_parts(double size, double *low) {
    int64_t twos = 0;
    if (size < 0x1p-1022) {
        size *= 0x1p52;
        twos = -52;
    }
    uint64_t bits = rv_double_bits(size), from = bits - 0x3fe6955500000000u;
    const double *near = rv_log_table[from >> 45 & 127];
    twos += (int64_t)from >> 52;
    bits -= from & 0xfffull << 52;
    double z = rv_bits_double(bits), zh = rv_bits_double((bits + (1ull << 31)) & ~0xffffffffull);
    double rh = zh * near[0] - 1, rl = (z - zh) * near[0], r = rh + rl;
    double t1 = (double)twos * 0x1.62e42fefa3800p-1 + near[1], t2 = t1 + r;
    double l1 = (double)twos * 0x1.ef35793c76730p-45 + near[2], l2 = t1 - t2 + r;
    double a = -0.5 * r, a2 = r * a, a3 = r * a2, ah = -0.5 * rh, ah2 = rh * ah;
    double h = t2 + ah2, l3 = rl * (a + ah), l4 = t2 - h + ah2;
    double p = a3 * (0x1.555555555556p-2 * -2 + r * (-0x1.0000000000006p-2 * -2) +
                     a2 * (0x1.999999959554ep-3 * 4 + r * (-0x1.555555529a47ap-3 * 4) +
                           a2 * (0x1.2495b9b4845e9p-3 * -8 + r * (-0x1.0002b8b263fc3p-3 * -8))));
    double l = l1 + l2 + l3 + l4 + p, high = h + l;
    *low = h - high + l;
    return high;
}

static double rv_log(double x) {
    double low;
    return x - x == 0 && x > 0 ? rv_log_parts(x, &low) : log(x);
}

/* log(x) * (high + low), for the bases 10 and 2. */
static double rv_log_times(double x, double high, double low) {
    if (!isfinite(x)) return x;
    double rest, whole = rv_log_parts(x, &rest), top = rv_top_half(whole);
    return top * high + ((whole - top + rest) * high + whole * low);
}

static double rv_power(double x, double y) {
    double size = fabs(x), sign = 1;
    if (x - x != 0 || y - y != 0 || x == 0 || y == 0) return pow(x, y);
    if (x < 0) {
        if (floor(y) != y) return pow(x, y);
        if (fmod(y, 2) != 0) sign = -1;
    }
    if (fabs(y) < 0x1p-65 || size == 1) return sign;
    if (fabs(y) >= 0x1p63) return (size > 1) == (y > 0) ? INFINITY : 0.0;
    double low, high = rv_log_parts(size, &low);
    /* times y */
    double yh = rv_bits_double(rv_double_bits(y) & ~0x7ffffffull), yl = y - yh;
    double hh = rv_bits_double(rv_double_bits(high) & ~0x7ffffffull), hl = high - hh + low;
    return rv_exp_of(yh * hh, yl * hh + y * hl, sign);
}

/* sin, cos, tan and atan2, worked out the way fdlibm does:
 *
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 * Developed at SunSoft, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this software is freely
 * granted, provided that this notice is preserved. */

/* The digits of 2/pi, 24 bits at a time, and pi/2 in pieces. */
static const int32_t rv_two_over_pi[] = {
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041,
    0xFE5163, 0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C,
    0xFE1DEB, 0x1CB129, 0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41,
    0x3991D6, 0x398353, 0x39F49C, 0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F,
    0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF, 0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D,
    0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292, 0xEA6BFB, 0x5FB11F, 0x8D5D08,
    0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3, 0x91615E, 0xE61B08,
    0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA, 0x73A8C9,
    0x60E27B, 0xC08C6B,
};
static const double rv_half_pi[] = {
    1.57079625129699707031e+00, 7.54978941586159635335e-08, 5.39030252995776476554e-15,
    3.28200341580791294123e-22, 1.27065575308067607349e-29,
};

/* The same for a big x, where the digits of 2/pi that matter are far along. */
static double rv_less_many_turns(double x, double *low, int *turns) {
    double size = fabs(x), at[3], f[20], q[20], sum[20];
    int32_t whole[20];
    int e = 0;
    while (size >= 0x1p24) {
        size *= 0x1p-24;
        e += 24;
    }
    while (size < 0x1p23) {
        size *= 2;
        e--;
    }
    for (int i = 0; i < 3; i++) {
        at[i] = floor(size);
        size = (size - at[i]) * 0x1p24;
    }
    int last = at[2] != 0 ? 2 : at[1] != 0 ? 1 : 0;
    int from = e < 3 ? 0 : (e - 3) / 24, shift = e - 24 * (from + 1), terms = 4, half = 0, n = 0;
    double z;
    for (int i = 0; i <= last + 4; i++) f[i] = from - last + i < 0 ? 0.0 : rv_two_over_pi[from - last + i];
    for (int i = 0; i <= 4; i++) {
        q[i] = 0;
        for (int j = 0; j <= last; j++) q[i] += at[j] * f[last + i - j];
    }
    while (true) {
        z = q[terms];
        for (int i = 0, j = terms; j > 0; i++, j--) {
            double up = floor(0x1p-24 * z);
            whole[i] = (int32_t)(z - 0x1p24 * up);
            z = q[j - 1] + up;
        }
        z *= rv_two_to(shift);
        z -= 8.0 * floor(z * 0.125);
        n = (int)z;
        z -= n;
        half = 0;
        if (shift > 0) {
            int more = whole[terms - 1] >> (24 - shift);
            n += more;
            whole[terms - 1] -= more << (24 - shift);
            half = whole[terms - 1] >> (23 - shift);
        } else if (shift == 0) {
            half = whole[terms - 1] >> 23;
        } else if (z >= 0.5) {
            half = 2;
        }
        if (half > 0) {
            bool carry = false;
            n++;
            for (int i = 0; i < terms; i++) {
                if (carry) {
                    whole[i] = 0xffffff - whole[i];
                } else if (whole[i] != 0) {
                    carry = true;
                    whole[i] = 0x1000000 - whole[i];
                }
            }
            if (shift == 1) whole[terms - 1] &= 0x7fffff;
            if (shift == 2) whole[terms - 1] &= 0x3fffff;
            if (half == 2) {
                z = 1.0 - z;
                if (carry) z -= rv_two_to(shift);
            }
        }
        int seen = 0;
        for (int i = terms - 1; i >= 4; i--) seen |= whole[i];
        if (z != 0 || seen != 0) break;
        /* Too much cancelled: take more digits of 2/pi. */
        int more = 1;
        while (whole[4 - more] == 0) more++;
        for (int i = terms + 1; i <= terms + more; i++) {
            f[last + i] = rv_two_over_pi[from + i];
            q[i] = 0;
            for (int j = 0; j <= last; j++) q[i] += at[j] * f[last + i - j];
        }
        terms += more;
    }
    if (z == 0) {
        terms--;
        shift -= 24;
        while (whole[terms] == 0) {
            terms--;
            shift -= 24;
        }
    } else {
        z *= rv_two_to(-shift);
        if (z >= 0x1p24) {
            double up = floor(0x1p-24 * z);
            whole[terms] = (int32_t)(z - 0x1p24 * up);
            terms++;
            shift += 24;
            whole[terms] = (int32_t)up;
        } else {
            whole[terms] = (int32_t)z;
        }
    }
    double unit = rv_two_to(shift);
    for (int i = terms; i >= 0; i--) {
        q[i] = unit * whole[i];
        unit *= 0x1p-24;
    }
    for (int i = terms; i >= 0; i--) {
        sum[terms - i] = 0;
        for (int k = 0; k <= 4 && k <= terms - i; k++) sum[terms - i] += rv_half_pi[k] * q[i + k];
    }
    double y = 0;
    for (int i = terms; i >= 0; i--) y += sum[i];
    double rest = sum[0] - y;
    for (int i = 1; i <= terms; i++) rest += sum[i];
    bool minus = (half != 0) != (x < 0);
    *low = minus ? -rest : rest;
    *turns = (x < 0 ? -n : n) & 7;
    return minus ? -y : y;
}

/* x less the nearest multiple of pi/2, as the number given back and *low.
 * *turns is which multiple it was. */
static double rv_less_turns(double x, double *low, int *turns) {
    double size = fabs(x);
    if (!isfinite(x)) { /* infinity is at no angle */
        *low = 0;
        *turns = 0;
        return x - x;
    }
    if (size < 1647099) {
        double n = x * 6.36619772367581382433e-01 + 6755399441055744.0 - 6755399441055744.0;
        double r = x - n * 1.57079632673412561417e+00, w = n * 6.07710050650619224932e-11;
        double y = r - w;
        if (fabs(y) < size * 0x1p-15) {
            double t = r;
            w = n * 6.07710050630396597660e-11;
            r = t - w;
            w = n * 2.02226624879595063154e-21 - ((t - r) - w);
            y = r - w;
            if (fabs(y) < size * 0x1p-48) {
                t = r;
                w = n * 2.02226624871116645580e-21;
                r = t - w;
                w = n * 8.47842766036889956997e-32 - ((t - r) - w);
                y = r - w;
            }
        }
        *low = (r - y) - w;
        *turns = (int)n;
        return y;
    }
    return rv_less_many_turns(x, low, turns);
}

static double rv_sin_part(double x, double low) {
    double z = x * x, w = z * z;
    double r = 8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * 2.75573137070700676789e-06) +
               z * w * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10);
    double v = z * x;
    return x - ((z * (0.5 * low - v * r) - low) - v * -1.66666666666666324348e-01);
}

static double rv_cos_part(double x, double low) {
    double z = x * x, w = z * z;
    double r = z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * 2.48015872894767294178e-05)) +
               w * w * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11));
    double half = 0.5 * z, one = 1.0 - half;
    return one + (((1.0 - one) - half) + (z * r - x * low));
}

static double rv_sin(double x) {
    double low = 0;
    int turns = 0;
    if (fabs(x) < 0x1p-26) return x;
    if (fabs(x) > 0.785398) x = rv_less_turns(x, &low, &turns);
    double y = turns & 1 ? rv_cos_part(x, low) : rv_sin_part(x, low);
    return turns & 2 ? -y : y;
}

static double rv_cos(double x) {
    double low = 0;
    int turns = 0;
    if (fabs(x) > 0.785398) x = rv_less_turns(x, &low, &turns);
    double y = turns & 1 ? rv_sin_part(x, low) : rv_cos_part(x, low);
    return ((turns + 1) & 2) ? -y : y;
}

static double rv_tan(double x) {
    double low = 0;
    int turns = 0;
    if (fabs(x) < 0x1p-27) return x;
    if (fabs(x) > 0.785398) x = rv_less_turns(x, &low, &turns);
    bool odd = turns & 1, big = fabs(x) >= 0.6744, minus = x < 0;
    if (big) {
        if (minus) {
            x = -x;
            low = -low;
        }
        x = (7.85398163397448278999e-01 - x) + (3.06161699786838301793e-17 - low);
        low = 0;
    }
    double z = x * x, w = z * z;
    double r = 1.33333333333201242699e-01 + w * (2.18694882948595424599e-02 + w * (3.59207910759131235356e-03 +
               w * (5.88041240820264096874e-04 + w * (7.81794442939557092300e-05 + w * -1.85586374855275456654e-05))));
    double v = z * (5.39682539762260521377e-02 + w * (8.86323982359930005737e-03 + w * (1.45620945432529025516e-03 +
               w * (2.46463134818469906812e-04 + w * (7.14072491382608190305e-05 + w * 2.59073051863633712884e-05)))));
    double s = z * x;
    r = low + z * (s * (r + v) + low) + s * 3.33333333333334091986e-01;
    w = x + r;
    if (big) {
        s = odd ? -1 : 1;
        v = s - 2.0 * (x + (r - w * w / (w + s)));
        return minus ? -v : v;
    }
    if (!odd) return w;
    double wh = rv_top_half(w), a = -1.0 / w, ah = rv_top_half(a);
    v = r - (wh - x);
    return ah + a * (1.0 + ah * wh + ah * v);
}

/* The angle whose tangent is x, for x from 0 up. */
static double rv_atan(double x) {
    double high = 0, low = 0;
    if (x >= 0x1p66) return 1.57079632679489655800e+00;
    if (x < 0x1p-27) return x;
    if (x >= 2.4375) {
        high = 1.57079632679489655800e+00, low = 6.12323399573676603587e-17;
        x = -1.0 / x;
    } else if (x >= 1.1875) {
        high = 9.82793723247329054082e-01, low = 1.39033110312309984516e-17;
        x = (x - 1.5) / (1.0 + 1.5 * x);
    } else if (x >= 0.6875) {
        high = 7.85398163397448278999e-01, low = 3.06161699786838301793e-17;
        x = (x - 1.0) / (x + 1.0);
    } else if (x >= 0.4375) {
        high = 4.63647609000806093515e-01, low = 2.26987774529616870924e-17;
        x = (2.0 * x - 1.0) / (2.0 + x);
    }
    double z = x * x, w = z * z;
    double s1 = z * (3.33333333333329318027e-01 + w * (1.42857142725034663711e-01 + w * (9.09088713343650656196e-02 +
                w * (6.66107313738753120669e-02 + w * (4.97687799461593236017e-02 + w * 1.62858201153657823623e-02)))));
    double s2 = w * (-1.99999999998764832476e-01 + w * (-1.11111104054623557880e-01 + w * (-7.69187620504482999495e-02 +
                w * (-5.83357013379057348645e-02 + w * -3.65315727442169155270e-02))));
    if (high == 0) return x - x * (s1 + s2);
    return high - ((x * (s1 + s2) - low) - x);
}

static double rv_atan2(double y, double x) {
    if (x - x != 0 || y - y != 0 || x == 0 || y == 0) return atan2(y, x);
    double z = rv_atan(fabs(y / x));
    if (x < 0) z = 3.1415926535897931160E+00 - (z - 1.2246467991473531772E-16);
    return y < 0 ? -z : z;
}

/* How long the line from 0, 0 to x, y is. */
static double rv_hypot(double x, double y) {
    if (isinf(x) || isinf(y)) return INFINITY; /* whatever the other is */
    double a = fabs(x), b = fabs(y), scale = 1;
    if (a < b) {
        a = fabs(y);
        b = fabs(x);
    }
    if (a - a != 0 || b == 0) return a;
    if (b < a * 0x1p-60) return a + b;
    if (a > 0x1p510) {
        scale = 0x1p700;
        a *= 0x1p-700;
        b *= 0x1p-700;
    } else if (b < 0x1p-450) {
        scale = 0x1p-700;
        a *= 0x1p700;
        b *= 0x1p700;
    }
    double ah = rv_top_half(a), al = a - ah, bh = rv_top_half(b), bl = b - bh;
    double a2 = a * a, a3 = ah * ah - a2 + 2 * ah * al + al * al;
    double b2 = b * b, b3 = bh * bh - b2 + 2 * bh * bl + bl * bl;
    return scale * sqrt(b3 + a3 + b2 + a2);
}

static RV rv_math_sin(RV x, RvWhere w) { return rv_decimal(rv_sin(rv_num(x, "sin", w))); }
static RV rv_math_cos(RV x, RvWhere w) { return rv_decimal(rv_cos(rv_num(x, "cos", w))); }
static RV rv_math_tan(RV x, RvWhere w) { return rv_decimal(rv_tan(rv_num(x, "tan", w))); }
static RV rv_math_atan2(RV y, RV x, RvWhere w) { return rv_decimal(rv_atan2(rv_num(y, "atan2", w), rv_num(x, "atan2", w))); }
static RV rv_math_hypot(RV x, RV y, RvWhere w) { return rv_decimal(rv_hypot(rv_num(x, "hypot", w), rv_num(y, "hypot", w))); }
static RV rv_math_radians(RV x, RvWhere w) { return rv_decimal(rv_num(x, "radians", w) * (3.14159265358979323846 / 180.0)); }
static RV rv_math_degrees(RV x, RvWhere w) { return rv_decimal(rv_num(x, "degrees", w) * (180.0 / 3.14159265358979323846)); }
static RV rv_math_result(double d, const char *fn, RvWhere w) {
    if (isinf(d)) rv_stop(w, NULL, "the answer of math.%s is too big for a number (the most is about 1.8e308).", fn);
    return rv_decimal(d);
}
static RV rv_math_pow(RV x, RV n, RvWhere w) {
    double a = rv_num(x, "pow", w), b = rv_num(n, "pow", w);
    if (x.kind == RV_WHOLE && n.kind == RV_WHOLE && n.as.i >= 0) {
        /* Whole numbers give a whole number, exactly. */
        int64_t out = 1, by = x.as.i;
        for (int64_t left = n.as.i; left; left >>= 1) {
            if ((left & 1) && __builtin_mul_overflow(out, by, &out)) rv_too_big(w);
            if (left > 1 && __builtin_mul_overflow(by, by, &by)) rv_too_big(w);
        }
        return rv_whole(out);
    }
    if (a == 0 && b < 0) rv_stop(w, NULL, "math.pow can't raise 0 to a number below 0: that divides by zero.");
    if (a < 0 && b != floor(b))
        rv_stop(w, NULL, "math.pow can't raise a negative number (%s) to a power that isn't whole (%s).", rv_brief(x), rv_brief(n));
    return rv_math_result(rv_power(a, b), "pow", w);
}
static RV rv_math_exp(RV x, RvWhere w) { return rv_math_result(rv_exp(rv_num(x, "exp", w)), "exp", w); }
static RV rv_math_log(RV x, RV base, RvWhere w) {
    double d = rv_num(x, "log", w), by = base.kind == RV_NOTHING ? 0 : rv_num(base, "log", w);
    if (d <= 0) rv_stop(w, NULL, "math.log needs a number above 0, but got %s.", rv_brief(x));
    if (base.kind == RV_NOTHING) return rv_decimal(rv_log(d));
    if (by <= 0 || by == 1) rv_stop(w, NULL, "the base setting needs a number above 0 that isn't 1, but got %s.", rv_brief(base));
    return rv_decimal(by == 10 ? rv_log_times(d, 0x1.bcb7b10000000p-2, 0x1.49b9438ca9aaep-28) : by == 2 ? rv_log_times(d, 0x1.7154760000000p+0, 0x1.4ae0bf85ddf44p-26) : rv_log(d) / rv_log(by));
}
static RV rv_math_clamp(RV x, RV low, RV high, RvWhere w) {
    double l = rv_num(low, "clamp", w), h = rv_num(high, "clamp", w);
    rv_num(x, "clamp", w);
    if (l > h) rv_stop(w, NULL, "math.clamp needs low to be no bigger than high, but got %s and %s.", rv_brief(low), rv_brief(high));
    if (rv_as_double(x) < l) return low;
    if (rv_as_double(x) > h) return high;
    return x;
}

#define RV_MATH1(name) static RV rvb_math_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_math_##name(argv[0], RV_NOWHERE); }
#define RV_MATH2(name) static RV rvb_math_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_math_##name(argv[0], argv[1], RV_NOWHERE); }
RV_MATH1(sqrt) RV_MATH1(abs) RV_MATH1(floor) RV_MATH1(ceil) RV_MATH1(sin) RV_MATH1(cos) RV_MATH1(tan)
RV_MATH1(radians) RV_MATH1(degrees) RV_MATH1(exp) RV_MATH2(atan2) RV_MATH2(hypot) RV_MATH2(pow)
static RV rvb_math_log(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_math_log(argv[0], rv_nothing(), RV_NOWHERE); }
static RV rvb_math_clamp(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_math_clamp(argv[0], argv[1], argv[2], RV_NOWHERE); }

/* ------------------------------------------------------------- file */

#ifndef RV_BOARD

/* `rove test` runs the lines of a file around its tests too, as the tests may
 * use what they make. But one that changes something outside the program, or
 * talks to somebody, must not happen because the file was tested: an invoice
 * would be sent, and a server would never end. */
static void rv_only_for_real(const char *what, RvWhere w) {
    if (!rv_testing || rv_in_test) return;
    rv_stop(w, "put it under  if not system.is_testing():  or in a file of its own that uses this one.",
            "%s is outside the tests here, so rove test would have done it for real.", what);
}

static const char *rv_path(RV path, const char *fn, RvWhere w) {
    if (path.kind != RV_TEXT) rv_stop(w, NULL, "files.%s needs a path as text, but got %s.", fn, rv_type_name(path));
    return rv_uncut_text(path, "a path", w);
}

/* Why a file couldn't be used, in plain words. */
static const char *rv_file_why(int err) {
    switch (err) {
    case ENOENT: return "there's no file or folder with that name";
    case EACCES: return "this program isn't allowed to use it";
    case EISDIR: return "it's a folder, not a file";
    case ENOSPC: return "the disk is full";
    case ENOTDIR: return "part of the path is a file, not a folder";
    default: return strerror(err);
    }
}

static RV rv_files_read(RV path, RvWhere w) {
    const char *p = rv_path(path, "read", w);
    FILE *f = fopen(p, "rb");
    if (!f) {
        int err = errno;
        rv_stop(w, err == ENOENT ? "check the name, or ask first with files.exists(path)." : NULL,
                "I couldn't read \"%s\": %s.", p, rv_file_why(err));
    }
    RvBuf b;
    rv_buf_init(&b);
    char chunk[1 << 14];
    size_t got;
    while ((got = fread(chunk, 1, sizeof chunk, f)) > 0) rv_buf_add(&b, chunk, (int64_t)got);
    bool failed = ferror(f);
    int err = errno;
    fclose(f);
    if (failed) rv_stop(w, NULL, "I couldn't read \"%s\": %s.", p, rv_file_why(err));
    return rv_buf_done(&b);
}

static RV rv_files_lines(RV path, RvWhere w) {
    RV text = rv_files_read(path, w);
    return rv_lines_of(text.as.t->data, text.as.t->len);
}

/* `for line in files.lines(path)` reads a big file a piece at a time, so a
 * file bigger than the computer's memory can be walked through. It gives
 * the same lines as the list would, and the program can't tell them apart:
 *
 * - The lines are those of the file as it was when the loop began. A line
 *   added while the loop runs isn't seen, and before this program writes
 *   over the file, the rest of it is read (rv_lines_before_writing).
 * - A small file is read at once, as files.lines does.
 *
 * rv_lines_close runs however the loop is left, except when the program
 * stops inside it. attempt(...) closes those: see rv_lines_close_to. */
#define RV_LINES_AT_ONCE ((int64_t)1 << 20)
#define RV_LINES_PIECE ((size_t)1 << 18)

static void rv_lines_close_to(RvLines *keep) {
    while (rv_open_lines != keep) {
        RvLines *l = rv_open_lines;
        rv_open_lines = l->outer;
        if (l->fd >= 0) close(l->fd);
        free(l->data);
        free(l->path);
        free(l);
    }
}
static void rv_lines_close(RvLines **l) { rv_lines_close_to((*l)->outer); }

static RvLines *rv_lines_open(RV path, RvWhere w) {
    int fd = -1;
    struct stat info;
#ifndef RV_WEB
    fd = open(rv_path(path, "read", w), O_RDONLY | O_CLOEXEC);
    if (fd >= 0 && (fstat(fd, &info) != 0 || !S_ISREG(info.st_mode) || info.st_size <= RV_LINES_AT_ONCE)) {
        close(fd);
        fd = -1;
    }
#endif
    RV text = rv_nothing();
    if (fd < 0) text = rv_files_read(path, w); /* this says why when it can't be read */
    RvLines *l = rv_malloc(sizeof(RvLines));
    *l = (RvLines){.fd = fd, .path = rv_malloc((size_t)path.as.t->len + 1), .where = w, .outer = rv_open_lines};
    memcpy(l->path, path.as.t->data, (size_t)path.as.t->len + 1);
    if (fd < 0) {
        l->cap = l->end = (size_t)text.as.t->len;
        l->data = rv_malloc(l->cap);
        memcpy(l->data, text.as.t->data, l->cap);
    } else {
        l->size = info.st_size;
        l->cap = RV_LINES_PIECE;
        l->data = rv_malloc(l->cap);
    }
    rv_open_lines = l;
    return l;
}

/* Read the next piece of the file, after what is still to be handed out. */
static void rv_lines_more(RvLines *l) {
    if (l->start > 0) memmove(l->data, l->data + l->start, l->end - l->start);
    l->end -= l->start;
    l->start = 0;
    if (l->end == l->cap) l->data = rv_malloc_realloc(l->data, l->cap *= 2);
    size_t want = l->cap - l->end;
    if ((int64_t)want > l->size - l->at) want = (size_t)(l->size - l->at);
    ssize_t got = pread(l->fd, l->data + l->end, want, (off_t)l->at);
    if (got < 0 && errno == EINTR) return;
    if (got < 0) rv_stop(l->where, NULL, "I couldn't read \"%s\": %s.", l->path, rv_file_why(errno));
    l->end += (size_t)got;
    l->at += got;
    if (got == 0 || l->at == l->size) { /* got == 0: another program made it shorter */
        close(l->fd);
        l->fd = -1;
    }
}

/* The next line, without its "\n" (or "\r\n"), as rv_lines_of has them. */
static bool rv_lines_next(RvLines *l, RV *line) {
    size_t looked = 0;
    char *stop;
    while (!(stop = memchr(l->data + l->start + looked, '\n', l->end - l->start - looked)) && l->fd >= 0) {
        looked = l->end - l->start;
        rv_lines_more(l);
    }
    if (!stop && l->start == l->end) return false;
    size_t end = stop ? (size_t)(stop - l->data) : l->end;
    size_t length = end - l->start;
    if (length > 0 && l->data[end - 1] == '\r') length--;
    *line = rv_text_n(l->data + l->start, (int64_t)length);
    l->start = stop ? end + 1 : end;
    return true;
}

/* This program is about to write over a file: loops that walk through that
 * file's lines take in the rest first. */
static void rv_lines_before_writing(const char *path) {
    struct stat it, file;
    if (!rv_open_lines || stat(path, &it) != 0) return;
    for (RvLines *l = rv_open_lines; l; l = l->outer)
        if (l->fd >= 0 && fstat(l->fd, &file) == 0 && file.st_dev == it.st_dev && file.st_ino == it.st_ino)
            while (l->fd >= 0) rv_lines_more(l);
}

static RV rv_file_put(RV path, RV text, const char *fn, const char *mode, RvWhere w) {
    rv_only_for_real(mode[0] == 'w' ? "files.write" : "files.append", w);
    const char *p = rv_path(path, fn, w);
    if (text.kind != RV_TEXT)
        rv_stop(w, "turn it into text first, like text(x).", "files.%s needs text to write, but got %s.", fn,
                rv_type_name(text));
    if (mode[0] == 'w') rv_lines_before_writing(p);
    FILE *f = fopen(p, mode);
    if (!f) rv_stop(w, NULL, "I couldn't write to \"%s\": %s.", p, rv_file_why(errno));
    size_t put = fwrite(text.as.t->data, 1, (size_t)text.as.t->len, f);
    int err = errno;
    if (fclose(f) != 0 || put != (size_t)text.as.t->len)
        rv_stop(w, NULL, "I couldn't write to \"%s\": %s.", p, rv_file_why(err ? err : errno));
    return rv_nothing();
}

static RV rv_files_write(RV path, RV text, RvWhere w) { return rv_file_put(path, text, "write", "wb", w); }
static RV rv_files_append(RV path, RV text, RvWhere w) { return rv_file_put(path, text, "append", "ab", w); }

static RV rv_files_exists(RV path, RvWhere w) {
    struct stat info;
    return rv_bool(stat(rv_path(path, "exists", w), &info) == 0);
}

static RV rv_files_delete(RV path, RvWhere w) {
    rv_only_for_real("files.delete", w);
    const char *p = rv_path(path, "delete", w);
    if (remove(p) != 0) rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", p, rv_file_why(errno));
    return rv_nothing();
}

static RV rv_files_is_folder(RV path, RvWhere w) {
    struct stat info;
    return rv_bool(stat(rv_path(path, "is_folder", w), &info) == 0 && S_ISDIR(info.st_mode));
}

static int rv_text_order(const void *a, const void *b);

/* Add the names in folder `p` to `out`, each after `prefix` (like "guide/").
   With deep, the files in the folders inside it too, and not the folders themselves. */
/* The folders on the way down to the one being looked through. A link that
 * leads back to one of them isn't followed: that would never end. */
typedef struct RvInside {
    dev_t dev;
    ino_t ino;
    const struct RvInside *outer;
} RvInside;

static bool rv_goes_round(const RvInside *inside, const struct stat *info) {
    for (; inside; inside = inside->outer)
        if (inside->dev == info->st_dev && inside->ino == info->st_ino) return true;
    return false;
}

static void rv_files_list_into(RvList *out, const char *p, const char *prefix, int deep, const RvInside *outer, RvWhere w) {
    struct stat own;
    RvInside here = {0, 0, outer};
    if (stat(p, &own) == 0) {
        here.dev = own.st_dev;
        here.ino = own.st_ino;
    }
    DIR *d = opendir(p);
    if (!d) {
        const char *why = errno == ENOTDIR ? "it's a file, not a folder" : rv_file_why(errno);
        rv_stop(w, NULL, "I couldn't look in the folder \"%s\": %s.", p, why);
    }
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        size_t full_len = strlen(p) + strlen(e->d_name) + 2, name_len = strlen(prefix) + strlen(e->d_name) + 2;
        char *full = malloc(full_len), *name = malloc(name_len);
        snprintf(full, full_len, "%s/%s", p, e->d_name);
        snprintf(name, name_len, "%s%s", prefix, e->d_name);
        struct stat info;
        if (deep && stat(full, &info) == 0 && S_ISDIR(info.st_mode) && !rv_goes_round(&here, &info)) {
            size_t inner_len = strlen(name) + 2;
            char *inner = malloc(inner_len);
            snprintf(inner, inner_len, "%s/", name);
            rv_files_list_into(out, full, inner, deep, &here, w);
            free(inner);
        } else {
            rv_list_push(out, rv_text(name));
        }
        free(full);
        free(name);
    }
    closedir(d);
}

static RV rv_files_list(RV path, int deep, RvWhere w) {
    const char *p = rv_path(path, "list", w);
    RvList *out = rv_list_new(16);
    rv_files_list_into(out, p, "", deep, NULL, w);
    qsort(rv_items(out), (size_t)out->len, sizeof(RV), rv_text_order);
    return rv_list_value(out);
}

static int rv_text_order(const void *a, const void *b) {
    const RvText *x = ((const RV *)a)->as.t, *y = ((const RV *)b)->as.t;
    int c = memcmp(x->data, y->data, (size_t)(x->len < y->len ? x->len : y->len));
    return c ? c : (x->len > y->len) - (x->len < y->len);
}

static RV rv_files_make_folder(RV path, RvWhere w) {
    const char *p = rv_path(path, "make_folder", w);
    char partial[4096];
    size_t n = strlen(p);
    if (n >= sizeof partial) rv_stop(w, NULL, "this path is too long: \"%s\".", p);
    memcpy(partial, p, n + 1);
    for (size_t i = 1; i <= n; i++) {
        if (partial[i] != '/' && partial[i] != 0) continue;
        char keep = partial[i];
        partial[i] = 0;
        if (mkdir(partial, 0777) != 0 && errno != EEXIST)
            rv_stop(w, NULL, "I couldn't make the folder \"%s\": %s.", partial, rv_file_why(errno));
        partial[i] = keep;
    }
    struct stat info;
    if (stat(p, &info) != 0 || !S_ISDIR(info.st_mode))
        rv_stop(w, NULL, "I couldn't make the folder \"%s\": a file already has that name.", p);
    return rv_nothing();
}


/* Copy one file, byte for byte, keeping whether it can be run. */
static void rv_copy_file(const char *from, const char *to, RvWhere w) {
    FILE *in = fopen(from, "rb");
    if (!in) rv_stop(w, NULL, "I couldn't copy \"%s\": %s.", from, rv_file_why(errno));
    rv_lines_before_writing(to);
    FILE *out = fopen(to, "wb");
    if (!out) {
        int why = errno;
        fclose(in);
        rv_stop(w, NULL, "I couldn't copy to \"%s\": %s.", to, rv_file_why(why));
    }
    char chunk[1 << 16];
    size_t n;
    while ((n = fread(chunk, 1, sizeof chunk, in)) > 0)
        if (fwrite(chunk, 1, n, out) != n) {
            int why = errno;
            fclose(in);
            fclose(out);
            rv_stop(w, NULL, "I couldn't copy to \"%s\": %s.", to, rv_file_why(why));
        }
    fclose(in);
    if (fclose(out) != 0) rv_stop(w, NULL, "I couldn't copy to \"%s\": %s.", to, rv_file_why(errno));
    struct stat info;
    if (stat(from, &info) == 0) chmod(to, info.st_mode & 0777);
}

static char *rv_path_join(const char *folder, const char *name) {
    size_t a = strlen(folder), b = strlen(name);
    char *p = rv_alloc_atomic(a + b + 2);
    memcpy(p, folder, a);
    p[a] = '/';
    memcpy(p + a + 1, name, b + 1);
    return p;
}

/* Inside a folder, a link is copied as a link (so a link to .. or to
 * /etc doesn't copy what it points to), and a special file like a FIFO
 * stops the copy rather than waiting on it forever. */
static void rv_copy_tree(const char *from, const char *to, RvWhere w) {
    struct stat info;
    if (lstat(from, &info) != 0) rv_stop(w, NULL, "I couldn't copy \"%s\": %s.", from, rv_file_why(errno));
    if (S_ISLNK(info.st_mode)) {
        char target[4096];
        ssize_t n = readlink(from, target, sizeof target - 1);
        if (n < 0) rv_stop(w, NULL, "I couldn't copy the link \"%s\": %s.", from, rv_file_why(errno));
        target[n] = 0;
        if (symlink(target, to) != 0) rv_stop(w, NULL, "I couldn't copy the link to \"%s\": %s.", to, rv_file_why(errno));
        return;
    }
    if (S_ISREG(info.st_mode)) {
        rv_copy_file(from, to, w);
        return;
    }
    if (!S_ISDIR(info.st_mode))
        rv_stop(w, NULL, "files.copy can only copy files, folders and links, but \"%s\" is a special file (like a pipe or a device).", from);
    if (mkdir(to, 0777) != 0 && errno != EEXIST) rv_stop(w, NULL, "I couldn't make the folder \"%s\": %s.", to, rv_file_why(errno));
    DIR *d = opendir(from);
    if (!d) rv_stop(w, NULL, "I couldn't copy \"%s\": %s.", from, rv_file_why(errno));
    struct dirent *e;
    while ((e = readdir(d))) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        rv_copy_tree(rv_path_join(from, e->d_name), rv_path_join(to, e->d_name), w);
    }
    closedir(d);
}

/* Copy a file, or a folder with everything in it. */
static RV rv_files_copy(RV from, RV to, RvWhere w) {
    rv_only_for_real("files.copy", w);
    const char *a = rv_path(from, "copy", w), *b = rv_path(to, "copy", w);
    struct stat x, y;
    if (stat(a, &x) != 0) rv_stop(w, NULL, "I couldn't copy \"%s\": %s.", a, rv_file_why(errno));
    if (stat(b, &y) == 0 && x.st_dev == y.st_dev && x.st_ino == y.st_ino)
        rv_stop(w, NULL, "files.copy can't copy \"%s\" onto itself.", a);
    if (S_ISDIR(x.st_mode)) {
        /* Into itself would never end. Compare real paths, so "a/" and
         * "./a" and links can't hide it: make the new folder, then look. */
        bool made = mkdir(b, 0777) == 0;
        char *real_a = realpath(a, NULL), *real_b = realpath(b, NULL);
        size_t n = real_a ? strlen(real_a) : 0;
        bool inside = real_a && real_b && strncmp(real_b, real_a, n) == 0 && (real_b[n] == '/' || real_b[n] == 0);
        free(real_a);
        free(real_b);
        if (inside) {
            if (made) rmdir(b);
            rv_stop(w, NULL, "files.copy can't copy the folder \"%s\" into itself.", a);
        }
        if (made) rmdir(b); /* rv_copy_tree makes it again */
    }
    if (!S_ISDIR(x.st_mode) && !S_ISREG(x.st_mode))
        rv_stop(w, NULL, "files.copy can only copy files, folders and links, but \"%s\" is a special file (like a pipe or a device).", a);
    if (S_ISREG(x.st_mode)) rv_copy_file(a, b, w);
    else rv_copy_tree(a, b, w);
    return rv_nothing();
}

static void rv_delete_tree(const char *path, RvWhere w);

/* Move or rename a file or folder. */
static RV rv_files_move(RV from, RV to, RvWhere w) {
    rv_only_for_real("files.move", w);
    const char *a = rv_path(from, "move", w), *b = rv_path(to, "move", w);
    if (rename(a, b) != 0) {
#ifdef EXDEV
        if (errno == EXDEV) {
            /* To another disk: copy it next to where it goes, give it its
             * name once it's whole, and only then delete the old one. */
            size_t n = strlen(b);
            while (n > 1 && b[n - 1] == '/') n--;
            char *near = rv_alloc_atomic(n + 32);
            snprintf(near, n + 32, "%.*s.moving-%ld", (int)n, b, (long)getpid());
            rv_copy_tree(a, near, w);
            if (rename(near, b) != 0) {
                int why = errno;
                rv_delete_tree(near, w);
                rv_stop(w, NULL, "I couldn't move \"%s\" to \"%s\": %s.", a, b, rv_file_why(why));
            }
            rv_delete_tree(a, w);
            return rv_nothing();
        }
#endif
        if (errno == EINVAL) rv_stop(w, NULL, "files.move can't move the folder \"%s\" into itself.", a);
        rv_stop(w, NULL, "I couldn't move \"%s\" to \"%s\": %s.", a, b, rv_file_why(errno));
    }
    return rv_nothing();
}

static struct stat rv_stat(RV path, const char *fn, RvWhere w) {
    const char *p = rv_path(path, fn, w);
    struct stat info;
    if (stat(p, &info) != 0) rv_stop(w, NULL, "files.%s couldn't look at \"%s\": %s.", fn, p, rv_file_why(errno));
    return info;
}

/* When a file last changed, in seconds since 1970 like time.seconds(). */
static RV rv_files_modified(RV path, RvWhere w) {
    struct stat info = rv_stat(path, "modified", w);
#if defined(__APPLE__)
    return rv_decimal((double)info.st_mtimespec.tv_sec + (double)info.st_mtimespec.tv_nsec * 1e-9);
#elif defined(_WIN32)
    return rv_decimal((double)info.st_mtime);
#else
    return rv_decimal((double)info.st_mtim.tv_sec + (double)info.st_mtim.tv_nsec * 1e-9);
#endif
}

static RV rv_files_size(RV path, RvWhere w) {
    struct stat info = rv_stat(path, "size", w);
    if (S_ISDIR(info.st_mode)) rv_stop(w, NULL, "files.size is for files, but \"%s\" is a folder.", path.as.t->data);
    return rv_whole((int64_t)info.st_size);
}

/* The full path of a file or folder, from the top of the disk, with
 * links followed and . and .. worked out; nothing if it isn't there. */
static RV rv_files_full_path(RV path, RvWhere w) {
    char *full = realpath(rv_path(path, "full_path", w), NULL);
    if (!full) return rv_nothing();
    RV out = rv_text(full);
    free(full);
    return out;
}

/* A new, empty folder of its own in the computer's place for temporary
 * files. It stays until it's deleted. */
static RV rv_files_temp_folder(RvWhere w) {
    const char *base = getenv("TMPDIR");
    if (!base || !*base) base = "/tmp";
    char *path = rv_path_join(base, "rove-XXXXXX");
#ifdef RV_WEB
    (void)path;
    rv_stop(w, NULL, "files.temp_folder doesn't work in a web browser, which has no files.");
    return rv_nothing();
#else
    if (!mkdtemp(path)) rv_stop(w, NULL, "I couldn't make a temporary folder: %s.", rv_file_why(errno));
    return rv_text(path);
#endif
}

static void rv_delete_tree(const char *path, RvWhere w) {
    struct stat info;
    if (lstat(path, &info) != 0) rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", path, rv_file_why(errno));
    if (S_ISDIR(info.st_mode)) { /* a link to a folder is deleted, not followed */
        DIR *d = opendir(path);
        if (!d) rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", path, rv_file_why(errno));
        struct dirent *e;
        while ((e = readdir(d))) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
            rv_delete_tree(rv_path_join(path, e->d_name), w);
        }
        closedir(d);
        if (rmdir(path) != 0) rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", path, rv_file_why(errno));
    } else if (unlink(path) != 0) {
        rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", path, rv_file_why(errno));
    }
}

/* Delete a folder and everything in it. */
static RV rv_files_delete_folder(RV path, RvWhere w) {
    rv_only_for_real("files.delete_folder", w);
    const char *p = rv_path(path, "delete_folder", w);
    char *real = realpath(p, NULL);
    bool top = real && strcmp(real, "/") == 0;
    const char *home = getenv("HOME");
    bool is_home = real && home && strcmp(real, home) == 0;
    free(real);
    if (top || is_home) rv_stop(w, NULL, "files.delete_folder won't delete \"%s\": it's %s.", p, top ? "the whole disk" : "your home folder");
    struct stat info;
    if (lstat(p, &info) != 0) rv_stop(w, NULL, "I couldn't delete \"%s\": %s.", p, rv_file_why(errno));
    if (!S_ISDIR(info.st_mode)) rv_stop(w, "use files.delete for a file.", "files.delete_folder needs a folder, but \"%s\" isn't one.", p);
    rv_delete_tree(p, w);
    return rv_nothing();
}

/* Every file under a path with when it changed and its size, for noticing
 * changes. A missing path is simply left out. */
static void rv_snapshot_path(RvDict *seen, const char *path, const RvInside *outer) {
    struct stat info;
    if (stat(path, &info) != 0 || rv_goes_round(outer, &info)) return;
    RvInside here = {info.st_dev, info.st_ino, outer};
#if defined(__APPLE__)
    double changed = (double)info.st_mtimespec.tv_sec + (double)info.st_mtimespec.tv_nsec * 1e-9;
#elif defined(_WIN32)
    double changed = (double)info.st_mtime;
#else
    double changed = (double)info.st_mtim.tv_sec + (double)info.st_mtim.tv_nsec * 1e-9;
#endif
    RV mark = rv_list_of(2, (RV[]){rv_decimal(changed), rv_whole((int64_t)info.st_size)});
    if (!S_ISDIR(info.st_mode)) {
        rv_dict_put(seen, rv_text(path), mark);
        return;
    }
    rv_dict_put(seen, rv_text(path), rv_list_of(2, (RV[]){rv_decimal(0), rv_whole(0)})); /* folders: only being there counts */
    DIR *d = opendir(path);
    if (!d) return;
    struct dirent *e;
    while ((e = readdir(d))) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        rv_snapshot_path(seen, rv_path_join(path, e->d_name), &here);
    }
    closedir(d);
}

static RvDict *rv_snapshot_paths(RV paths) {
    RvDict *seen = rv_dict_new(16);
    if (paths.kind == RV_TEXT) rv_snapshot_path(seen, paths.as.t->data, NULL);
    else
        for (int64_t i = 0; i < paths.as.l->len; i++) rv_snapshot_path(seen, rv_item(paths.as.l, i).as.t->data, NULL);
    return seen;
}

/* Wait until a file in these paths (files or folders, looked at all the
 * way down) is changed, made or deleted, and give back which ones. Gives
 * back [] if `seconds` pass first; 0 waits as long as it takes. It looks
 * ten times a second, which works everywhere. */
static RV rv_files_wait_for_change(RV paths, RV seconds, RvWhere w) {
    if (paths.kind == RV_LIST) {
        for (int64_t i = 0; i < paths.as.l->len; i++)
            if (rv_item(paths.as.l, i).kind != RV_TEXT)
                rv_stop(w, NULL, "files.wait_for_change needs paths as text, but got %s.", rv_brief(rv_item(paths.as.l, i)));
            else rv_uncut_text(rv_item(paths.as.l, i), "a path", w);
    } else if (paths.kind != RV_TEXT) {
        rv_stop(w, NULL, "files.wait_for_change needs a path or a list of paths, but got %s.", rv_brief(paths));
    } else {
        rv_uncut_text(paths, "a path", w);
    }
    if (!rv_is_number(seconds) || rv_as_double(seconds) < 0)
        rv_stop(w, NULL, "files.wait_for_change needs 0 or more seconds, but got %s.", rv_brief(seconds));
    double limit = rv_as_double(seconds), started = rv_now();
    RvDict *before = rv_snapshot_paths(paths);
    for (;;) {
        fflush(stdout);
        rv_wait_time(0.1);
        RvDict *now = rv_snapshot_paths(paths);
        RvList *changed = rv_list_new(4);
        for (int64_t i = 0; i < now->len; i++) {
            int64_t at = rv_dict_find(before, now->keys[i]);
            if (at < 0 || !rv_equal(before->values[at], now->values[i])) rv_list_push(changed, now->keys[i]);
        }
        for (int64_t i = 0; i < before->len; i++)
            if (rv_dict_find(now, before->keys[i]) < 0) rv_list_push(changed, before->keys[i]);
        if (changed->len) return rv_list_value(changed);
        if (limit > 0 && rv_now() - started >= limit) return rv_list_value(changed);
        before = now;
    }
}

#else /* a board has no files or folders */

static RV rv_files_missing(const char *name, RvWhere w) {
    rv_stop(w, "keep what the program needs in the program itself, or in a list or dictionary.",
            "%s doesn't work " RV_NOT_HERE ": a board has no files or folders.", name);
    return rv_nothing();
}
static RV rv_files_read(RV path, RvWhere w) { (void)path; return rv_files_missing("files.read", w); }
static RV rv_files_lines(RV path, RvWhere w) { (void)path; return rv_files_missing("files.lines", w); }
static RvLines *rv_lines_open(RV path, RvWhere w) { rv_files_lines(path, w); return NULL; }
static bool rv_lines_next(RvLines *l, RV *line) { (void)l; (void)line; return false; }
static void rv_lines_close(RvLines **l) { (void)l; }
static void rv_lines_close_to(RvLines *keep) { (void)keep; }
static RV rv_files_write(RV path, RV text, RvWhere w) { (void)path; (void)text; return rv_files_missing("files.write", w); }
static RV rv_files_append(RV path, RV text, RvWhere w) { (void)path; (void)text; return rv_files_missing("files.append", w); }
static RV rv_files_exists(RV path, RvWhere w) { (void)path; return rv_files_missing("files.exists", w); }
static RV rv_files_delete(RV path, RvWhere w) { (void)path; return rv_files_missing("files.delete", w); }
static RV rv_files_is_folder(RV path, RvWhere w) { (void)path; return rv_files_missing("files.is_folder", w); }
static RV rv_files_list(RV path, int deep, RvWhere w) { (void)path; (void)deep; return rv_files_missing("files.list", w); }
static RV rv_files_make_folder(RV path, RvWhere w) { (void)path; return rv_files_missing("files.make_folder", w); }
static RV rv_files_copy(RV from, RV to, RvWhere w) { (void)from; (void)to; return rv_files_missing("files.copy", w); }
static RV rv_files_move(RV from, RV to, RvWhere w) { (void)from; (void)to; return rv_files_missing("files.move", w); }
static RV rv_files_modified(RV path, RvWhere w) { (void)path; return rv_files_missing("files.modified", w); }
static RV rv_files_size(RV path, RvWhere w) { (void)path; return rv_files_missing("files.size", w); }
static RV rv_files_temp_folder(RvWhere w) { return rv_files_missing("files.temp_folder", w); }
static RV rv_files_full_path(RV path, RvWhere w) { (void)path; return rv_files_missing("files.full_path", w); }
static RV rv_files_delete_folder(RV path, RvWhere w) { (void)path; return rv_files_missing("files.delete_folder", w); }
static RV rv_files_wait_for_change(RV paths, RV seconds, RvWhere w) { (void)paths; (void)seconds; return rv_files_missing("files.wait_for_change", w); }

#endif

/* ------------------------------------------------------------- time */

static double rv_started_at;

static RV rv_time_now(RvWhere w) {
    (void)w;
    return rv_decimal(rv_now() - rv_started_at);
}

static RV rv_time_seconds(RvWhere w) {
    (void)w;
#ifdef RV_BOARD
    return rv_decimal(rv_now()); /* a board has no calendar clock: seconds since it started */
#else
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return rv_decimal((double)t.tv_sec + (double)t.tv_nsec / 1e9);
#endif
}

static RV rv_time_sleep(RV seconds, RvWhere w) {
    if (!rv_is_number(seconds)) rv_stop(w, NULL, "time.sleep needs a number of seconds, but got %s.", rv_type_name(seconds));
    double d = rv_as_double(seconds);
    if (d < 0) rv_stop(w, NULL, "time.sleep can't wait a negative time (%s seconds).", rv_brief(seconds));
    fflush(stdout); /* show what was printed before waiting */
#if defined(RV_WEB)
    /* A browser page can't stop and wait: it would freeze. Say so, as
     * the JavaScript build does, instead of not waiting at all. */
    rv_stop(w, "wait with page.after(seconds, then) or page.every(seconds, then) from the page package.", "time.sleep doesn't work in a web browser, which mustn't stop the page.");
#elif defined(RV_BOARD)
    double until = rv_now() + d;
    while (d >= 0.001) { /* the board waits in milliseconds, then the rest */
        rv_hw_delay((uint32_t)(d * 1000));
        d = until - rv_now();
    }
    while (rv_now() < until) {}
#else
    rv_wait_time(d);
#endif
    return rv_nothing();
}

/* A moment as a calendar date and clock time, in a time zone: "local"
 * (the computer's own), "UTC", or a name like "Asia/Kolkata" or
 * "America/New_York" from the time zone database. */
static const char *const rv_weekdays[] = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
static const char *const rv_months[] = {"January", "February", "March", "April", "May", "June", "July",
                                        "August", "September", "October", "November", "December"};

#ifdef RV_WEB
/* In a browser the page works out the date (rove-web.js, "date"), with the
 * browser's own time zone list, the same way a JavaScript build does. */
static RV rv_web_ask(const char *op, const char *shown, RV a, RV b, RV c, RvWhere w);
#endif

#if !defined(RV_BOARD) && !defined(_WIN32) && !defined(RV_WEB)
/* Is this a time zone the computer knows? Asking the C library with a
 * name it doesn't know quietly gives UTC, so look for its file. */
static bool rv_zone_known(const char *zone) {
    if (strcmp(zone, "UTC") == 0 || strcmp(zone, "local") == 0) return true;
    if (!*zone || zone[0] == '/' || strstr(zone, "..")) return false;
    const char *dirs[] = {getenv("TZDIR"), "/usr/share/zoneinfo", "/usr/lib/zoneinfo", "/usr/share/lib/zoneinfo"};
    for (size_t i = 0; i < sizeof dirs / sizeof *dirs; i++) {
        if (!dirs[i]) continue;
        char path[512];
        snprintf(path, sizeof path, "%s/%s", dirs[i], zone);
        struct stat st;
        if (stat(path, &st) == 0 && S_ISREG(st.st_mode)) return true;
    }
    return false;
}
#endif

/* The zone of a date, named by its distance from UTC: "UTC", "UTC+05:30",
 * "UTC-08:00". Short names like "IST" differ between computers and
 * browsers (and mean different places), so Rove names every zone this way. */
static RV rv_zone_text(long offset_minutes) {
    if (offset_minutes == 0) return rv_text("UTC");
    char buf[16];
    long m = offset_minutes < 0 ? -offset_minutes : offset_minutes;
    snprintf(buf, sizeof buf, "UTC%c%02ld:%02ld", offset_minutes < 0 ? '-' : '+', m / 60, m % 60);
    return rv_text(buf);
}

static RV rv_time_date(RV seconds, RV zone, RvWhere w) {
    if (!rv_is_number(seconds))
        rv_stop(w, "like time.date(time.seconds())", "time.date needs a number of seconds since 1970, but got %s.", rv_brief(seconds));
    if (zone.kind != RV_TEXT)
        rv_stop(w, "like <zone: \"Asia/Kolkata\">, \"UTC\" or \"local\"", "the zone setting needs text, but got %s.", rv_brief(zone));
    rv_uncut_text(zone, "a time zone", w);
    /* What a browser's dates can hold, about 270,000 years either way. */
    if (!(fabs(rv_as_double(seconds)) <= 8.64e12))
        rv_stop(w, "seconds, not milliseconds: divide those by 1000.",
                "time.date needs a moment less than 8640000000000 seconds from 1970, but got %s.", rv_brief(seconds));
#ifdef RV_WEB
    RV got = rv_web_ask("date", "time.date", seconds, zone, rv_nothing(), w);
    if (got.kind != RV_DICT)
        rv_stop(w, "a name from the time zone database, like \"Europe/London\" or \"Asia/Kolkata\", or \"UTC\" or \"local\".",
                "I don't know a time zone called \"%s\".", zone.as.t->data);
    return got;
#else
    double at = rv_as_double(seconds);
    time_t whole = (time_t)floor(at);
    struct tm parts;
    long offset = 0;
#if defined(RV_BOARD) || defined(_WIN32)
    if (strcmp(zone.as.t->data, "UTC") != 0 && strcmp(zone.as.t->data, "local") != 0)
        rv_stop(w, NULL, "time zones by name don't work " RV_NOT_HERE " yet: use \"UTC\" or \"local\".");
#ifdef _WIN32
    if (strcmp(zone.as.t->data, "local") == 0) localtime_s(&parts, &whole); else gmtime_s(&parts, &whole);
#else
    gmtime_r(&whole, &parts);
#endif
#else
    const char *z = zone.as.t->data;
    if (!rv_zone_known(z))
        rv_stop(w, "a name from the time zone database, like \"Europe/London\" or \"Asia/Kolkata\", or \"UTC\" or \"local\".",
                "I don't know a time zone called \"%s\".", z);
    if (strcmp(z, "UTC") == 0) {
        gmtime_r(&whole, &parts);
    } else {
        /* The C library reads the zone from TZ: set it for this one look. */
        char *kept = getenv("TZ") ? strdup(getenv("TZ")) : NULL;
        bool local = strcmp(z, "local") == 0;
        if (!local) setenv("TZ", z, 1);
        tzset();
        localtime_r(&whole, &parts);
        offset = parts.tm_gmtoff;
        if (!local) {
            if (kept) setenv("TZ", kept, 1); else unsetenv("TZ");
            tzset();
        }
        free(kept);
    }
#endif
    RvDict *d = rv_dict_new(11);
    rv_dict_put(d, rv_text("year"), rv_whole(parts.tm_year + 1900));
    rv_dict_put(d, rv_text("month"), rv_whole(parts.tm_mon + 1));
    rv_dict_put(d, rv_text("day"), rv_whole(parts.tm_mday));
    rv_dict_put(d, rv_text("hour"), rv_whole(parts.tm_hour));
    rv_dict_put(d, rv_text("minute"), rv_whole(parts.tm_min));
    rv_dict_put(d, rv_text("second"), rv_whole(parts.tm_sec));
    rv_dict_put(d, rv_text("weekday"), rv_text(rv_weekdays[parts.tm_wday]));
    rv_dict_put(d, rv_text("month_name"), rv_text(rv_months[parts.tm_mon]));
    rv_dict_put(d, rv_text("day_of_year"), rv_whole(parts.tm_yday + 1));
    rv_dict_put(d, rv_text("zone"), rv_zone_text(offset / 60));
    rv_dict_put(d, rv_text("offset_minutes"), rv_whole(offset / 60));
    return rv_dict_value(d);
#endif
}

/* ------------------------------------------------------------- board */

/* The pins of a microcontroller board (`use board`). On a board, the sketch
 * reaches the real pins with Arduino's functions. On a computer there are
 * no pins, so the program pretends: what it writes is kept, and what it
 * reads is what board.pretend said, so robot code can be tried and tested
 * before it goes onto the board. */
#ifdef RV_BOARD
void rv_hw_pin_mode(int pin, int mode); /* 0 input, 1 output, 2 input pulled up, 3 pulled down */
void rv_hw_digital_write(int pin, int on);
int rv_hw_digital_read(int pin);
int rv_hw_analog_read(int pin);
void rv_hw_analog_write(int pin, int level);
int rv_hw_led_pin(void);
#else
#define RV_PRETEND_PINS 256
static double rv_pretend_pins[RV_PRETEND_PINS];
#endif

static int rv_board_pin(RV pin, const char *fn, RvWhere w) {
    if (pin.kind == RV_DECIMAL && pin.as.d == (double)(int64_t)pin.as.d) pin = rv_whole((int64_t)pin.as.d);
    if (pin.kind != RV_WHOLE || pin.as.i < 0 || pin.as.i > 255)
        rv_stop(w, "pins are numbered from 0; the board's pinout picture shows which is which.",
                "board.%s needs a pin number from 0 to 255, but got %s.", fn, rv_brief(pin));
    return (int)pin.as.i;
}

static RV rv_board_output(RV pin, RvWhere w) {
    int p = rv_board_pin(pin, "output", w);
#ifdef RV_BOARD
    rv_hw_pin_mode(p, 1);
#else
    (void)p;
#endif
    return rv_nothing();
}

static RV rv_board_input(RV pin, int pull, RvWhere w) {
    int p = rv_board_pin(pin, "input", w);
#ifdef RV_BOARD
    rv_hw_pin_mode(p, pull == 1 ? 2 : pull == 2 ? 3 : 0);
#else
    if (pull == 1 && rv_pretend_pins[p] == 0) rv_pretend_pins[p] = 1; /* pulled up: high until pressed */
#endif
    return rv_nothing();
}

static RV rv_board_write(RV pin, RV on, RvWhere w) {
    int p = rv_board_pin(pin, "write", w);
    int level;
    if (on.kind == RV_BOOL) level = on.as.b;
    else if (on.kind == RV_WHOLE && (on.as.i == 0 || on.as.i == 1)) level = (int)on.as.i;
    else
        rv_stop(w, NULL, "board.write needs true (on) or false (off), but got %s.", rv_brief(on));
#ifdef RV_BOARD
    rv_hw_digital_write(p, level);
#else
    rv_pretend_pins[p] = level;
#endif
    return rv_nothing();
}

static RV rv_board_read(RV pin, RvWhere w) {
    int p = rv_board_pin(pin, "read", w);
#ifdef RV_BOARD
    return rv_bool(rv_hw_digital_read(p) != 0);
#else
    return rv_bool(rv_pretend_pins[p] != 0);
#endif
}

static RV rv_board_analog_read(RV pin, RvWhere w) {
    int p = rv_board_pin(pin, "analog_read", w);
#ifdef RV_BOARD
    return rv_whole(rv_hw_analog_read(p));
#else
    double v = rv_pretend_pins[p];
    return v == (double)(int64_t)v ? rv_whole((int64_t)v) : rv_decimal(v);
#endif
}

static RV rv_board_analog_write(RV pin, RV level, RvWhere w) {
    int p = rv_board_pin(pin, "analog_write", w);
    if (level.kind == RV_DECIMAL && level.as.d == (double)(int64_t)level.as.d) level = rv_whole((int64_t)level.as.d);
    if (level.kind != RV_WHOLE || level.as.i < 0 || level.as.i > 255)
        rv_stop(w, "0 is off, 255 fully on, 128 about half.", "board.analog_write needs a level from 0 to 255, but got %s.",
                rv_brief(level));
#ifdef RV_BOARD
    rv_hw_analog_write(p, (int)level.as.i);
#else
    rv_pretend_pins[p] = (double)level.as.i;
#endif
    return rv_nothing();
}

static RV rv_board_led(RvWhere w) {
#ifdef RV_BOARD
    int pin = rv_hw_led_pin();
    if (pin < 0) rv_stop(w, NULL, "this board has no light of its own that Rove knows about.");
    return rv_whole(pin);
#else
    (void)w;
    return rv_whole(13); /* where most Arduino boards have it */
#endif
}

static RV rv_board_on_board(RvWhere w) {
    (void)w;
#ifdef RV_BOARD
    return rv_bool(true);
#else
    return rv_bool(false);
#endif
}

static RV rv_board_pretend(RV pin, RV value, RvWhere w) {
    int p = rv_board_pin(pin, "pretend", w);
    double v;
    if (value.kind == RV_BOOL) v = value.as.b;
    else if (rv_is_number(value)) v = rv_as_double(value);
    else
        rv_stop(w, NULL, "board.pretend needs true, false or a number, but got %s.", rv_brief(value));
#ifdef RV_BOARD
    (void)p; (void)v;
#else
    rv_pretend_pins[p] = v;
#endif
    return rv_nothing();
}

/* ------------------------------------------------------------- random */

/* splitmix64: small, fast and good enough for games and simulations (not
 * for secrets). Seeded from the clock unless random.seed picks a start. */
static uint64_t rv_random_state;
static bool rv_random_seeded;

static uint64_t rv_random_next(void) {
    if (!rv_random_seeded) {
#ifdef RV_BOARD
        /* How long the board has been on, which is nearly the same each time
         * unless the program waited for something first, like a button. */
        rv_random_state = (uint64_t)rv_hw_micros();
#else
        struct timespec t;
        clock_gettime(CLOCK_REALTIME, &t);
        rv_random_state = (uint64_t)t.tv_sec * 1000000007u ^ (uint64_t)t.tv_nsec;
#endif
        rv_random_seeded = true;
    }
    uint64_t z = (rv_random_state += 0x9E3779B97F4A7C15ull);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
    return z ^ (z >> 31);
}

/* A whole number from 0 to n - 1, with every one equally likely. */
static uint64_t rv_random_below(uint64_t n) {
    uint64_t limit = UINT64_MAX - UINT64_MAX % n, x;
    do x = rv_random_next(); while (x >= limit);
    return x % n;
}

/* Random text for secrets, like session ids and passwords to give out:
 * `bytes` bytes from the system's secure random source, written as hex
 * (two characters a byte). random.seed doesn't change these. */
static RV rv_random_token(RV bytes, RvWhere w) {
    if (bytes.kind != RV_WHOLE || bytes.as.i < 1 || bytes.as.i > 1024)
        rv_stop(w, NULL, "random.token needs a whole number of bytes from 1 to 1024, but got %s.", rv_brief(bytes));
    unsigned char raw[1024];
    size_t n = (size_t)bytes.as.i, got = 0;
#if defined(RV_WEB)
    for (size_t at = 0; at < n; at += 256) getentropy(raw + at, n - at > 256 ? 256 : n - at);
    got = n;
#elif defined(RV_BOARD)
    got = rv_hw_random(raw, n);
#elif !defined(_WIN32)
    int fd = open("/dev/urandom", O_RDONLY | O_CLOEXEC);
    while (fd >= 0 && got < n) {
        ssize_t r = read(fd, raw + got, n - got);
        if (r < 0 && errno == EINTR) continue;
        if (r <= 0) break;
        got += (size_t)r;
    }
    if (fd >= 0) close(fd);
#else
    for (unsigned r; got < n && rand_s(&r) == 0; got++) raw[got] = (unsigned char)(r >> 8);
#endif
    if (got < n) rv_stop(w, NULL, "random.token couldn't get secure random bytes from this computer.");
    char hex[2049];
    for (size_t i = 0; i < n; i++) snprintf(hex + 2 * i, 3, "%02x", raw[i]);
    return rv_text_n(hex, (int64_t)(2 * n));
}

static RV rv_random_seed(RV n, RvWhere w) {
    if (n.kind != RV_WHOLE) rv_stop(w, NULL, "random.seed needs a whole number, but got %s.", rv_brief(n));
    rv_random_state = (uint64_t)n.as.i;
    rv_random_seeded = true;
    return rv_nothing();
}

static RV rv_random_number(RV low, RV high, RvWhere w) {
    if (!rv_is_number(low) || !rv_is_number(high))
        rv_stop(w, NULL, "random.number needs two numbers, but got %s and %s.", rv_brief(low), rv_brief(high));
    double a = rv_as_double(low), b = rv_as_double(high);
    if (a > b) rv_stop(w, NULL, "random.number needs low to be no bigger than high, but got %s and %s.", rv_brief(low), rv_brief(high));
    double number = a + (b - a) * ((double)(rv_random_next() >> 11) / 9007199254740992.0);
    /* Rounding can reach high, which isn't one of them. */
    return rv_decimal(number >= b && b > a ? nextafter(b, a) : number);
}

static RV rv_random_whole(RV low, RV high, RvWhere w) {
    if (low.kind != RV_WHOLE || high.kind != RV_WHOLE)
        rv_stop(w, NULL, "random.whole needs two whole numbers, but got %s and %s.", rv_brief(low), rv_brief(high));
    if (low.as.i > high.as.i)
        rv_stop(w, NULL, "random.whole needs low to be no bigger than high, but got %s and %s.", rv_brief(low), rv_brief(high));
    uint64_t span = (uint64_t)high.as.i - (uint64_t)low.as.i + 1;
    if (span == 0) return rv_whole((int64_t)rv_random_next()); /* the whole range */
    return rv_whole((int64_t)((uint64_t)low.as.i + rv_random_below(span)));
}

static RV rv_random_pick(RV items, RvWhere w) {
    if (items.kind != RV_LIST) rv_stop(w, NULL, "random.pick needs a list, but got %s.", rv_type_name(items));
    if (items.as.l->len == 0) rv_stop(w, NULL, "random.pick can't pick from an empty list.");
    return rv_item(items.as.l, rv_random_below((uint64_t)items.as.l->len));
}

static RV rv_random_shuffle(RV items, RvWhere w) {
    if (items.kind != RV_LIST) rv_stop(w, NULL, "random.shuffle needs a list, but got %s.", rv_type_name(items));
    /* Like sort: a var list is shuffled itself, a let list gives a copy. */
    int64_t n = items.as.l->len;
    RvList *out = items.as.l;
    if (!rv_may_change(&out->locked, out->copied)) out = rv_list_part(out, 0, n);
    for (int64_t i = n - 1; i > 0; i--) { /* Fisher-Yates */
        int64_t j = (int64_t)rv_random_below((uint64_t)i + 1);
        RV t = rv_item(out, i);
        rv_put(out, i, rv_item(out, j));
        rv_put(out, j, t);
    }
    return rv_list_value(out);
}

/* ------------------------------------------------------------- system */

static int rv_argc;
static char **rv_argv;

static RV rv_system_args(RvWhere w) {
    (void)w;
    RvList *out = rv_list_new(rv_argc);
    for (int i = 1; i < rv_argc; i++) rv_list_push(out, rv_text(rv_argv[i]));
    return rv_list_value(out);
}

static RV rv_system_env(RV name, RvWhere w) {
    if (name.kind != RV_TEXT) rv_stop(w, NULL, "system.env needs a name as text, but got %s.", rv_type_name(name));
#ifdef RV_BOARD
    const char *value = NULL; /* a board has no environment variables */
#else
    const char *value = getenv(rv_uncut_text(name, "an environment variable's name", w));
#endif
    return value ? rv_text(value) : rv_nothing();
}

static RV rv_system_exit(RV code, RvWhere w) {
    if (code.kind != RV_WHOLE || code.as.i < 0 || code.as.i > 255)
        rv_stop(w, "0 means it went fine; 1 to 255 say something went wrong.", "system.exit needs a whole number from 0 to 255, but got %s.", rv_brief(code));
    fflush(NULL);
    exit(rv_out_end((int)code.as.i));
    return rv_nothing();
}

/* True while `rove test` runs the program for its tests. */
static RV rv_system_is_testing(RvWhere w) {
    (void)w;
    return rv_bool(rv_testing);
}

static RV rv_system_is_terminal(RvWhere w) {
    (void)w;
#if defined(_WIN32) || defined(RV_BOARD)
    return rv_bool(false);
#else
    return rv_bool(isatty(1));
#endif
}

#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
/* What to run, as the argument list exec wants: text goes to the shell,
 * a list is the program and its arguments. */
/* Is this shell command one program with its arguments, like
 * "./hello Mia" or "python3 app.py > out.txt"? Then the shell can become
 * that program ("exec"), so a crash is seen as the program's own and not
 * hidden behind the shell's exit code. */
static bool rv_simple_command(const char *text) {
    if (strpbrk(text, "|&;()`\n")) return false;
    while (*text == ' ' || *text == '\t') text++;
    size_t n = strcspn(text, " \t");
    if (n == 0 || memchr(text, '=', n)) return false; /* VAR=value cmd sets a variable first */
    static const char *const builtins[] = {"exit", "cd", "export", "set", "unset", "read", "eval", "source", ".",
                                           "alias", "if", "for", "while", "until", "case", "{", "!", "return",
                                           "shift", "trap", "wait", "ulimit", "umask", "exec", "command", "type"};
    for (size_t i = 0; i < sizeof builtins / sizeof *builtins; i++)
        if (strlen(builtins[i]) == n && strncmp(text, builtins[i], n) == 0) return false;
    return true;
}

static char **rv_command_words(RV command, RvWhere w) {
    if (command.kind == RV_TEXT) {
        char **words = rv_alloc(4 * sizeof(char *));
        words[0] = "/bin/sh";
        words[1] = "-c";
        words[2] = (char *)rv_uncut_text(command, "a command", w);
        if (rv_simple_command(command.as.t->data)) {
            RvBuf b;
            rv_buf_init(&b);
            rv_buf_cstr(&b, "exec ");
            rv_buf_add(&b, command.as.t->data, command.as.t->len);
            words[2] = rv_buf_done(&b).as.t->data;
        }
        words[3] = NULL;
        return words;
    }
    if (command.kind != RV_LIST || command.as.l->len == 0)
        rv_stop(w, "like system.run(\"ls -l\", {}) or system.run([\"ls\", \"-l\"], {})",
                "system.run needs the command as text or a list of text, but got %s.", rv_brief(command));
    int64_t n = command.as.l->len;
    char **words = rv_alloc((size_t)(n + 1) * sizeof(char *));
    for (int64_t i = 0; i < n; i++) {
        RV word = rv_item(command.as.l, i);
        if (word.kind != RV_TEXT) rv_stop(w, NULL, "every part of the command needs to be text, but got %s.", rv_brief(word));
        words[i] = (char *)rv_uncut_text(word, "a command", w);
    }
    words[n] = NULL;
    return words;
}

/* ------------------------------------------------- running other programs
 *
 * system.run and system.run_all start programs, type their input into
 * them, and collect what they print. Each program is a job. Their input,
 * output and errors are pipes, all watched together with poll, so a
 * program printing a lot never gets stuck waiting for us to read, and
 * several programs can run at once.
 *
 * The options are a dictionary:
 *   "input"    text typed into the program (then its input ends)
 *   "seconds"  the time limit; 0 or missing means no limit
 *   "folder"   the folder it runs in
 *   "env"      environment variables to set: {"NAME": "value"}, or
 *              nothing as the value to take one away
 *   "memory"   the most memory it may use, in megabytes
 *   "keep_input_open"  true leaves its input open after "input", so a
 *              program waiting for more waits (and its time limit says so)
 *              instead of seeing the input end
 *   "passthrough" true lets it use this program's own input, output and
 *              errors, as if it were run directly: nothing is captured
 *              (output and errors are ""), but the time, memory, code and
 *              signal still are, and a time limit still works.
 *   "terminal" true runs it on a pseudo-terminal instead of pipes, as if
 *              a person were typing at a screen. Many programs (C's printf
 *              among them) hold back what they print for a pipe, and lose
 *              it if they crash or are stopped; on a terminal they print
 *              each line at once, and show a question before waiting for
 *              the answer. Its errors appear in its output, as on a screen,
 *              and the input isn't echoed.
 */

typedef struct {
    RV command;
    char **words;
    char **env;     /* NULL: the same as ours */
    const char *folder;
    RV input;
    double limit;   /* seconds; 0 is no limit */
    int64_t memory; /* megabytes; 0 is no limit */
    double most_output; /* bytes; 0 is no limit */
    bool keep_input_open;
    bool terminal;    /* its output goes to a pseudo-terminal, not a pipe */
    bool passthrough; /* it uses our own input, output and errors */

    pid_t pid;
    int to_child, from_out, from_err;
    int input_end; /* our copy of the end the program reads, to see how much it took */
    int64_t sent, input_used;
    RvBuf out, err;
    double started, seconds;
    bool running, ended, timed_out;
    bool output_cut; /* it was stopped for printing more than that */
    int status;
    struct rusage usage;
    const char *stopped_while; /* on a time limit: "reading input", "running" or "waiting" */
    RV result;
} RvJob;

static const char *const rv_run_options[] = {"input", "seconds", "folder", "env", "memory", "most_output", "keep_input_open", "terminal", "passthrough"};
#define RV_RUN_OPTIONS (int)(sizeof rv_run_options / sizeof *rv_run_options)

static RV rv_option(RvDict *options, const char *name) {
    int64_t at = rv_dict_find(options, rv_text(name));
    return at < 0 ? rv_unset() : options->values[at];
}

/* A copy of our environment with `changes` made, for the program. */
static char **rv_changed_env(RV changes, RvWhere w) {
    extern char **environ;
    if (changes.kind != RV_DICT)
        rv_stop(w, "like \"env\": {\"LANG\": \"C\"}", "the \"env\" option needs a dictionary, but got %s.", rv_brief(changes));
    RvDict *d = rv_tidy(changes.as.dict);
    int64_t n = 0;
    while (environ[n]) n++;
    char **env = rv_alloc(sizeof(char *) * (size_t)(n + d->len + 1));
    int64_t used = 0;
    for (int64_t i = 0; i < n; i++) {
        size_t name_len = strcspn(environ[i], "=");
        bool changed = false;
        for (int64_t k = 0; k < d->len && !changed; k++)
            changed = d->keys[k].kind == RV_TEXT && (size_t)d->keys[k].as.t->len == name_len &&
                      memcmp(d->keys[k].as.t->data, environ[i], name_len) == 0;
        if (!changed) env[used++] = environ[i];
    }
    for (int64_t k = 0; k < d->len; k++) {
        RV name = d->keys[k], value = d->values[k];
        if (name.kind != RV_TEXT || name.as.t->len == 0 || memchr(name.as.t->data, '=', (size_t)name.as.t->len))
            rv_stop(w, NULL, "an environment variable's name must be text without \"=\", but got %s.", rv_brief(name));
        rv_uncut_text(name, "an environment variable's name", w);
        if (value.kind == RV_NOTHING) continue;
        if (value.kind != RV_TEXT) value = rv_show(value, false);
        rv_uncut_text(value, "an environment variable", w);
        RvBuf b;
        rv_buf_init(&b);
        rv_buf_add(&b, name.as.t->data, name.as.t->len);
        rv_buf_cstr(&b, "=");
        rv_buf_add(&b, value.as.t->data, value.as.t->len);
        env[used++] = rv_buf_done(&b).as.t->data;
    }
    env[used] = NULL;
    return env;
}

/* Fill in a job from a command and its options, stopping on any mistake
 * before anything starts. */
static void rv_job_setup(RvJob *job, RV command, RV options, RvWhere w) {
    memset(job, 0, sizeof *job);
    job->command = command;
    job->words = rv_command_words(command, w);
    job->input = rv_text("");
    job->to_child = job->from_out = job->from_err = job->input_end = -1;
    if (options.kind == RV_NOTHING) return;
    if (options.kind != RV_DICT)
        rv_stop(w, "like {\"input\": \"Mia\\n\", \"seconds\": 2}", "system.run needs its options as a dictionary, but got %s.",
                rv_brief(options));
    RvDict *d = rv_tidy(options.as.dict);
    for (int64_t i = 0; i < d->len; i++) {
        RV key = d->keys[i];
        bool known = false;
        for (int k = 0; k < RV_RUN_OPTIONS && !known; k++)
            known = key.kind == RV_TEXT && strcmp(key.as.t->data, rv_run_options[k]) == 0;
        if (!known)
            rv_stop(w, "the options are: \"input\", \"seconds\", \"folder\", \"env\", \"memory\", \"most_output\", \"keep_input_open\", \"terminal\" and \"passthrough\".",
                    "system.run doesn't have an option called %s.", rv_brief(key));
    }
    RV input = rv_option(d, "input"), seconds = rv_option(d, "seconds"), folder = rv_option(d, "folder");
    RV env = rv_option(d, "env"), memory = rv_option(d, "memory"), keep = rv_option(d, "keep_input_open");
    RV terminal = rv_option(d, "terminal"), passthrough = rv_option(d, "passthrough");
    if (passthrough.kind != RV_UNSET) {
        if (passthrough.kind != RV_BOOL) rv_stop(w, NULL, "the \"passthrough\" option needs true or false, but got %s.", rv_brief(passthrough));
        job->passthrough = passthrough.as.b;
    }
    if (terminal.kind != RV_UNSET) {
        if (terminal.kind != RV_BOOL) rv_stop(w, NULL, "the \"terminal\" option needs true or false, but got %s.", rv_brief(terminal));
        job->terminal = terminal.as.b;
    }
    if (input.kind != RV_UNSET) {
        if (input.kind != RV_TEXT) rv_stop(w, NULL, "the \"input\" option needs text, but got %s.", rv_brief(input));
        job->input = input;
    }
    if (seconds.kind != RV_UNSET) {
        if (!rv_is_number(seconds) || rv_as_double(seconds) < 0)
            rv_stop(w, NULL, "the \"seconds\" option needs 0 or more seconds, but got %s.", rv_brief(seconds));
        job->limit = rv_as_double(seconds);
    }
    if (folder.kind != RV_UNSET) {
        if (folder.kind != RV_TEXT) rv_stop(w, NULL, "the \"folder\" option needs text, but got %s.", rv_brief(folder));
        job->folder = rv_uncut_text(folder, "a path", w);
    }
    if (env.kind != RV_UNSET) job->env = rv_changed_env(env, w);
    if (memory.kind != RV_UNSET) {
        if (!rv_is_number(memory) || rv_as_double(memory) < 1)
            rv_stop(w, NULL, "the \"memory\" option needs a number of megabytes, 1 or more, but got %s.", rv_brief(memory));
        job->memory = (int64_t)rv_as_double(memory);
    }
    RV most = rv_option(d, "most_output");
    if (most.kind != RV_UNSET) {
        if (!rv_is_number(most) || !(rv_as_double(most) > 0))
            rv_stop(w, NULL, "the \"most_output\" option needs a number of megabytes, more than 0, but got %s.", rv_brief(most));
        job->most_output = rv_as_double(most) * 1048576.0;
    }
    if (keep.kind != RV_UNSET) {
        if (keep.kind != RV_BOOL) rv_stop(w, NULL, "the \"keep_input_open\" option needs true or false, but got %s.", rv_brief(keep));
        job->keep_input_open = keep.as.b;
    }
    if (job->passthrough && (job->input.as.t->len > 0 || job->keep_input_open || job->terminal))
        rv_stop(w, "with passthrough it reads our own input, so leave those out.",
                "the \"passthrough\" option can't go with \"input\", \"keep_input_open\" or \"terminal\".");
    if (job->terminal) {
        /* A terminal passes a line on only when it ends, and holds at most
         * 4095 characters of one line (MAX_CANON); the rest would be lost. */
        const char *p = job->input.as.t->data, *end = p + job->input.as.t->len;
        while (p < end) {
            const char *nl = memchr(p, '\n', (size_t)(end - p));
            const char *line_end = nl ? nl : end;
            if (line_end - p > 4095)
                rv_stop(w, "leave out \"terminal\" to send long lines through a pipe.",
                        "with \"terminal\": true, each line of input can be at most 4095 bytes, but one is %lld.",
                        (long long)(line_end - p));
            p = line_end + 1;
        }
    }
}

/* What a job gives back when it couldn't start, the way a shell says so:
 * exit code 127 and the reason in its errors. */
static void rv_job_failed(RvJob *job, const char *why) {
    rv_buf_cstr(&job->err, why);
    job->status = 127 << 8; /* as if it exited with 127 */
    job->ended = true;
}

/* A pseudo-terminal as a pair like pipe() gives: [0] is our end, to read
 * what the program prints, and [1] is the program's end. It's set not to
 * turn "\n" into "\r\n", so the output reads the same as from a pipe. */
static int rv_open_terminal(int ends[2]) {
    int ours = posix_openpt(O_RDWR | O_NOCTTY);
    if (ours < 0 || grantpt(ours) != 0 || unlockpt(ours) != 0) return -1;
    char *name = ptsname(ours);
    int theirs = name ? open(name, O_RDWR | O_NOCTTY) : -1;
    if (theirs < 0) {
        close(ours);
        return -1;
    }
    struct termios settings;
    if (tcgetattr(theirs, &settings) == 0) {
        settings.c_oflag &= ~(tcflag_t)OPOST;
        settings.c_lflag &= ~(tcflag_t)ECHO;
        tcsetattr(theirs, TCSANOW, &settings);
    }
    struct winsize size = {24, 80, 0, 0};
    ioctl(theirs, TIOCSWINSZ, &size);
    ends[0] = ours;
    ends[1] = theirs;
    return 0;
}

static void rv_job_close(int *fd);

/* No more input: close the pipe, or on a terminal type Ctrl-D, which ends
 * the input the way it does for a person (twice after an unfinished line). */
static void rv_job_end_input(RvJob *job) {
    if (job->terminal) {
        int64_t n = job->input.as.t->len;
        bool unfinished = n > 0 && job->input.as.t->data[n - 1] != '\n';
        if (write(job->to_child, "\x04\x04", unfinished ? 2 : 1) < 0) {}
    }
    rv_job_close(&job->to_child);
}

/* `rove test` marks the program it runs with ROVE_TESTING. A program
 * that program starts is not the one being tested: if it's a Rove
 * program, it should run as itself. (A `rove test` it starts sets the
 * mark again.) */
static void rv_child_not_a_test(void) {
    unsetenv("ROVE_TESTING");
    unsetenv("ROVE_PROVED");
    unsetenv("ROVE_EXAMPLES");
    unsetenv("ROVE_TEST_ONLY");
}

/* The programs this one is waiting for: below 0 for a process group, as
 * kill wants it. They aren't in our own group, so Ctrl-C and `kill` don't
 * reach them, and they'd go on alone after we've ended. */
#define RV_MOST_WATCHED 256
static pid_t rv_watched[RV_MOST_WATCHED];

static void rv_end_with_ours(int number) {
    int kept = errno;
    for (int i = 0; i < RV_MOST_WATCHED; i++) {
        pid_t one = __atomic_load_n(&rv_watched[i], __ATOMIC_RELAXED);
        if (!one) continue;
        kill(one, SIGTERM);
        kill(one, SIGCONT); /* a stopped one has to run to end */
    }
    signal(number, SIG_DFL);
    raise(number);
    errno = kept;
}

static void rv_watch_program(pid_t one) {
    for (int i = 0; i < RV_MOST_WATCHED; i++) {
        pid_t none = 0;
        if (__atomic_compare_exchange_n(&rv_watched[i], &none, one, false, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) break;
    }
    const int numbers[] = {SIGTERM, SIGHUP, SIGINT};
    for (int i = 0; i < 3; i++) {
        struct sigaction now;
        if (sigaction(numbers[i], NULL, &now) == 0 && !(now.sa_flags & SA_SIGINFO) && now.sa_handler == SIG_DFL)
            signal(numbers[i], rv_end_with_ours);
    }
}

static void rv_unwatch_program(pid_t one) {
    for (int i = 0; i < RV_MOST_WATCHED; i++) {
        pid_t it = one;
        if (__atomic_compare_exchange_n(&rv_watched[i], &it, 0, false, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) return;
    }
}

static void rv_job_start(RvJob *job) {
    rv_buf_init(&job->out);
    rv_buf_init(&job->err);
    job->running = true;
    job->started = rv_now();
    int in[2], out[2], err[2], failed[2];
    /* With a terminal, its input comes from the terminal too, as it would
     * for a person typing: then a program shows its question before it
     * waits for the answer. */
    bool opened = job->terminal ? rv_open_terminal(out) == 0 && (in[0] = dup(out[1])) >= 0 && (in[1] = dup(out[0])) >= 0
                                : pipe(in) == 0 && pipe(out) == 0;
    if (!opened || pipe(err) || pipe(failed)) {
        rv_job_failed(job, "I couldn't start the program: there are too many files open.\n");
        return;
    }
    fcntl(failed[1], F_SETFD, FD_CLOEXEC); /* closes by itself if exec works */
    for (int i = 0; i < 2; i++) { /* only the program should hold its ends */
        fcntl(in[i], F_SETFD, FD_CLOEXEC);
        fcntl(out[i], F_SETFD, FD_CLOEXEC);
        fcntl(err[i], F_SETFD, FD_CLOEXEC);
    }
    fflush(NULL); /* or the child would print our unprinted output again */
    pid_t pid = fork();
    if (pid == 0) {
        /* Signals we ignore would stay ignored in it; it gets the usual. */
        signal(SIGINT, SIG_DFL);
        signal(SIGQUIT, SIG_DFL);
        signal(SIGPIPE, SIG_DFL);
        signal(SIGTSTP, SIG_DFL);
        rv_keys_pause();
        /* Its own process group, so a time limit can stop all it started.
         * With a terminal, its own session, so the terminal is its own. */
        if (job->terminal) {
            setsid();
            ioctl(out[1], TIOCSCTTY, 0);
        } else if (!job->passthrough) {
            /* (With passthrough it stays in our group, so it can still
             * read from our terminal.) */
            setpgid(0, 0);
        }
        if (!job->passthrough) {
            dup2(in[0], 0);
            dup2(out[1], 1);
            dup2(job->terminal ? out[1] : err[1], 2); /* on a terminal, errors show on it too, as on a screen */
        }
        /* What went wrong, if anything: 1 for the folder, 2 for the program. */
        int why[2] = {1, 0};
        if (job->folder && chdir(job->folder) != 0) {
            why[1] = errno;
        } else {
            if (job->memory) {
                struct rlimit most = {(rlim_t)job->memory << 20, (rlim_t)job->memory << 20};
                setrlimit(RLIMIT_AS, &most);
            }
            if (job->env) {
                extern char **environ;
                environ = job->env;
            }
            rv_child_not_a_test();
            execvp(job->words[0], job->words);
            why[0] = 2;
            why[1] = errno;
        }
        if (write(failed[1], why, sizeof why) < 0) {}
        _exit(127);
    }
    close(out[1]);
    close(err[1]);
    close(failed[1]);
    if (pid < 0) {
        close(in[0]); close(in[1]); close(out[0]); close(err[0]); close(failed[0]);
        rv_job_failed(job, "I couldn't start the program: the computer is running too many already.\n");
        return;
    }
    int why[2];
    bool started = read(failed[0], why, sizeof why) != (ssize_t)sizeof why;
    close(failed[0]);
    if (!started) {
        close(in[0]); close(in[1]); close(out[0]); close(err[0]);
        waitpid(pid, NULL, 0);
        char message[1024];
        if (why[0] == 1)
            snprintf(message, sizeof message, "I couldn't go into the folder \"%s\": %s.\n", job->folder,
                     why[1] == ENOENT ? "there's no folder with that name" : strerror(why[1]));
        else
            snprintf(message, sizeof message, "I couldn't start \"%s\": %s.\n", job->words[0],
                     why[1] == ENOENT ? "there's no program with that name" : strerror(why[1]));
        rv_job_failed(job, message);
        return;
    }
    job->pid = pid;
    rv_watch_program(job->passthrough ? pid : -pid);
    if (job->passthrough) { /* nothing to watch but the program itself */
        close(in[0]); close(in[1]); close(out[0]); close(err[0]);
        return;
    }
    job->input_end = in[0];
    job->to_child = in[1];
    job->from_out = out[0];
    job->from_err = err[0];
    fcntl(job->to_child, F_SETFL, O_NONBLOCK); /* write what fits, never wait */
    if (job->input.as.t->len == 0 && !job->keep_input_open) rv_job_end_input(job);
}

/* How much of its input the program has read: what was sent, less what
 * is still waiting in the pipe. */
static void rv_job_count_input(RvJob *job) {
    int waiting = 0;
    if (job->input_end >= 0 && ioctl(job->input_end, FIONREAD, &waiting) != 0) waiting = 0;
    job->input_used = job->sent - waiting;
}

#ifdef __linux__
/* The number Linux gives the read system call on this kind of processor. */
#if defined(__x86_64__)
#define RV_SYS_READ 0
#elif defined(__aarch64__) || defined(__riscv)
#define RV_SYS_READ 63
#elif defined(__i386__) || defined(__arm__)
#define RV_SYS_READ 3
#else
#define RV_SYS_READ -1
#endif

/* What a program was doing when its time ran out, from /proc: reading its
 * input (it wanted more than it was given), running (busy, maybe in a loop
 * that never ends), or waiting for something else. Every process it
 * started counts, since they share its process group. */
static const char *rv_job_activity(pid_t group) {
    DIR *proc = opendir("/proc");
    if (!proc) return NULL;
    bool running = false, reading = false, any = false;
    struct dirent *entry;
    while ((entry = readdir(proc))) {
        if (entry->d_name[0] < '0' || entry->d_name[0] > '9') continue;
        char path[64], line[512];
        snprintf(path, sizeof path, "/proc/%s/stat", entry->d_name);
        FILE *f = fopen(path, "r");
        if (!f) continue;
        size_t n = fread(line, 1, sizeof line - 1, f);
        fclose(f);
        line[n] = 0;
        char *after = strrchr(line, ')'); /* the name in ( ) can hold anything */
        char state;
        int parent, pgrp;
        if (!after || sscanf(after + 1, " %c %d %d", &state, &parent, &pgrp) != 3) continue;
        if (pgrp != group && atoi(entry->d_name) != group) continue;
        any = true;
        if (state == 'R') running = true;
        snprintf(path, sizeof path, "/proc/%s/syscall", entry->d_name);
        f = fopen(path, "r");
        if (!f) continue;
        long number = -1;
        unsigned long fd = 99;
        if (fscanf(f, "%ld %lx", &number, &fd) == 2 && number == RV_SYS_READ && fd == 0) reading = true;
        fclose(f);
    }
    closedir(proc);
    if (!any) return NULL;
    return reading ? "reading input" : running ? "running" : "waiting";
}

/* Stop a program and every process it started, found by their parents in
 * /proc. Each one is paused as it's found, so none can start more while
 * we look, then all of them are killed. */
static void rv_kill_tree(pid_t root) {
    pid_t *tree = malloc(sizeof(pid_t) * 16);
    size_t n = 0, cap = 16;
    tree[n++] = root;
    kill(root, SIGSTOP);
    for (bool found = true; found;) {
        found = false;
        DIR *proc = opendir("/proc");
        if (!proc) break;
        struct dirent *entry;
        while ((entry = readdir(proc))) {
            if (entry->d_name[0] < '0' || entry->d_name[0] > '9') continue;
            char path[64], line[512];
            snprintf(path, sizeof path, "/proc/%s/stat", entry->d_name);
            FILE *f = fopen(path, "r");
            if (!f) continue;
            size_t got = fread(line, 1, sizeof line - 1, f);
            fclose(f);
            line[got] = 0;
            char *after = strrchr(line, ')');
            char state;
            int parent;
            if (!after || sscanf(after + 1, " %c %d", &state, &parent) != 2) continue;
            pid_t pid = atoi(entry->d_name);
            bool parent_in = false, already = false;
            for (size_t i = 0; i < n; i++) {
                if (tree[i] == parent) parent_in = true;
                if (tree[i] == pid) already = true;
            }
            if (!parent_in || already) continue;
            if (n == cap) tree = realloc(tree, sizeof(pid_t) * (cap *= 2));
            tree[n++] = pid;
            kill(pid, SIGSTOP);
            found = true;
        }
        closedir(proc);
    }
    for (size_t i = 0; i < n; i++) kill(tree[i], SIGKILL);
    free(tree);
}
#else
static const char *rv_job_activity(pid_t group) { (void)group; return NULL; }
static void rv_kill_tree(pid_t root) { kill(root, SIGKILL); }
#endif

static void rv_job_close(int *fd) {
    if (*fd >= 0) close(*fd);
    *fd = -1;
}

/* A signal's name, for a program that was stopped by one. */
static RV rv_signal_name(int signal) {
    switch (signal) {
    case SIGSEGV: return rv_text("SIGSEGV");
    case SIGABRT: return rv_text("SIGABRT");
    case SIGFPE: return rv_text("SIGFPE");
    case SIGBUS: return rv_text("SIGBUS");
    case SIGILL: return rv_text("SIGILL");
    case SIGKILL: return rv_text("SIGKILL");
    case SIGTERM: return rv_text("SIGTERM");
    case SIGINT: return rv_text("SIGINT");
    case SIGPIPE: return rv_text("SIGPIPE");
    case SIGXCPU: return rv_text("SIGXCPU");
    case SIGQUIT: return rv_text("SIGQUIT");
    case SIGHUP: return rv_text("SIGHUP");
    case SIGALRM: return rv_text("SIGALRM");
    case SIGUSR1: return rv_text("SIGUSR1");
    case SIGUSR2: return rv_text("SIGUSR2");
    case SIGSTOP: return rv_text("SIGSTOP");
    case SIGTSTP: return rv_text("SIGTSTP");
    case SIGTTIN: return rv_text("SIGTTIN");
    case SIGTTOU: return rv_text("SIGTTOU");
    default: {
        char name[32];
        snprintf(name, sizeof name, "signal %d", signal);
        return rv_text(name);
    }
    }
}

static double rv_round_to(double x, double step) { return round(x / step) * step; }

/* Everything a job found out, as a dictionary. */
static RV rv_job_result(RvJob *job) {
    RvDict *d = rv_dict_new(12);
    int s = job->status;
    bool signalled = !job->timed_out && !job->output_cut && WIFSIGNALED(s);
    double cpu = (double)job->usage.ru_utime.tv_sec + (double)job->usage.ru_utime.tv_usec * 1e-6 +
                 (double)job->usage.ru_stime.tv_sec + (double)job->usage.ru_stime.tv_usec * 1e-6;
    rv_dict_put(d, rv_text("output"), rv_buf_done(&job->out));
    rv_dict_put(d, rv_text("errors"), rv_buf_done(&job->err));
    rv_dict_put(d, rv_text("code"),
                job->timed_out || job->output_cut ? rv_nothing() : rv_whole(WIFEXITED(s) ? WEXITSTATUS(s) : 128 + WTERMSIG(s)));
    rv_dict_put(d, rv_text("timed_out"), rv_bool(job->timed_out));
    rv_dict_put(d, rv_text("output_cut"), rv_bool(job->output_cut));
    rv_dict_put(d, rv_text("signal"), signalled ? rv_signal_name(WTERMSIG(s)) : rv_nothing());
    rv_dict_put(d, rv_text("seconds"), rv_decimal(rv_round_to(job->seconds, 0.001)));
    rv_dict_put(d, rv_text("cpu_seconds"), rv_decimal(rv_round_to(cpu, 0.001)));
    /* ru_maxrss is in kilobytes on Linux, bytes on macOS. */
#ifdef __APPLE__
    double megabytes = (double)job->usage.ru_maxrss / (1024.0 * 1024.0);
#else
    double megabytes = (double)job->usage.ru_maxrss / 1024.0;
#endif
    rv_dict_put(d, rv_text("memory"), rv_decimal(rv_round_to(megabytes, 0.1)));
    rv_dict_put(d, rv_text("input_used"), rv_whole(job->input_used));
    rv_dict_put(d, rv_text("stopped_while"), job->stopped_while ? rv_text(job->stopped_while) : rv_nothing());
    return rv_dict_value(d);
}

/* One look at a running job: has it ended, is its time up, and moving
 * whatever its pipes are ready for. `fds` are its three entries from poll. */
static void rv_job_step(RvJob *job, struct pollfd *fds) {
    if (!job->ended && wait4(job->pid, &job->status, WNOHANG, &job->usage) == job->pid) {
        rv_unwatch_program(job->passthrough ? job->pid : -job->pid);
        job->ended = true;
        job->seconds = rv_now() - job->started;
        rv_job_count_input(job);
        /* Our copy of a terminal's program end would keep it open, and
         * reading would wait for more after the program is gone. */
        if (job->terminal) rv_job_close(&job->input_end);
    }
    char chunk[1 << 14];
    for (int i = 0; i < 2; i++) {
        if (fds[i].fd < 0 || !(fds[i].revents & (POLLIN | POLLHUP | POLLERR))) continue;
        ssize_t n = read(fds[i].fd, chunk, sizeof chunk);
        if (n > 0) rv_buf_add(i == 0 ? &job->out : &job->err, chunk, n);
        else rv_job_close(i == 0 ? &job->from_out : &job->from_err);
    }
    if (job->most_output > 0 && !job->output_cut && (double)(job->out.len + job->err.len) > job->most_output) {
        job->output_cut = true;
        kill(-job->pid, SIGKILL);
        rv_job_close(&job->from_out);
        rv_job_close(&job->from_err);
    }
    if (job->to_child >= 0 && (fds[2].revents & (POLLOUT | POLLERR | POLLHUP))) {
        int64_t left = job->input.as.t->len - job->sent;
        ssize_t n = left > 0 && (fds[2].revents & POLLOUT) ? write(job->to_child, job->input.as.t->data + job->sent, (size_t)left) : 0;
        if (n > 0) job->sent += n;
        bool all_sent = job->sent >= job->input.as.t->len;
        if (n < 0 || (fds[2].revents & (POLLERR | POLLHUP))) rv_job_close(&job->to_child);
        else if (all_sent && !job->keep_input_open) rv_job_end_input(job);
    }
    /* A program can end while something it started keeps the pipes open;
     * then the time limit still applies, but it counts as having ended. */
    if (job->limit > 0 && rv_now() - job->started >= job->limit) {
        if (!job->ended) {
            job->timed_out = true;
            job->seconds = rv_now() - job->started;
            job->stopped_while = rv_job_activity(job->pid);
            rv_job_count_input(job);
        }
        /* The program and everything it started. With passthrough it
         * shares our group, so its processes are found one by one; once
         * it has ended, its pid may belong to someone else. */
        if (!job->passthrough) kill(-job->pid, SIGKILL);
        else if (!job->ended) rv_kill_tree(job->pid);
        rv_job_close(&job->from_out);
        rv_job_close(&job->from_err);
    }
    if (job->ended && job->from_out < 0 && job->from_err < 0) job->running = false;
}

/* Run every job, at most `at_once` at a time, until all have ended. */
typedef struct RvTaskJobs {
    RvTask *task;
    RvJob *jobs;
    int64_t n;
    struct RvTaskJobs *next;
} RvTaskJobs;

/* The programs that tasks are running now. */
static RvTaskJobs *rv_task_jobs = NULL;

/* End the programs of this task, which is cancelled, or of all of them. */
static void rv_jobs_drop_task(RvTask *t) {
    for (RvTaskJobs *at = rv_task_jobs; at; at = at->next) {
        if (t && at->task != t) continue;
        for (int64_t i = 0; i < at->n; i++) {
            RvJob *job = &at->jobs[i];
            if (!job->running || job->pid <= 0) continue;
            if (!job->passthrough) kill(-job->pid, SIGKILL);
            else if (!job->ended) rv_kill_tree(job->pid);
        }
    }
}

static void rv_jobs_drop_all(void) { rv_jobs_drop_task(NULL); }

static void rv_run_jobs(RvJob *jobs, int64_t n, int64_t at_once) {
    RvRunner *me = rv_runner;
    RvTaskJobs ours = {me->task, jobs, n, rv_task_jobs};
    if (me->task) {
        static bool at_end = false;
        if (!at_end) atexit(rv_jobs_drop_all);
        at_end = true;
        rv_task_jobs = &ours;
    }
    signal(SIGPIPE, SIG_IGN); /* a program that stops reading early is fine */
    /* A program using our terminal gets Ctrl-C, and we shouldn't stop too. */
    bool shares_terminal = false;
    for (int64_t i = 0; i < n; i++) shares_terminal = shares_terminal || jobs[i].passthrough;
    struct sigaction ignore, kept_interrupt, kept_quit;
    if (shares_terminal) {
        memset(&ignore, 0, sizeof ignore);
        ignore.sa_handler = SIG_IGN;
        sigaction(SIGINT, &ignore, &kept_interrupt);
        sigaction(SIGQUIT, &ignore, &kept_quit);
    }
    int64_t next = 0, running = 0;
    struct pollfd *fds = rv_malloc(sizeof(struct pollfd) * 3 * (size_t)(at_once ? at_once : 1));
    RvJob **watched = rv_malloc(sizeof(RvJob *) * (size_t)(at_once ? at_once : 1));
    while (next < n || running > 0) {
        while (next < n && running < at_once) {
            RvJob *job = &jobs[next++];
            rv_job_start(job);
            if (job->ended) job->running = false; /* it couldn't start */
            else running++;
        }
        int count = 0;
        for (int64_t i = 0; i < next; i++) {
            RvJob *job = &jobs[i];
            if (!job->running) continue;
            watched[count] = job;
            fds[3 * count] = (struct pollfd){job->from_out, POLLIN, 0};
            fds[3 * count + 1] = (struct pollfd){job->from_err, POLLIN, 0};
            bool more = job->sent < job->input.as.t->len;
            fds[3 * count + 2] = (struct pollfd){more ? job->to_child : -1, POLLOUT, 0};
            count++;
        }
        /* Short waits, so a program ending is noticed even while something
         * it started holds its pipes open. */
        bool went = rv_turn_away();
        int got = poll(fds, (nfds_t)(3 * count), 20), why = errno;
        rv_turn_back_first(went, me);
        if (me->task && me->task->cancelled) {
            for (int i = 0; i < count; i++) watched[i]->limit = 1e-9;
            next = n;
        }
        if (got < 0 && why != EINTR) break;
        for (int i = 0; i < count; i++) {
            RvJob *job = watched[i];
            rv_job_step(job, &fds[3 * i]);
            if (!job->running) running--;
        }
    }
    free(fds);
    free(watched);
    if (me->task)
        for (RvTaskJobs **at = &rv_task_jobs; *at; at = &(*at)->next)
            if (*at == &ours) {
                *at = ours.next;
                break;
            }
    for (int64_t i = 0; i < n; i++) {
        RvJob *job = &jobs[i];
        rv_job_close(&job->to_child);
        rv_job_close(&job->from_out);
        rv_job_close(&job->from_err);
        rv_job_close(&job->input_end);
        if (job->pid > 0 && !job->ended) {
            wait4(job->pid, &job->status, 0, &job->usage);
            rv_unwatch_program(job->passthrough ? job->pid : -job->pid);
            job->seconds = rv_now() - job->started;
        }
        job->result = rv_job_result(job);
    }
    if (shares_terminal) {
        sigaction(SIGINT, &kept_interrupt, NULL);
        sigaction(SIGQUIT, &kept_quit, NULL);
    }
    rv_task_check_cancelled();
}

static RV rv_system_run(RV command, RV options, RvWhere w) {
    rv_only_for_real("system.run", w);
    RvJob *job = rv_alloc(sizeof(RvJob));
    rv_job_setup(job, command, options, w);
    rv_run_jobs(job, 1, 1);
    return job->result;
}

/* Several programs at once: each item of `jobs` is a command, or a
 * dictionary with a "command" and any of system.run's options. Results
 * come back in the same order, each with its "command". `at_once` 0 means
 * as many as the computer has processors. */
static RV rv_system_run_all(RV jobs, RV at_once, RvWhere w) {
    rv_only_for_real("system.run_all", w);
    if (jobs.kind != RV_LIST)
        rv_stop(w, "like system.run_all([{\"command\": \"ls\"}, {\"command\": [\"echo\", \"hi\"]}], 0)",
                "system.run_all needs a list of jobs, but got %s.", rv_brief(jobs));
    if (at_once.kind != RV_WHOLE || at_once.as.i < 0)
        rv_stop(w, "0 runs as many at once as the computer has processors.",
                "system.run_all needs how many to run at once as a whole number, 0 or more, but got %s.", rv_brief(at_once));
    int64_t n = jobs.as.l->len, most = at_once.as.i;
    if (most == 0) most = sysconf(_SC_NPROCESSORS_ONLN) > 0 ? sysconf(_SC_NPROCESSORS_ONLN) : 1;
    RvJob *all = rv_alloc(sizeof(RvJob) * (size_t)(n ? n : 1));
    for (int64_t i = 0; i < n; i++) {
        RV item = rv_item(jobs.as.l, i);
        if (item.kind == RV_TEXT || item.kind == RV_LIST) { /* just a command */
            rv_job_setup(&all[i], item, rv_nothing(), w);
            continue;
        }
        if (item.kind != RV_DICT)
            rv_stop(w, "like {\"command\": [\"python3\", \"hello.py\"], \"input\": \"Mia\\n\"}",
                    "each job for system.run_all is a command or a dictionary, but job %" PRId64 " is %s.", i,
                    rv_brief(item));
        int64_t at = rv_dict_find(rv_tidy(item.as.dict), rv_text("command"));
        if (at < 0) rv_stop(w, NULL, "job %" PRId64 " for system.run_all doesn't say its \"command\".", i);
        /* The rest of the dictionary is the options. */
        RvDict *options = rv_dict_new(item.as.dict->len);
        for (int64_t k = 0; k < item.as.dict->len; k++)
            if (k != at) rv_dict_put(options, item.as.dict->keys[k], item.as.dict->values[k]);
        rv_job_setup(&all[i], item.as.dict->values[at], rv_dict_value(options), w);
    }
    rv_run_jobs(all, n, most);
    RvList *results = rv_list_new(n);
    for (int64_t i = 0; i < n; i++) {
        rv_dict_put(all[i].result.as.dict, rv_text("command"), all[i].command);
        rv_list_push(results, all[i].result);
    }
    return rv_list_value(results);
}
#else
static RV rv_system_run(RV command, RV options, RvWhere w) {
    (void)command; (void)options;
    rv_stop(w, NULL, "system.run doesn't work " RV_NOT_HERE " yet.");
    return rv_nothing();
}
static RV rv_system_run_all(RV jobs, RV at_once, RvWhere w) {
    (void)jobs; (void)at_once;
    rv_stop(w, NULL, "system.run_all doesn't work " RV_NOT_HERE " yet.");
    return rv_nothing();
}
#endif

/* ------------------------------------------- the program's own surroundings
 *
 * What a command-line tool or a shell needs besides running programs: its
 * own folder and environment, whether input has ended, Ctrl-C, programs
 * joined by pipes, and programs left running in the background. */

/* rv_input_has_ended: set by input() when it meets the end, with nothing typed. */

static RV rv_system_input_ended(RvWhere w) {
    (void)w;
    return rv_bool(rv_input_has_ended);
}

#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)

static RV rv_system_folder(RvWhere w) {
    char *here = getcwd(NULL, 0);
    if (!here) rv_stop(w, NULL, "I couldn't tell which folder the program is in: %s.", strerror(errno));
    RV out = rv_text(here);
    free(here);
    return out;
}

static RV rv_system_change_folder(RV path, RvWhere w) {
    if (path.kind != RV_TEXT) rv_stop(w, "like system.change_folder(\"photos\")", "system.change_folder needs a path as text, but got %s.", rv_brief(path));
    if (chdir(rv_uncut_text(path, "a path", w)) != 0) {
        int e = errno;
        rv_stop(w, e == ENOENT ? "files.exists(path) tells you first whether it's there." : NULL,
                "I couldn't go into the folder \"%s\": %s.", path.as.t->data,
                e == ENOENT ? "there's no folder with that name" : e == ENOTDIR ? "that's a file, not a folder" : strerror(e));
    }
    return rv_nothing();
}

static RV rv_system_set_env(RV name, RV value, RvWhere w) {
    if (name.kind != RV_TEXT || name.as.t->len == 0 || memchr(name.as.t->data, '=', (size_t)name.as.t->len))
        rv_stop(w, "like system.set_env(\"LANG\", \"C\")", "system.set_env needs a name as text, without \"=\", but got %s.", rv_brief(name));
    rv_uncut_text(name, "an environment variable's name", w);
    if (value.kind == RV_NOTHING) {
        unsetenv(name.as.t->data);
        return rv_nothing();
    }
    if (value.kind != RV_TEXT) value = rv_show(value, false);
    setenv(name.as.t->data, rv_uncut_text(value, "an environment variable", w), 1);
    return rv_nothing();
}

/* Ctrl-C and Ctrl-\ go to every program in the terminal's foreground, us
 * included. While a program we started is using the terminal, they're
 * meant for it, so we let them pass us by, as a shell does. */
typedef struct { struct sigaction interrupt, quit; } RvSignalsKept;

static void rv_signals_ignore(RvSignalsKept *kept) {
    struct sigaction ignore;
    memset(&ignore, 0, sizeof ignore);
    ignore.sa_handler = SIG_IGN;
    sigaction(SIGINT, &ignore, &kept->interrupt);
    sigaction(SIGQUIT, &ignore, &kept->quit);
}

static void rv_signals_restore(const RvSignalsKept *kept) {
    sigaction(SIGINT, &kept->interrupt, NULL);
    sigaction(SIGQUIT, &kept->quit, NULL);
}

/* In a program we start, Ctrl-C does what it does by default (we may be
 * ignoring it), and a pipe that closes ends it quietly. */
static void rv_child_signals(void) {
    signal(SIGINT, SIG_DFL);
    signal(SIGQUIT, SIG_DFL);
    signal(SIGPIPE, SIG_DFL);
    signal(SIGTSTP, SIG_DFL);
    signal(SIGTTIN, SIG_DFL);
    signal(SIGTTOU, SIG_DFL);
}

static bool rv_interrupts_ignored = false;

static RV rv_system_ignore_interrupts(RV on, RvWhere w) {
    if (on.kind != RV_BOOL) rv_stop(w, NULL, "system.ignore_interrupts needs true or false, but got %s.", rv_brief(on));
    rv_interrupts_ignored = on.as.b;
    signal(SIGINT, on.as.b ? SIG_IGN : SIG_DFL);
    signal(SIGTSTP, on.as.b ? SIG_IGN : SIG_DFL);
    return rv_nothing();
}

/* Where a pipeline's or a background job's input, output and errors go:
 * the options "from", "to", "append", "errors_to", "folder" and "env". */
typedef struct {
    const char *from, *to, *errors_to;
    bool append, errors_with_output, capture;
    const char *folder;
    char **env;
} RvWiring;

static void rv_wiring_setup(RvWiring *wiring, RV options, const char *who, const char *const *allowed, int n_allowed, RvWhere w) {
    memset(wiring, 0, sizeof *wiring);
    if (options.kind == RV_NOTHING) return;
    if (options.kind != RV_DICT)
        rv_stop(w, "like {\"to\": \"out.txt\"}, or {} for none", "%s needs its options as a dictionary, but got %s.", who, rv_brief(options));
    RvDict *d = rv_tidy(options.as.dict);
    for (int64_t i = 0; i < d->len; i++) {
        RV key = d->keys[i];
        bool known = false;
        for (int k = 0; k < n_allowed && !known; k++) known = key.kind == RV_TEXT && strcmp(key.as.t->data, allowed[k]) == 0;
        if (!known) {
            RvBuf b;
            rv_buf_init(&b);
            rv_buf_cstr(&b, "the options are:");
            for (int k = 0; k < n_allowed; k++) {
                rv_buf_cstr(&b, k == 0 ? " \"" : k == n_allowed - 1 ? " and \"" : ", \"");
                rv_buf_cstr(&b, allowed[k]);
                rv_buf_cstr(&b, "\"");
            }
            rv_buf_cstr(&b, ".");
            rv_stop(w, rv_buf_done(&b).as.t->data, "%s doesn't have an option called %s.", who, rv_brief(key));
        }
    }
    const char *paths[] = {"from", "to", "folder"};
    const char **into[] = {&wiring->from, &wiring->to, &wiring->folder};
    for (int i = 0; i < 3; i++) {
        RV v = rv_option(d, paths[i]);
        if (v.kind == RV_UNSET) continue;
        if (v.kind != RV_TEXT) rv_stop(w, NULL, "the \"%s\" option needs a path as text, but got %s.", paths[i], rv_brief(v));
        *into[i] = rv_uncut_text(v, "a path", w);
    }
    RV errors_to = rv_option(d, "errors_to");
    if (errors_to.kind != RV_UNSET) {
        if (errors_to.kind != RV_TEXT)
            rv_stop(w, "\"output\" sends errors where the output goes; anything else is a file's path.",
                    "the \"errors_to\" option needs text, but got %s.", rv_brief(errors_to));
        if (strcmp(errors_to.as.t->data, "output") == 0) wiring->errors_with_output = true;
        else wiring->errors_to = rv_uncut_text(errors_to, "a path", w);
    }
    const char *flags[] = {"append", "capture"};
    bool *flag_into[] = {&wiring->append, &wiring->capture};
    for (int i = 0; i < 2; i++) {
        RV v = rv_option(d, flags[i]);
        if (v.kind == RV_UNSET) continue;
        if (v.kind != RV_BOOL) rv_stop(w, NULL, "the \"%s\" option needs true or false, but got %s.", flags[i], rv_brief(v));
        *flag_into[i] = v.as.b;
    }
    if (wiring->capture && wiring->to)
        rv_stop(w, "keep \"to\" to write the output to a file, or \"capture\" to get it back as text.",
                "the \"capture\" and \"to\" options can't go together.");
    RV env = rv_option(d, "env");
    if (env.kind != RV_UNSET) wiring->env = rv_changed_env(env, w);
}

/* Open a file for a program's input, output or errors, or say why not. */
static int rv_wiring_open(const char *path, bool writing, bool append, RvWhere w) {
    int flags = writing ? O_WRONLY | O_CREAT | (append ? O_APPEND : O_TRUNC) : O_RDONLY;
    if (writing && !append) rv_lines_before_writing(path);
    int fd = open(path, flags | O_CLOEXEC, 0644);
    if (fd < 0) {
        int e = errno;
        rv_stop(w, NULL, "I couldn't %s \"%s\": %s.", writing ? "write to" : "read", path,
                e == ENOENT ? (writing ? "the folder it's in isn't there" : "there's no file with that name") : strerror(e));
    }
    return fd;
}

/* Start one program with these as its input, output and errors, in
 * process group `group` (0: a group of its own). Gives back its pid, or
 * -1 with the reason in `why` if it couldn't start. */
static pid_t rv_launch(char **words, int in, int out, int err, pid_t group, const RvWiring *wiring, char *why, size_t why_size) {
    int failed[2];
    if (pipe(failed) != 0) {
        snprintf(why, why_size, "there are too many files open");
        return -1;
    }
    fcntl(failed[0], F_SETFD, FD_CLOEXEC);
    fcntl(failed[1], F_SETFD, FD_CLOEXEC);
    fflush(NULL);
    pid_t pid = fork();
    if (pid == 0) {
        setpgid(0, group);
        rv_child_signals();
        if (in != 0) dup2(in, 0);
        if (out != 1) dup2(out, 1);
        if (err != 2) dup2(err, 2);
        int reason[2] = {1, 0};
        if (wiring->folder && chdir(wiring->folder) != 0) {
            reason[1] = errno;
        } else {
            if (wiring->env) {
                extern char **environ;
                environ = wiring->env;
            }
            rv_child_not_a_test();
            execvp(words[0], words);
            reason[0] = 2;
            reason[1] = errno;
        }
        if (write(failed[1], reason, sizeof reason) < 0) {}
        _exit(127);
    }
    close(failed[1]);
    if (pid < 0) {
        close(failed[0]);
        snprintf(why, why_size, "the computer is running too many programs already");
        return -1;
    }
    setpgid(pid, group ? group : pid); /* in both, so neither has to wait for the other */
    int reason[2];
    bool started = read(failed[0], reason, sizeof reason) != (ssize_t)sizeof reason;
    close(failed[0]);
    if (started) return pid;
    waitpid(pid, NULL, 0);
    if (reason[0] == 1)
        snprintf(why, why_size, "I couldn't go into the folder \"%s\": %s", wiring->folder,
                 reason[1] == ENOENT ? "there's no folder with that name" : strerror(reason[1]));
    else
        snprintf(why, why_size, "I couldn't start \"%s\": %s", words[0],
                 reason[1] == ENOENT ? "there's no program with that name" : strerror(reason[1]));
    return -1;
}

/* An exit status as Rove shows it: the code, and the signal's name if one
 * ended it. */
static void rv_status_into(RvDict *d, int status) {
    bool signalled = WIFSIGNALED(status);
    rv_dict_put(d, rv_text("code"), rv_whole(WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status)));
    rv_dict_put(d, rv_text("signal"), signalled ? rv_signal_name(WTERMSIG(status)) : rv_nothing());
}

/* Give the terminal to a group of programs, or back to us. Only when there
 * is a terminal, and we're the ones in front on it. */
static struct termios rv_terminal_ours;
static bool rv_terminal_kept;

static bool rv_terminal_to(pid_t group) {
    if (!isatty(0) || tcgetpgrp(0) != getpgrp()) return false;
    rv_keys_pause();
    rv_terminal_kept = tcgetattr(0, &rv_terminal_ours) == 0;
    sigset_t block, old;
    sigemptyset(&block);
    sigaddset(&block, SIGTTOU); /* changing it from the background would stop us */
    sigprocmask(SIG_BLOCK, &block, &old);
    tcsetpgrp(0, group);
    sigprocmask(SIG_SETMASK, &old, NULL);
    return true;
}

/* Take the terminal back, as we left it: a program that was stopped
 * (Ctrl-Z) or crashed may have left it in its own settings. */
static void rv_terminal_back(void) {
    sigset_t block, old;
    sigemptyset(&block);
    sigaddset(&block, SIGTTOU);
    sigprocmask(SIG_BLOCK, &block, &old);
    tcsetpgrp(0, getpgrp());
    if (rv_terminal_kept) tcsetattr(0, TCSADRAIN, &rv_terminal_ours);
    sigprocmask(SIG_SETMASK, &old, NULL);
}

static const char *const rv_pipeline_options[] = {"from", "to", "append", "errors_to", "capture", "folder", "env"};

/* A job: programs joined by pipes (or just one), in a process group of
 * their own. system.start makes one that runs in the background; a
 * pipeline that is stopped with Ctrl-Z becomes one too. */
typedef struct {
    pid_t group;            /* the process group: the first program's pid */
    pid_t *pids;            /* -1 for a program that couldn't start */
    int *statuses;
    bool *done;
    int64_t count;
    bool ended, stopped, listed_done, kept_modes;
    int status, stop_signal;  /* the last program's status; what stopped it */
    struct termios modes;     /* its terminal settings when it was stopped */
    double started, seconds;
    RV command;
} RvBackground;

static RvBackground **rv_background;
static int64_t rv_background_count, rv_background_cap;

/* Start the programs, piped into each other. `front`: they get the terminal. */
static RvBackground *rv_job_spawn(char ***words, int64_t n, int first_in, int last_out, int errors,
                                  const RvWiring *wiring, bool front, RvBuf *problems, RV command) {
    RvBackground *job = rv_alloc(sizeof(RvBackground));
    memset(job, 0, sizeof *job);
    job->pids = rv_alloc_atomic(sizeof(pid_t) * (size_t)n);
    job->statuses = rv_alloc_atomic(sizeof(int) * (size_t)n);
    job->done = rv_alloc_atomic(sizeof(bool) * (size_t)n);
    job->count = n;
    job->command = command;
    job->started = rv_now();
    int in = first_in;
    for (int64_t i = 0; i < n; i++) {
        job->pids[i] = -1;
        job->statuses[i] = 127 << 8;
        job->done[i] = true;
    }
    for (int64_t i = 0; i < n; i++) {
        int link[2] = {-1, -1};
        int out = last_out;
        if (i < n - 1) {
            if (pipe(link) != 0) {
                rv_buf_cstr(problems, "there are too many files open\n");
                break;
            }
            fcntl(link[0], F_SETFD, FD_CLOEXEC);
            fcntl(link[1], F_SETFD, FD_CLOEXEC);
            out = link[1];
        }
        int err = wiring->errors_with_output ? out : errors;
        char why[600];
        job->pids[i] = rv_launch(words[i], in, out, err, job->group, wiring, why, sizeof why);
        if (job->pids[i] < 0) {
            /* As a shell does: say so, and the rest still run. */
            rv_buf_cstr(problems, why);
            rv_buf_cstr(problems, "\n");
        } else {
            job->done[i] = false;
            if (job->group == 0) {
                job->group = job->pids[i];
                if (front) rv_terminal_to(job->group);
            }
        }
        if (in != 0) close(in);
        in = -1;
        if (i < n - 1) {
            close(link[1]);
            in = link[0];
        }
    }
    if (in > 0) close(in);
    return job;
}

static void rv_job_settle(RvBackground *job) {
    bool all = true;
    for (int64_t i = 0; i < job->count; i++) all = all && job->done[i];
    if (all && !job->ended) {
        job->ended = true;
        job->stopped = false;
        job->status = job->statuses[job->count - 1];
        job->seconds = rv_now() - job->started;
    }
}

/* What waitpid said about one of the job's programs. */
static void rv_job_note(RvBackground *job, pid_t pid, int status) {
    for (int64_t i = 0; i < job->count; i++) {
        if (job->pids[i] != pid || job->done[i]) continue;
        if (WIFSTOPPED(status)) {
            job->stopped = true;
            job->stop_signal = WSTOPSIG(status);
        } else if (WIFCONTINUED(status)) {
            job->stopped = false;
        } else {
            job->done[i] = true;
            job->statuses[i] = status;
        }
    }
    rv_job_settle(job);
}

/* Look at the job's programs without waiting. */
static void rv_job_check(RvBackground *job) {
    for (int64_t i = 0; i < job->count; i++) {
        if (job->done[i]) continue;
        int status;
        pid_t got;
        while ((got = waitpid(job->pids[i], &status, WNOHANG | WUNTRACED | WCONTINUED)) < 0 && errno == EINTR) {}
        if (got == job->pids[i]) rv_job_note(job, got, status);
        else if (got < 0) { /* someone else collected it */
            job->done[i] = true;
            job->statuses[i] = 127 << 8;
        }
    }
    rv_job_settle(job);
}

/* Wait until the job ends or is stopped. `limit` seconds at most (0: as
 * long as it takes). False if the time ran out first. */
static bool rv_job_wait(RvBackground *job, double limit) {
    double until = rv_now() + limit;
    for (;;) {
        rv_job_check(job);
        if (job->ended || job->stopped) return true;
        if (limit == 0 && !rv_tasks_alive) {
            int status;
            pid_t got = waitpid(-job->group, &status, WUNTRACED);
            if (got > 0) rv_job_note(job, got, status);
            else if (errno == ECHILD) {
                for (int64_t i = 0; i < job->count; i++) job->done[i] = true;
                rv_job_settle(job);
            }
            continue;
        }
        if (limit > 0 && rv_now() >= until) return false;
        rv_wait_time(0.01);
    }
}

/* Keep a job, so system.resume, system.wait and system.jobs can find it.
 * Gives back its number. */
static int64_t rv_job_keep(RvBackground *job) {
    if (rv_background_count == rv_background_cap) {
        /* On the collector's heap, so the commands the jobs hold are kept. */
        if (!rv_background) rv_add_root(&rv_background, sizeof rv_background);
        int64_t cap = rv_background_cap ? rv_background_cap * 2 : 8;
        RvBackground **more = rv_alloc(sizeof(RvBackground *) * (size_t)cap);
        if (rv_background_count) memcpy(more, rv_background, sizeof(RvBackground *) * (size_t)rv_background_count);
        rv_background = more;
        rv_background_cap = cap;
    }
    rv_background[rv_background_count++] = job;
    return rv_background_count; /* job numbers start at 1 */
}

/* Wait for a job that has the terminal, as a shell does: Ctrl-C and
 * Ctrl-Z are for it, not us. If it's stopped, it's kept as a job (with
 * its terminal settings), and the terminal comes back to us. */
static void rv_job_in_front(RvBackground *job, bool has_terminal) {
    rv_job_wait(job, 0);
    if (job->stopped && has_terminal) job->kept_modes = tcgetattr(0, &job->modes) == 0;
    if (has_terminal) rv_terminal_back();
}

static int64_t rv_job_number(RvBackground *job) {
    for (int64_t i = 0; i < rv_background_count; i++)
        if (rv_background[i] == job) return i + 1;
    return 0;
}

/* A job's result: code, signal, seconds, command, and stopped (its job
 * number, if it was stopped rather than ended). */
static RV rv_background_result(RvBackground *job) {
    RvDict *d = rv_dict_new(5);
    if (job->stopped) {
        rv_dict_put(d, rv_text("code"), rv_whole(128 + job->stop_signal));
        rv_dict_put(d, rv_text("signal"), rv_signal_name(job->stop_signal));
    } else {
        rv_status_into(d, job->status);
    }
    rv_dict_put(d, rv_text("seconds"), rv_decimal(rv_round_to(job->stopped ? rv_now() - job->started : job->seconds, 0.001)));
    rv_dict_put(d, rv_text("command"), job->command);
    int64_t number = job->stopped ? rv_job_number(job) : 0;
    rv_dict_put(d, rv_text("stopped"), number ? rv_whole(number) : rv_nothing());
    if (job->ended) job->listed_done = true; /* told: system.jobs needn't say so */
    return rv_dict_value(d);
}

/* Programs joined by pipes, like a shell's `a | b | c`: what each prints
 * goes straight into the next as it's printed. The first reads this
 * program's input (or "from" a file), the last prints to this program's
 * output (or "to" a file, or "capture"s it). They share the terminal, so
 * Ctrl-C stops them, not us; Ctrl-Z stops them and makes them a job. */
static RV rv_system_pipeline(RV commands, RV options, RvWhere w) {
    rv_only_for_real("system.pipeline", w);
    if (commands.kind != RV_LIST || commands.as.l->len == 0)
        rv_stop(w, "like system.pipeline([[\"ls\"], [\"grep\", \"txt\"]], {})",
                "system.pipeline needs a list of commands, but got %s.", rv_brief(commands));
    int64_t n = commands.as.l->len;
    char ***words = rv_alloc(sizeof(char **) * (size_t)n);
    for (int64_t i = 0; i < n; i++) words[i] = rv_command_words(rv_item(commands.as.l, i), w);
    RvWiring wiring;
    rv_wiring_setup(&wiring, options, "system.pipeline", rv_pipeline_options,
                    (int)(sizeof rv_pipeline_options / sizeof *rv_pipeline_options), w);
    fflush(stdout);
    int first_in = wiring.from ? rv_wiring_open(wiring.from, false, false, w) : 0;
    int captured[2] = {-1, -1};
    int last_out = 1;
    if (wiring.to) last_out = rv_wiring_open(wiring.to, true, wiring.append, w);
    else if (wiring.capture) {
        if (pipe(captured) != 0) rv_stop(w, NULL, "I couldn't start the programs: there are too many files open.");
        fcntl(captured[0], F_SETFD, FD_CLOEXEC);
        fcntl(captured[1], F_SETFD, FD_CLOEXEC);
        last_out = captured[1];
    }
    int errors = 2;
    if (wiring.errors_to) errors = rv_wiring_open(wiring.errors_to, true, wiring.append, w);
    RvSignalsKept kept;
    rv_signals_ignore(&kept);
    signal(SIGPIPE, SIG_IGN);
    RvBuf problems;
    rv_buf_init(&problems);
    bool front = isatty(0) && tcgetpgrp(0) == getpgrp();
    RvBackground *job = rv_job_spawn(words, n, first_in, last_out, errors, &wiring, front, &problems, commands);
    pid_t watched = job->group ? -job->group : 0;
    if (watched) rv_watch_program(watched);
    if (last_out != 1 && !wiring.capture) close(last_out);
    if (captured[1] >= 0) close(captured[1]);
    if (errors != 2) close(errors);
    RvBuf out;
    rv_buf_init(&out);
    if (captured[0] >= 0) {
        char chunk[1 << 14];
        ssize_t got;
        while ((got = read(captured[0], chunk, sizeof chunk)) != 0) {
            if (got < 0) {
                if (errno == EINTR) continue;
                break;
            }
            rv_buf_add(&out, chunk, got);
        }
        close(captured[0]);
    }
    rv_job_in_front(job, front && job->group != 0);
    rv_signals_restore(&kept);
    if (watched) rv_unwatch_program(watched);
    if (job->stopped) rv_job_keep(job);
    if (problems.len > 0 && !wiring.capture) {
        fflush(stdout);
        if (write(2, problems.data, (size_t)problems.len) < 0) {}
    }
    RvList *codes = rv_list_new(n);
    for (int64_t i = 0; i < n; i++) {
        int status = job->statuses[i];
        int code = !job->done[i] ? 128 + job->stop_signal
                 : WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
        rv_list_push(codes, rv_whole(code));
    }
    RV result = rv_background_result(job);
    RvDict *d = result.as.dict;
    rv_dict_put(d, rv_text("codes"), rv_list_value(codes));
    rv_dict_put(d, rv_text("output"), rv_buf_done(&out));
    rv_dict_put(d, rv_text("errors"), rv_buf_done(&problems));
    return result;
}

static const char *const rv_start_options[] = {"from", "to", "append", "errors_to", "folder", "env"};

/* Start a program, or programs joined by pipes (a list of commands), in
 * the background. They don't read the keyboard: their input is empty
 * unless it comes "from" a file. */
static RV rv_system_start(RV command, RV options, RvWhere w) {
    rv_only_for_real("system.start", w);
    bool piped = command.kind == RV_LIST && command.as.l->len > 0 && rv_item(command.as.l, 0).kind == RV_LIST;
    int64_t n = piped ? command.as.l->len : 1;
    char ***words = rv_alloc(sizeof(char **) * (size_t)n);
    for (int64_t i = 0; i < n; i++) words[i] = rv_command_words(piped ? rv_item(command.as.l, i) : command, w);
    RvWiring wiring;
    rv_wiring_setup(&wiring, options, "system.start", rv_start_options,
                    (int)(sizeof rv_start_options / sizeof *rv_start_options), w);
    int in = wiring.from ? rv_wiring_open(wiring.from, false, false, w) : open("/dev/null", O_RDONLY | O_CLOEXEC);
    int out = wiring.to ? rv_wiring_open(wiring.to, true, wiring.append, w) : 1;
    int err = wiring.errors_to && !wiring.errors_with_output ? rv_wiring_open(wiring.errors_to, true, wiring.append, w) : 2;
    fflush(stdout);
    RvBuf problems;
    rv_buf_init(&problems);
    RvBackground *job = rv_job_spawn(words, n, in, out, err, &wiring, false, &problems, command);
    if (out != 1) close(out);
    if (err != 2) close(err);
    if (job->group == 0) {
        problems.len--; /* the last line's end */
        rv_buf_cstr(&problems, ".");
        rv_stop(w, NULL, "%s", rv_buf_done(&problems).as.t->data);
    }
    if (problems.len > 0) {
        fflush(stdout);
        if (write(2, problems.data, (size_t)problems.len) < 0) {}
    }
    return rv_whole(rv_job_keep(job));
}

static RvBackground *rv_background_job(RV job, const char *who, RvWhere w) {
    if (job.kind != RV_WHOLE || job.as.i < 1 || job.as.i > rv_background_count)
        rv_stop(w, "the number system.start gave back, or a pipeline's \"stopped\".", "%s needs a job number, but got %s.", who, rv_brief(job));
    return rv_background[job.as.i - 1];
}

static RV rv_system_wait(RV job_number, RV seconds, RvWhere w) {
    RvBackground *job = rv_background_job(job_number, "system.wait", w);
    if (!rv_is_number(seconds) || rv_as_double(seconds) < 0)
        rv_stop(w, "0 waits as long as it takes.", "system.wait needs 0 or more seconds, but got %s.", rv_brief(seconds));
    if (!job->ended && !rv_job_wait(job, rv_as_double(seconds))) return rv_nothing();
    return rv_background_result(job);
}

static RV rv_system_end(RV job_number, RvWhere w) {
    RvBackground *job = rv_background_job(job_number, "system.end", w);
    rv_job_check(job);
    if (!job->ended) {
        kill(-job->group, SIGTERM); /* the programs and anything they started */
        kill(-job->group, SIGCONT); /* a stopped one has to run to end */
        job->stopped = false;
        double until = rv_now() + 2;
        while (!job->ended) {
            rv_job_check(job);
            if (job->ended) break;
            if (rv_now() >= until) { /* they didn't listen */
                kill(-job->group, SIGKILL);
                until = rv_now() + 5;
            }
            rv_wait_time(0.01);
        }
    }
    return rv_background_result(job);
}

/* Let a stopped job go on. In front, it gets the terminal and we wait for
 * it, as a shell's fg does, giving back what system.pipeline would; in
 * the background, like bg, we go on at once. */
static RV rv_system_resume(RV job_number, RV front, RvWhere w) {
    RvBackground *job = rv_background_job(job_number, "system.resume", w);
    if (front.kind != RV_BOOL)
        rv_stop(w, "true to wait for it with the terminal (like fg), false to let it run in the background (like bg).",
                "system.resume needs true or false after the job, but got %s.", rv_brief(front));
    rv_job_check(job);
    if (!front.as.b) {
        if (!job->ended) {
            job->stopped = false;
            kill(-job->group, SIGCONT);
        }
        return rv_nothing();
    }
    if (job->ended) return rv_background_result(job);
    fflush(stdout);
    RvSignalsKept kept;
    rv_signals_ignore(&kept);
    bool has_terminal = rv_terminal_to(job->group);
    if (has_terminal && job->kept_modes) tcsetattr(0, TCSADRAIN, &job->modes);
    job->stopped = false;
    kill(-job->group, SIGCONT);
    rv_job_in_front(job, has_terminal);
    rv_signals_restore(&kept);
    return rv_background_result(job);
}

/* The jobs that are running or stopped, and those that ended since the
 * last look (each is listed as done once), as a shell's jobs shows. */
static RV rv_system_jobs(RvWhere w) {
    (void)w;
    RvList *list = rv_list_new(rv_background_count);
    for (int64_t i = 0; i < rv_background_count; i++) {
        RvBackground *job = rv_background[i];
        if (job->listed_done) continue;
        rv_job_check(job);
        RvDict *d = rv_dict_new(5);
        rv_dict_put(d, rv_text("job"), rv_whole(i + 1));
        rv_dict_put(d, rv_text("command"), job->command);
        rv_dict_put(d, rv_text("state"), rv_text(job->ended ? "done" : job->stopped ? "stopped" : "running"));
        if (job->ended) {
            rv_status_into(d, job->status);
            job->listed_done = true;
        } else {
            rv_dict_put(d, rv_text("code"), rv_nothing());
            rv_dict_put(d, rv_text("signal"), rv_nothing());
        }
        rv_list_push(list, rv_dict_value(d));
    }
    return rv_list_value(list);
}

#else

static RV rv_system_missing(const char *name, RvWhere w) {
    rv_stop(w, NULL, "%s doesn't work " RV_NOT_HERE " yet.", name);
    return rv_nothing();
}
static RV rv_system_folder(RvWhere w) { return rv_system_missing("system.folder", w); }
static RV rv_system_change_folder(RV path, RvWhere w) { (void)path; return rv_system_missing("system.change_folder", w); }
static RV rv_system_set_env(RV name, RV value, RvWhere w) { (void)name; (void)value; return rv_system_missing("system.set_env", w); }
static RV rv_system_ignore_interrupts(RV on, RvWhere w) { (void)on; return rv_system_missing("system.ignore_interrupts", w); }
static RV rv_system_pipeline(RV commands, RV options, RvWhere w) { (void)commands; (void)options; return rv_system_missing("system.pipeline", w); }
static RV rv_system_start(RV command, RV options, RvWhere w) { (void)command; (void)options; return rv_system_missing("system.start", w); }
static RV rv_system_wait(RV job, RV seconds, RvWhere w) { (void)job; (void)seconds; return rv_system_missing("system.wait", w); }
static void rv_jobs_drop_task(RvTask *t) { (void)t; }
static RV rv_system_end(RV job, RvWhere w) { (void)job; return rv_system_missing("system.end", w); }
static RV rv_system_resume(RV job, RV front, RvWhere w) { (void)job; (void)front; return rv_system_missing("system.resume", w); }
static RV rv_system_jobs(RvWhere w) { return rv_system_missing("system.jobs", w); }

#endif

/* ---------------------------------------------------------------- json */

/* JSON in and out. Objects are dictionaries, arrays are lists, null is
 * nothing. Whole numbers stay whole; anything with a . or an e is a
 * decimal. */

typedef struct {
    const char *s, *start, *end;
    RvWhere w;
    int depth;
} RvJsonReader;

/* Stop, saying where in the JSON text the problem is, and what's there
 * (unless `what` already says it all). */
static void rv_json_stop(RvJsonReader *r, const char *what, bool say_found) {
    int64_t line = 1, column = 1;
    for (const char *p = r->start; p < r->s; p++) {
        if (*p == '\n') { line++; column = 1; }
        else if (((unsigned char)*p & 0xC0) != 0x80) column++;
    }
    char found[32];
    if (r->s >= r->end) snprintf(found, sizeof found, "the end of the text");
    else if ((unsigned char)*r->s < 32) snprintf(found, sizeof found, "a control character");
    else snprintf(found, sizeof found, "\"%c\"", *r->s);
    if (!say_found)
        rv_stop(r->w, NULL, "json.parse: %s, at line %" PRId64 ", column %" PRId64 ".", what, line, column);
    rv_stop(r->w, NULL, "json.parse: %s, but found %s at line %" PRId64 ", column %" PRId64 ".", what, found, line, column);
}

static void rv_json_fail(RvJsonReader *r, const char *what) { rv_json_stop(r, what, true); }

static void rv_json_space(RvJsonReader *r) {
    while (r->s < r->end && (*r->s == ' ' || *r->s == '\t' || *r->s == '\n' || *r->s == '\r')) r->s++;
}

static bool rv_json_word(RvJsonReader *r, const char *word) {
    size_t n = strlen(word);
    if ((size_t)(r->end - r->s) < n || memcmp(r->s, word, n) != 0) return false;
    r->s += n;
    return true;
}

static int rv_json_hex4(RvJsonReader *r) {
    int v = 0;
    for (int i = 0; i < 4; i++) {
        if (r->s >= r->end) rv_json_fail(r, "expected 4 hex digits after \\u");
        char c = *r->s;
        int d = c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
        if (d < 0) rv_json_fail(r, "expected 4 hex digits after \\u");
        v = v * 16 + d;
        r->s++;
    }
    return v;
}

static RV rv_json_string(RvJsonReader *r) {
    r->s++; /* the opening quote */
    RvBuf b;
    rv_buf_init(&b);
    for (;;) {
        if (r->s >= r->end) { rv_buf_free(&b); rv_json_fail(r, "expected a closing quote"); }
        unsigned char c = (unsigned char)*r->s;
        if (c == '"') { r->s++; break; }
        if (c < 32) { rv_buf_free(&b); rv_json_fail(r, "text in JSON can't hold a raw control character (write it like \\n)"); }
        if (c != '\\') { rv_buf_add(&b, r->s++, 1); continue; }
        r->s++;
        if (r->s >= r->end) { rv_buf_free(&b); rv_json_fail(r, "expected a character after \\"); }
        char e = *r->s++;
        switch (e) {
        case '"': rv_buf_cstr(&b, "\""); break;
        case '\\': rv_buf_cstr(&b, "\\"); break;
        case '/': rv_buf_cstr(&b, "/"); break;
        case 'b': rv_buf_cstr(&b, "\b"); break;
        case 'f': rv_buf_cstr(&b, "\f"); break;
        case 'n': rv_buf_cstr(&b, "\n"); break;
        case 'r': rv_buf_cstr(&b, "\r"); break;
        case 't': rv_buf_cstr(&b, "\t"); break;
        case 'u': {
            uint32_t code = (uint32_t)rv_json_hex4(r);
            /* Characters past FFFF come as two halves, 😀. */
            if (code >= 0xD800 && code <= 0xDBFF && r->end - r->s >= 6 && r->s[0] == '\\' && r->s[1] == 'u') {
                r->s += 2;
                uint32_t low = (uint32_t)rv_json_hex4(r);
                if (low >= 0xDC00 && low <= 0xDFFF) code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                else { rv_utf8_put(&b, 0xFFFD); code = low; }
            }
            if (code >= 0xD800 && code <= 0xDFFF) code = 0xFFFD; /* half a pair on its own */
            rv_utf8_put(&b, code);
            break;
        }
        default: r->s--; rv_buf_free(&b); rv_json_fail(r, "expected one of \\\" \\\\ \\/ \\b \\f \\n \\r \\t \\u after \\");
        }
    }
    return rv_buf_done(&b);
}

static RV rv_json_number(RvJsonReader *r) {
    const char *from = r->s;
    bool whole = true;
    if (*r->s == '-') r->s++;
    if (r->s >= r->end || *r->s < '0' || *r->s > '9') rv_json_fail(r, "expected a digit");
    if (*r->s == '0') r->s++;
    else while (r->s < r->end && *r->s >= '0' && *r->s <= '9') r->s++;
    if (r->s < r->end && *r->s == '.') {
        whole = false;
        r->s++;
        if (r->s >= r->end || *r->s < '0' || *r->s > '9') rv_json_fail(r, "expected a digit after the .");
        while (r->s < r->end && *r->s >= '0' && *r->s <= '9') r->s++;
    }
    if (r->s < r->end && (*r->s == 'e' || *r->s == 'E')) {
        whole = false;
        r->s++;
        if (r->s < r->end && (*r->s == '+' || *r->s == '-')) r->s++;
        if (r->s >= r->end || *r->s < '0' || *r->s > '9') rv_json_fail(r, "expected a digit in the exponent");
        while (r->s < r->end && *r->s >= '0' && *r->s <= '9') r->s++;
    }
    char digits[64];
    size_t n = (size_t)(r->s - from);
    if (n >= sizeof digits) whole = false;
    char *copy = n < sizeof digits ? digits : rv_alloc_atomic(n + 1);
    memcpy(copy, from, n);
    copy[n] = 0;
    if (whole) {
        errno = 0;
        long long v = strtoll(copy, NULL, 10);
        if (errno == 0) return rv_whole(v);
    }
    double d = strtod(copy, NULL); /* too big to be whole: a decimal */
    if (strspn(copy, "-0123456789") == n && !isinf(d) && !rv_digits_kept(copy, d)) {
        r->s = from;
        rv_json_stop(r, "this number has more digits than a number can hold exactly (send it as text, in quotes)", false);
    }
    if (isinf(d)) {
        r->s = from;
        rv_json_stop(r, "this number is too big for Rove (the most is about 1.8e308)", false);
    }
    return rv_decimal(d);
}

static RV rv_json_value(RvJsonReader *r) {
    rv_json_space(r);
    if (r->s >= r->end) rv_json_fail(r, "expected a value");
    if (++r->depth > 1000) rv_json_fail(r, "this JSON is nested too deeply (more than 1000 levels)");
    RV v;
    char c = *r->s;
    if (c == '{') {
        r->s++;
        RvDict *d = rv_dict_new(4);
        rv_json_space(r);
        if (r->s < r->end && *r->s == '}') r->s++;
        else for (;;) {
            rv_json_space(r);
            if (r->s >= r->end || *r->s != '"') rv_json_fail(r, "expected a key in quotes");
            RV key = rv_json_string(r);
            rv_json_space(r);
            if (r->s >= r->end || *r->s != ':') rv_json_fail(r, "expected : after the key");
            r->s++;
            rv_dict_put(d, key, rv_json_value(r));
            rv_json_space(r);
            if (r->s < r->end && *r->s == ',') { r->s++; continue; }
            if (r->s < r->end && *r->s == '}') { r->s++; break; }
            rv_json_fail(r, "expected , or } in an object");
        }
        v = rv_dict_value(d);
    } else if (c == '[') {
        r->s++;
        RvList *l = rv_list_new(4);
        rv_json_space(r);
        if (r->s < r->end && *r->s == ']') r->s++;
        else for (;;) {
            rv_list_push(l, rv_json_value(r));
            rv_json_space(r);
            if (r->s < r->end && *r->s == ',') { r->s++; continue; }
            if (r->s < r->end && *r->s == ']') { r->s++; break; }
            rv_json_fail(r, "expected , or ] in a list");
        }
        v = rv_list_value(l);
    } else if (c == '"') v = rv_json_string(r);
    else if (c == '-' || (c >= '0' && c <= '9')) v = rv_json_number(r);
    else if (rv_json_word(r, "true")) v = rv_bool(true);
    else if (rv_json_word(r, "false")) v = rv_bool(false);
    else if (rv_json_word(r, "null")) v = rv_nothing();
    else {
        rv_json_fail(r, "expected a value (an object, list, text, number, true, false or null)");
        v = rv_nothing();
    }
    r->depth--;
    return v;
}

static RV rv_json_parse(RV text, RvWhere w) {
    if (text.kind != RV_TEXT) rv_stop(w, NULL, "json.parse needs text, but got %s.", rv_type_name(text));
    RvJsonReader r = {text.as.t->data, text.as.t->data, text.as.t->data + text.as.t->len, w, 0};
    if (text.as.t->len >= 3 && memcmp(r.s, "\xEF\xBB\xBF", 3) == 0) r.s += 3; /* the mark some Windows programs start a file with */
    RV v = rv_json_value(&r);
    rv_json_space(&r);
    if (r.s < r.end) rv_json_fail(&r, "expected the end after the value");
    return v;
}

static void rv_json_quote(RvBuf *b, const char *s, int64_t n) {
    rv_buf_cstr(b, "\"");
    for (int64_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        switch (c) {
        case '"': rv_buf_cstr(b, "\\\""); break;
        case '\\': rv_buf_cstr(b, "\\\\"); break;
        case '\n': rv_buf_cstr(b, "\\n"); break;
        case '\r': rv_buf_cstr(b, "\\r"); break;
        case '\t': rv_buf_cstr(b, "\\t"); break;
        default:
            if (c < 32 || c == 127) {
                char esc[8];
                snprintf(esc, sizeof esc, "\\u%04x", c);
                rv_buf_cstr(b, esc);
            } else {
                rv_buf_add(b, s + i, 1);
            }
        }
    }
    rv_buf_cstr(b, "\"");
}

static void rv_json_newline(RvBuf *b, int indent, int depth) {
    if (!indent) return;
    rv_buf_cstr(b, "\n");
    for (int i = 0; i < indent * depth; i++) rv_buf_cstr(b, " ");
}

/* `indent` 0 writes it all on one line. */
static void rv_json_write(RvBuf *b, RV v, int indent, int depth, RvWhere w) {
    if (depth > 1000) rv_stop(w, NULL, "json.text can't write this: it holds itself, or is nested more than 1000 levels.");
    switch (v.kind) {
    case RV_NOTHING: rv_buf_cstr(b, "null"); break;
    case RV_BOOL: rv_buf_cstr(b, v.as.b ? "true" : "false"); break;
    case RV_WHOLE:
    case RV_DECIMAL:
        if (v.kind == RV_DECIMAL && (isnan(v.as.d) || isinf(v.as.d)))
            rv_stop(w, NULL, "json.text can't write %s: JSON has no such number.", rv_brief(v));
        if (v.kind == RV_DECIMAL && v.as.d != floor(v.as.d)) {
            /* The fewest digits that read back as exactly this number, so
             * json.parse(json.text(x)) == x. */
            char digits[40];
            for (int precision = fabs(v.as.d) > 1e-290 ? 15 : 1; precision <= 17; precision++) {
                snprintf(digits, sizeof digits, "%.*g", precision, v.as.d);
                if (strtod(digits, NULL) == v.as.d) break;
            }
            rv_buf_cstr(b, digits);
        } else {
            rv_show_number(v, b);
        }
        break;
    case RV_TEXT: rv_json_quote(b, v.as.t->data, v.as.t->len); break;
    case RV_LIST:
        rv_buf_cstr(b, "[");
        for (int64_t i = 0; i < v.as.l->len; i++) {
            if (i) rv_buf_cstr(b, ",");
            rv_json_newline(b, indent, depth + 1);
            rv_json_write(b, rv_item(v.as.l, i), indent, depth + 1, w);
        }
        if (v.as.l->len) rv_json_newline(b, indent, depth);
        rv_buf_cstr(b, "]");
        break;
    case RV_DICT:
        rv_buf_cstr(b, "{");
        rv_tidy(v.as.dict);
        for (int64_t i = 0; i < v.as.dict->len; i++) {
            RV key = v.as.dict->keys[i];
            if (key.kind != RV_TEXT)
                rv_stop(w, "JSON keys are text: use text keys, like {\"1\": ...}", "json.text can't write the key %s.",
                        rv_brief(key));
            if (i) rv_buf_cstr(b, ",");
            rv_json_newline(b, indent, depth + 1);
            rv_json_quote(b, key.as.t->data, key.as.t->len);
            rv_buf_cstr(b, indent ? ": " : ":");
            rv_json_write(b, v.as.dict->values[i], indent, depth + 1, w);
        }
        if (v.as.dict->len) rv_json_newline(b, indent, depth);
        rv_buf_cstr(b, "}");
        break;
    case RV_RECORD: { /* a record is an object of its fields */
        const RvType *t = v.as.r->type;
        rv_buf_cstr(b, "{");
        for (int i = 0; i < t->nfields; i++) {
            if (i) rv_buf_cstr(b, ",");
            rv_json_newline(b, indent, depth + 1);
            rv_json_quote(b, t->fields[i], (int64_t)strlen(t->fields[i]));
            rv_buf_cstr(b, indent ? ": " : ":");
            rv_json_write(b, v.as.r->fields[i], indent, depth + 1, w);
        }
        if (t->nfields) rv_json_newline(b, indent, depth);
        rv_buf_cstr(b, "}");
        break;
    }
    default: rv_stop(w, NULL, "json.text can't write %s.", rv_type_name(v));
    }
}

static RV rv_json_text(RV v, RvWhere w) {
    RvBuf b;
    rv_buf_init(&b);
    rv_json_write(&b, v, 0, 0, w);
    return rv_buf_done(&b);
}

static RV rv_json_pretty(RV v, RvWhere w) {
    RvBuf b;
    rv_buf_init(&b);
    rv_json_write(&b, v, 2, 0, w);
    return rv_buf_done(&b);
}

/* -------------------------------------------------------------- net */

/* Talking to other programs over the network, with TCP: the plain pipe
 * that the web, databases and most other services are built on.
 *
 * A server calls net.listen, then net.accept for each program that
 * connects. A client calls net.connect. Either way, net.send and
 * net.receive move text, and net.close hangs up. Servers and connections
 * are whole numbers (the system's own numbers for them), so they print
 * and compare like any number.
 *
 * Text here is bytes: it can hold anything, pictures included. */

/* This one needs no connection, so it works everywhere. */
static RV rv_net_byte_size(RV text, RvWhere w) {
    if (text.kind != RV_TEXT) rv_stop(w, NULL, "net.byte_size needs text, but got %s.", rv_type_name(text));
    return rv_whole(text.as.t->len);
}

#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
#include <arpa/inet.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <sys/socket.h>

/* What travels over a connection. It can be any bytes, a zero too, like a
 * picture's: whoever sends it passes the length on. */
static const char *rv_net_data(RV v, const char *fn, const char *what, RvWhere w) {
    if (v.kind != RV_TEXT) rv_stop(w, NULL, "net.%s needs %s as text, but got %s.", fn, what, rv_type_name(v));
    return v.as.t->data;
}

/* A name for the system, which ends at a zero. */
static const char *rv_net_text(RV v, const char *fn, const char *what, RvWhere w) {
    rv_net_data(v, fn, what, w);
    return rv_uncut_text(v, what, w);
}

static int rv_net_handle(RV v, const char *fn, RvWhere w) {
    if (v.kind != RV_WHOLE || v.as.i < 0 || v.as.i > INT_MAX)
        rv_stop(w, NULL, "net.%s needs a server or connection (the number net.listen, net.accept or net.connect "
                         "gave back), but got %s.", fn, rv_brief(v));
    return (int)v.as.i;
}

static int rv_net_port_number(RV v, const char *fn, RvWhere w) {
    if (v.kind != RV_WHOLE || v.as.i < 0 || v.as.i > 65535)
        rv_stop(w, NULL, "net.%s needs a port, a whole number from 0 to 65535, but got %s.", fn, rv_brief(v));
    return (int)v.as.i;
}

/* Seconds to wait as milliseconds for poll(): 0 (or less) waits forever. */
static int rv_net_wait_ms(RV seconds, const char *fn, RvWhere w) {
    double d = rv_num(seconds, fn, w);
    if (d <= 0) return -1;
    return d > 2e6 ? 2000000000 : (int)(d * 1000);
}

/* ---- Serving many at once ----
 *
 * A program that calls net.ready talks with many others at once, so from
 * then on none of them may hold it up. What one of them isn't ready to
 * take yet is kept here, and goes out while the program waits for
 * something (in net.ready, net.accept or net.receive). Programs that
 * never call net.ready talk with one at a time: there, net.send simply
 * waits. */
static bool rv_net_many = false;

/* Something still to send: bytes, or the rest of a file. */
typedef struct RvUnsent {
    char *data; /* NULL for a file */
    int file;
    int64_t at, len;
    struct RvUnsent *next;
} RvUnsent;

/* A website being asked: see net.ask. */
typedef struct RvAsk RvAsk;
static void rv_ask_let_go(RvAsk *a);

/* What is known about one connection, by its number. */
typedef struct {
    RvUnsent *first, *last;
    int64_t unsent;       /* bytes in all */
    int64_t kept;         /* what they take in memory, about */
    double moved;         /* when some of it last went out */
    bool sending;         /* in rv_net_sending? */
    bool closed;          /* the program hung up: close it once all is sent */
    bool lingering;       /* a WebSocket's goodbye is out: wait for theirs */
    bool websocket;
    bool in_message;      /* part of a WebSocket message has arrived */
    bool in_text;         /* and it said it's text */
    char *in, *message;   /* what has arrived of a frame, and of a message */
    size_t in_len, in_room, message_len;
    char peer[INET6_ADDRSTRLEN]; /* who it is, once net.peer was asked */
    pid_t program;        /* from net.run: the program at the other end */
    int64_t task;         /* the number of the task that opened it, or 0 */
    int errors;           /* the file its errors go to */
    RvAsk *ask;           /* from net.ask: the website at the other end */
} RvLine;

static RvLine *rv_net_lines = NULL;
static int rv_net_lines_size = 0;
/* The connections with something still to send. */
static int *rv_net_sending = NULL;
static int rv_net_sending_len = 0, rv_net_sending_room = 0;

/* More than this kept in memory, and the other side isn't reading: hang
 * up. A WebSocket carries small messages, and there can be many. */
#define RV_NET_MOST_UNSENT ((int64_t)64 << 20)
#define RV_NET_MOST_UNSENT_MESSAGES ((int64_t)16 << 20)
/* What a file counts for: its bytes stay on the disk, but it's kept open. */
#define RV_NET_FILE_COUNTS ((int64_t)1 << 20)
/* Taking nothing for this many seconds means the same. */
#define RV_NET_STALLED 30.0
/* Closed connections that are still sending, at most. */
#define RV_NET_MOST_CLOSED 200
/* A connection sends at most this much before the next one's turn. */
#define RV_NET_TURN ((int64_t)256 << 10)

#ifdef MSG_NOSIGNAL
#define RV_NET_FLAGS MSG_NOSIGNAL /* a closed connection is an answer, not a crash */
#else
#define RV_NET_FLAGS 0
#endif

/* Send what fits now, and never wait for the rest. macOS minds
 * MSG_DONTWAIT when it receives but not when it sends, so there the
 * connection itself is told not to wait, for as long as this takes. */
static ssize_t rv_net_send_now(int fd, const char *data, size_t n) {
#ifdef __APPLE__
    int was = fcntl(fd, F_GETFL);
    if (was < 0) return -1;
    if (!(was & O_NONBLOCK)) fcntl(fd, F_SETFL, was | O_NONBLOCK);
    ssize_t sent = send(fd, data, n, RV_NET_FLAGS);
    int why = errno;
    if (!(was & O_NONBLOCK)) fcntl(fd, F_SETFL, was);
    errno = why;
    return sent;
#else
    return send(fd, data, n, RV_NET_FLAGS | MSG_DONTWAIT);
#endif
}

static double rv_net_now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
}

static RvLine *rv_net_line(int fd) {
    if (fd >= rv_net_lines_size) {
        int size = rv_net_lines_size ? rv_net_lines_size : 64;
        while (size <= fd) size *= 2;
        RvLine *bigger = realloc(rv_net_lines, (size_t)size * sizeof *bigger);
        if (!bigger) rv_out_of_memory();
        memset(bigger + rv_net_lines_size, 0, (size_t)(size - rv_net_lines_size) * sizeof *bigger);
        rv_net_lines = bigger;
        rv_net_lines_size = size;
    }
    return &rv_net_lines[fd];
}

/* Has the program closed this one, though it is still sending? */
static bool rv_net_closed(int fd) { return fd < rv_net_lines_size && rv_net_lines[fd].closed; }

static void rv_net_drop_first(RvLine *l) {
    RvUnsent *u = l->first;
    l->first = u->next;
    if (!l->first) l->last = NULL;
    l->unsent -= u->len - u->at;
    l->kept -= u->data ? u->len : RV_NET_FILE_COUNTS;
    if (!u->data) close(u->file);
    free(u->data);
    free(u);
}

/* Forget all about a connection. */
static void rv_net_forget(int fd) {
    if (fd >= rv_net_lines_size) return;
    RvLine *l = &rv_net_lines[fd];
    while (l->first) rv_net_drop_first(l);
    if (l->sending)
        for (int i = 0; i < rv_net_sending_len; i++)
            if (rv_net_sending[i] == fd) { rv_net_sending[i] = rv_net_sending[--rv_net_sending_len]; break; }
    free(l->in);
    free(l->message);
    if (l->ask) rv_ask_let_go(l->ask);
    if (l->program) { /* hung up on: nobody will hear what it says, so end it */
        close(l->errors);
        kill(-l->program, SIGKILL);
        while (waitpid(l->program, NULL, 0) < 0 && errno == EINTR) {}
    }
    memset(l, 0, sizeof *l);
}

/* A task that is cancelled can't close what it opened, so it's kept in mind
 * whose this is. */
static void rv_net_opened(int fd) {
    if (rv_runner->task) rv_net_line(fd)->task = rv_runner->task->number;
    else if (fd < rv_net_lines_size) rv_net_lines[fd].task = 0;
}

static void rv_net_drop_task(int64_t number) {
    for (int fd = 0; fd < rv_net_lines_size; fd++)
        if (rv_net_lines[fd].task == number) {
            rv_net_forget(fd);
            close(fd);
        }
}

/* Stop sending to a connection that takes nothing. If the program still
 * has it open, it finds out as with any hang-up: receive gives "". */
static void rv_net_give_up(int fd) {
    bool closed = rv_net_lines[fd].closed;
    if (closed) {
        rv_net_forget(fd);
        close(fd);
        return;
    }
    RvLine *l = &rv_net_lines[fd];
    while (l->first) rv_net_drop_first(l);
    shutdown(fd, SHUT_RDWR);
}

/* Send what a connection will take now. False if it's gone. */
static bool rv_net_send_some(int fd) {
    RvLine *l = &rv_net_lines[fd];
    int64_t turn = RV_NET_TURN;
    static char chunk[1 << 16];
    while (l->first && turn > 0) {
        RvUnsent *u = l->first;
        const char *data = u->data ? u->data + u->at : chunk;
        int64_t n = u->len - u->at;
        if (!u->data && n > 0) {
            if (n > (int64_t)sizeof chunk) n = sizeof chunk;
            n = pread(u->file, chunk, (size_t)n, (off_t)u->at);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) return false; /* the file got shorter: don't pretend it's all there */
        }
        if (n > turn) n = turn;
        ssize_t sent = n ? rv_net_send_now(fd, data, (size_t)n) : 0;
        if (sent < 0) {
            if (errno == EINTR) continue;
            return errno == EAGAIN || errno == EWOULDBLOCK || errno == ENOBUFS;
        }
        u->at += sent;
        l->unsent -= sent;
        turn -= sent;
        if (sent) l->moved = rv_net_now();
        if (u->at == u->len) rv_net_drop_first(l);
    }
    return true;
}

/* A connection's turn: send some, and finish with it if that was all. */
static void rv_net_take_turn(int fd, short events) {
    RvLine *l = &rv_net_lines[fd];
    double quiet = rv_net_now() - l->moved;
    if (l->lingering) {
        char sink[4096];
        ssize_t got = events ? recv(fd, sink, sizeof sink, MSG_DONTWAIT) : 1;
        bool again = got < 0 && (errno == EINTR || errno == EAGAIN || errno == EWOULDBLOCK);
        if ((got <= 0 && !again) || quiet > 1) { rv_net_forget(fd); close(fd); }
        return;
    }
    if (events && !rv_net_send_some(fd)) { rv_net_give_up(fd); return; }
    if (l->first) {
        if (quiet > RV_NET_STALLED && rv_net_now() - l->moved > RV_NET_STALLED) rv_net_give_up(fd);
    } else if (!l->closed) {
        l->sending = false; /* the caller takes it off the list */
    } else if (l->websocket) {
        shutdown(fd, SHUT_WR);
        l->lingering = true;
        l->moved = rv_net_now();
    } else {
        rv_net_forget(fd);
        close(fd);
    }
}

/* poll(), but meanwhile everything still to be sent goes out. */
static int rv_net_poll(struct pollfd *watch, int n, int ms) {
    int got;
    if (!rv_net_sending_len) {
        double end = ms > 0 ? rv_net_now() + ms / 1000.0 : 0;
        while ((got = rv_wait_poll(watch, (nfds_t)n, ms)) < 0 && errno == EINTR)
            if (ms > 0) {
                double left = end - rv_net_now();
                ms = left > 0 ? (int)(left * 1000) + 1 : 0;
            }
        return got;
    }
    double end = rv_net_now() + ms / 1000.0;
    for (;;) {
        int extra = rv_net_sending_len;
        struct pollfd *all = malloc((size_t)(n + extra + 1) * sizeof *all);
        if (!all) rv_out_of_memory();
        if (n) memcpy(all, watch, (size_t)n * sizeof *all);
        for (int i = 0; i < extra; i++) {
            int fd = rv_net_sending[i];
            all[n + i] = (struct pollfd){fd, rv_net_lines[fd].lingering ? POLLIN : POLLOUT, 0};
        }
        double left = ms < 0 ? 1e9 : (end - rv_net_now()) * 1000;
        if (extra && left > 1000) left = 1000; /* to notice who has stalled */
        got = rv_wait_poll(all, (nfds_t)(n + extra), left <= 0 ? 0 : left > 2e9 ? 2000000000 : (int)left + 1);
        int ready = 0;
        if (got >= 0) {
            for (int i = 0; i < n; i++) {
                watch[i].revents = all[i].revents;
                if (watch[i].revents) ready++;
            }
            for (int i = 0; i < extra; i++) /* another task may have closed it meanwhile */
                if (rv_net_lines[all[n + i].fd].sending) rv_net_take_turn(all[n + i].fd, all[n + i].revents);
            int kept = 0;
            for (int i = 0; i < rv_net_sending_len; i++)
                if (rv_net_lines[rv_net_sending[i]].sending) rv_net_sending[kept++] = rv_net_sending[i];
            rv_net_sending_len = kept;
        }
        int why = errno;
        free(all);
        errno = why;
        if (got < 0 && errno != EINTR) return got;
        if (ready || (ms >= 0 && rv_net_now() >= end)) return ready;
    }
}

/* A program that ends first sends what is left, to those still taking it. */
static void rv_net_finish(void) {
    rv_program_over = true;
    double end = rv_net_now() + 5;
    int64_t before = -1;
    while (rv_net_sending_len) {
        int64_t left = 0;
        for (int i = 0; i < rv_net_sending_len; i++) left += rv_net_lines[rv_net_sending[i]].unsent;
        if (left == 0) return;
        if (left != before) end = rv_net_now() + 5;
        else if (rv_net_now() > end) return;
        before = left;
        rv_net_poll(NULL, 0, 100);
    }
}

/* Keep something to send later. The data (or file) belongs to the queue. */
static void rv_net_keep_unsent(int fd, char *data, int file, int64_t at, int64_t len) {
    RvLine *l = rv_net_line(fd);
    RvUnsent *u = malloc(sizeof *u);
    if (!u) rv_out_of_memory();
    *u = (RvUnsent){data, file, at, len, NULL};
    if (l->last) l->last->next = u;
    else { l->first = u; l->moved = rv_net_now(); }
    l->last = u;
    l->unsent += len - at;
    l->kept += data ? len : RV_NET_FILE_COUNTS;
    if (l->sending) return;
    l->sending = true;
    if (rv_net_sending_len == rv_net_sending_room) {
        rv_net_sending_room = rv_net_sending_room ? rv_net_sending_room * 2 : 64;
        rv_net_sending = realloc(rv_net_sending, (size_t)rv_net_sending_room * sizeof *rv_net_sending);
        if (!rv_net_sending) rv_out_of_memory();
    }
    rv_net_sending[rv_net_sending_len++] = fd;
}

/* Is there room to keep more for this connection? If not, hang up. */
static bool rv_net_has_room(int fd) {
    if (fd >= rv_net_lines_size) return true;
    int64_t most = rv_net_lines[fd].websocket ? RV_NET_MOST_UNSENT_MESSAGES : RV_NET_MOST_UNSENT;
    if (rv_net_lines[fd].kept <= most) return true;
    rv_net_give_up(fd);
    return false;
}

/* Send all of some bytes. False if the other side has hung up. */
static bool rv_net_send_all(int fd, const char *data, size_t left) {
    if (rv_net_closed(fd)) { errno = EBADF; return false; }
    if (rv_net_many && !rv_net_has_room(fd)) return false;
    bool behind = fd < rv_net_lines_size && rv_net_lines[fd].first;
    while (left > 0) {
        ssize_t sent = behind ? -1
                       : rv_net_many || rv_tasks_alive ? rv_net_send_now(fd, data, left)
                       : send(fd, data, left, RV_NET_FLAGS);
        if (sent < 0) {
            if (!behind && errno == EINTR) continue;
            if (!behind && !rv_net_many && rv_tasks_alive && (errno == EAGAIN || errno == EWOULDBLOCK)) {
                /* The one who reads this may be a task: let it. */
                struct pollfd p = {fd, POLLOUT, 0};
                rv_wait_poll(&p, 1, 1000);
                continue;
            }
            if (!behind && !(rv_net_many && (errno == EAGAIN || errno == EWOULDBLOCK))) return false;
            char *copy = malloc(left);
            if (!copy) rv_out_of_memory();
            memcpy(copy, data, left);
            rv_net_keep_unsent(fd, copy, -1, 0, (int64_t)left);
            return true;
        }
        data += sent;
        left -= (size_t)sent;
    }
    return true;
}

/* Wait until there's something to read. False if the time ran out. */
static bool rv_net_wait_for(int fd, int ms) {
    struct pollfd p = {fd, POLLIN, 0};
    fflush(stdout); /* show what was printed before waiting */
    return rv_net_poll(&p, 1, ms) != 0;
}

/* Let a server have more connections open than the 1,024 (or 256) many
 * systems start a program with. */
static void rv_net_allow_many(void) {
    struct rlimit most;
    if (getrlimit(RLIMIT_NOFILE, &most) != 0) return;
    rlim_t want = 10240;
    if (most.rlim_max != RLIM_INFINITY && most.rlim_max < want) want = most.rlim_max;
    if (most.rlim_cur == RLIM_INFINITY || most.rlim_cur >= want) return;
    most.rlim_cur = want;
    setrlimit(RLIMIT_NOFILE, &most);
}

/* Look up a name like "example.com" or "127.0.0.1". The caller frees it. */
static struct addrinfo *rv_net_lookup(const char *host, int port, bool for_server, const char *fn, RvWhere w) {
    struct addrinfo hints, *found = NULL;
    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    if (for_server) hints.ai_flags = AI_PASSIVE;
    char service[16];
    snprintf(service, sizeof service, "%d", port);
    RvRunner *me = rv_runner;
    bool went = rv_turn_away();
    int failed = getaddrinfo(*host ? host : NULL, service, &hints, &found);
    rv_turn_back(went, me);
    if (failed)
        rv_stop(w, "check the spelling, and that this computer is online.", "net.%s couldn't find \"%s\": %s.", fn,
                host, gai_strerror(failed));
    return found;
}

/* Start a server: wait for connections on a port. host "localhost" lets
 * only this computer connect; "" lets any computer connect. Port 0 picks
 * a free port (net.port says which). Gives back the server. */
static RV rv_net_listen(RV host, RV port, RvWhere w) {
    rv_only_for_real("net.listen", w);
    const char *h = rv_net_text(host, "listen", "the host", w);
    int p = rv_net_port_number(port, "listen", w);
    struct addrinfo *found = rv_net_lookup(h, p, true, "listen", w), *a;
    int fd = -1, err = 0;
    for (a = found; a; a = a->ai_next) {
        fd = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (fd < 0) { err = errno; continue; }
        int yes = 1; /* a restarted server can use its port again at once */
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
        if (bind(fd, a->ai_addr, a->ai_addrlen) == 0 && listen(fd, 128) == 0) break;
        err = errno;
        close(fd);
        fd = -1;
    }
    freeaddrinfo(found);
    if (fd < 0) {
        if (err == EADDRINUSE)
            rv_stop(w, "stop the other program using it, or pick another port.",
                    "net.listen couldn't use port %d: another program is already using it.", p);
        if (err == EACCES)
            rv_stop(w, "use a port from 1024 up, like 8000.",
                    "net.listen couldn't use port %d: ports below 1024 need the computer's administrator.", p);
        rv_stop(w, NULL, "net.listen couldn't start on port %d: %s.", p, strerror(err));
    }
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    rv_net_allow_many();
    return rv_whole(fd);
}

/* Wait for the next connection to a server, and give it back. seconds is
 * how long to wait (0 waits as long as it takes): nothing if it passes. */
static RV rv_net_accept(RV server, RV seconds, RvWhere w) {
    int fd = rv_net_handle(server, "accept", w);
    int ms = rv_net_wait_ms(seconds, "accept", w);
    for (;;) {
        if (!rv_net_wait_for(fd, ms)) return rv_nothing();
        int conn = accept(fd, NULL, NULL);
        if (conn >= 0) {
            if (conn < rv_net_lines_size) rv_net_lines[conn].peer[0] = 0;
            rv_net_opened(conn);
            fcntl(conn, F_SETFD, FD_CLOEXEC);
            int yes = 1; /* send small replies at once */
            setsockopt(conn, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof yes);
#ifdef SO_NOSIGPIPE
            setsockopt(conn, SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof yes);
#endif
            return rv_whole(conn);
        }
        /* The other side gave up before we answered: wait for the next. */
        if (errno == EINTR || errno == ECONNABORTED || errno == EAGAIN) continue;
        if (errno == EBADF || errno == EINVAL || errno == ENOTSOCK)
            rv_stop(w, NULL, "net.accept needs a server from net.listen, but %d isn't one (or it was closed).", fd);
        if (errno == EMFILE || errno == ENFILE) { /* too many open: give the others time to finish */
            rv_wait_time(0.01);
            /* Only the program can close the ones it has open. */
            if (rv_net_many) return rv_nothing();
            continue;
        }
        rv_stop(w, NULL, "net.accept failed: %s.", strerror(errno));
    }
}

/* Connect to a server, like "example.com" on port 80. Gives back the
 * connection. Stops if it can't connect within seconds (0: the system's
 * own limit). */
static RV rv_net_connect(RV host, RV port, RV seconds, RvWhere w) {
    rv_only_for_real("net.connect", w);
    const char *h = rv_net_text(host, "connect", "the host", w);
    int p = rv_net_port_number(port, "connect", w);
    int ms = rv_net_wait_ms(seconds, "connect", w);
    struct addrinfo *found = rv_net_lookup(h, p, false, "connect", w), *a;
    int fd = -1, err = 0;
    for (a = found; a; a = a->ai_next) {
        fd = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (fd < 0) { err = errno; continue; }
        rv_net_opened(fd);
        /* Connect without blocking, so the wait can have a time limit. */
        int flags = fcntl(fd, F_GETFL);
        fcntl(fd, F_SETFL, flags | O_NONBLOCK);
        int done = connect(fd, a->ai_addr, a->ai_addrlen);
        if (done != 0 && errno == EINPROGRESS) {
            struct pollfd pf = {fd, POLLOUT, 0};
            int got;
            while ((got = rv_wait_poll(&pf, 1, ms)) < 0 && errno == EINTR) {}
            socklen_t len = sizeof err;
            if (got == 0) err = ETIMEDOUT;
            else getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len);
            done = err ? -1 : 0;
        } else if (done != 0) {
            err = errno;
        }
        if (done == 0) {
            fcntl(fd, F_SETFL, flags);
            fcntl(fd, F_SETFD, FD_CLOEXEC);
            int yes = 1;
            setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof yes);
#ifdef SO_NOSIGPIPE
            setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof yes);
#endif
            break;
        }
        if (fd < rv_net_lines_size) rv_net_lines[fd].task = 0;
        close(fd);
        fd = -1;
    }
    freeaddrinfo(found);
    if (fd < 0) {
        if (err == ECONNREFUSED)
            rv_stop(w, "check the port, and that the server is running.",
                    "net.connect couldn't connect to %s port %d: nothing is listening there.", h, p);
        if (err == ETIMEDOUT)
            rv_stop(w, NULL, "net.connect couldn't connect to %s port %d: it didn't answer in time.", h, p);
        rv_stop(w, NULL, "net.connect couldn't connect to %s port %d: %s.", h, p, strerror(err));
    }
    return rv_whole(fd);
}

/* Send text. Gives back true, or false if the other side has hung up
 * (which is normal: a browser can close a page at any time). */
static RV rv_net_send(RV conn, RV text, RvWhere w) {
    int fd = rv_net_handle(conn, "send", w);
    const char *data = rv_net_data(text, "send", "what to send", w);
    if (text.as.t->len == 0) return rv_bool(true);
    errno = 0;
    if (rv_net_send_all(fd, data, (size_t)text.as.t->len)) return rv_bool(true);
    if (errno == EBADF || errno == ENOTSOCK)
        rv_stop(w, NULL, "net.send needs an open connection, but %d isn't one (or it was closed).", fd);
    return rv_bool(false);
}

/* Send everything in a file, straight from the disk: pictures and other
 * files that aren't text go through untouched. Gives back true, or false
 * if the other side has hung up. Stops if the file can't be read. */
static RV rv_net_send_file(RV conn, RV path, RvWhere w) {
    int fd = rv_net_handle(conn, "send_file", w);
    const char *p = rv_net_text(path, "send_file", "the file's path", w);
    FILE *f = fopen(p, "rb");
    if (!f) rv_stop(w, NULL, "net.send_file couldn't read \"%s\": %s.", p, rv_file_why(errno));
    struct stat about;
    if (rv_net_many && !rv_net_closed(fd) && fstat(fileno(f), &about) == 0 && S_ISREG(about.st_mode) &&
        about.st_size > (1 << 16)) {
        /* A big file goes out piece by piece, so the others get their turn. */
        int file = rv_net_has_room(fd) ? fcntl(fileno(f), F_DUPFD_CLOEXEC, 0) : -1;
        fclose(f);
        if (file < 0) return rv_bool(false);
        rv_net_keep_unsent(fd, NULL, file, 0, (int64_t)about.st_size);
        if (rv_net_send_some(fd)) return rv_bool(true);
        rv_net_give_up(fd);
        return rv_bool(false);
    }
    char chunk[1 << 16];
    size_t got;
    bool sent_all = true;
    while (sent_all && (got = fread(chunk, 1, sizeof chunk, f)) > 0) sent_all = rv_net_send_all(fd, chunk, got);
    fclose(f);
    return rv_bool(sent_all);
}

/* Receive whatever has arrived, waiting up to seconds for something
 * (0 waits as long as it takes). Gives back the text, "" when the other
 * side has hung up, or nothing if the time passed. It may be only part
 * of a message: keep receiving until you have it all. */
static RV rv_net_receive(RV conn, RV seconds, RvWhere w) {
    int fd = rv_net_handle(conn, "receive", w);
    int ms = rv_net_wait_ms(seconds, "receive", w);
    if (rv_net_closed(fd))
        rv_stop(w, NULL, "net.receive needs an open connection, but %d isn't one (or it was closed).", fd);
    char chunk[1 << 16];
    ssize_t got;
    /* Often it's here already, as after net.ready: then there's no need to
     * ask the system whether to wait first. */
    if (!rv_net_sending_len && (got = recv(fd, chunk, sizeof chunk, MSG_DONTWAIT)) >= 0) return rv_text_n(chunk, (int64_t)got);
    if (!rv_net_wait_for(fd, ms)) return rv_nothing();
    while ((got = recv(fd, chunk, sizeof chunk, 0)) < 0 && errno == EINTR) {}
    if (got < 0) {
        if (errno == EBADF || errno == ENOTSOCK)
            rv_stop(w, NULL, "net.receive needs an open connection, but %d isn't one (or it was closed).", fd);
        return rv_text(""); /* reset by the other side: the same as hanging up */
    }
    return rv_text_n(chunk, (int64_t)got);
}

/* A file that is gone once it's closed, for a program's input or errors. */
static int rv_net_scratch(const RvText *holds) {
    char path[] = "/tmp/rove-run-XXXXXX";
    int fd = mkstemp(path);
    if (fd < 0) return -1;
    unlink(path);
    fcntl(fd, F_SETFD, FD_CLOEXEC);
    int64_t at = 0;
    while (holds && at < holds->len) {
        ssize_t n = write(fd, holds->data + at, (size_t)(holds->len - at));
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) { close(fd); return -1; }
        at += n;
    }
    lseek(fd, 0, SEEK_SET);
    return fd;
}

/* Start a program and give back a connection to it: what it prints comes
 * from net.receive, and net.ready watches it with the rest, so a server
 * can wait for a slow program without keeping anyone waiting. What
 * net.send sends is typed into it, unless the "input" option says all it
 * gets. net.outcome tells how it ended; net.close stops it. */
static RV rv_net_run(RV command, RV options, RvWhere w) {
    rv_only_for_real("net.run", w);
    RvJob job;
    rv_job_setup(&job, command, options, w);
    if (job.limit > 0 || job.memory || job.keep_input_open || job.terminal || job.passthrough)
        rv_stop(w, "it takes \"input\", \"folder\" and \"env\". For a time limit, use net.close once it has had long enough.",
                "net.run has fewer options than system.run.");
    bool has_input = options.kind == RV_DICT && rv_option(rv_tidy(options.as.dict), "input").kind != RV_UNSET;
    int ends[2], errors = rv_net_scratch(NULL), in = has_input ? rv_net_scratch(job.input.as.t) : -1;
    if (errors < 0 || (has_input && in < 0) || socketpair(AF_UNIX, SOCK_STREAM, 0, ends) != 0)
        rv_stop(w, NULL, "net.run couldn't start \"%s\": %s.", job.words[0], strerror(errno));
    fcntl(ends[0], F_SETFD, FD_CLOEXEC);
    fcntl(ends[1], F_SETFD, FD_CLOEXEC);
#ifdef SO_NOSIGPIPE
    int yes = 1;
    setsockopt(ends[0], SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof yes);
#endif
    RvWiring wiring;
    memset(&wiring, 0, sizeof wiring);
    wiring.folder = job.folder;
    wiring.env = job.env;
    char why[1024];
    pid_t pid = rv_launch(job.words, has_input ? in : ends[1], ends[1], errors, 0, &wiring, why, sizeof why);
    close(ends[1]);
    if (in >= 0) close(in);
    if (pid < 0) {
        close(ends[0]);
        close(errors);
        rv_stop(w, NULL, "%s.", why);
    }
    RvLine *l = rv_net_line(ends[0]);
    l->peer[0] = 0;
    l->program = pid;
    rv_net_opened(ends[0]);
    l->errors = errors;
    return rv_whole(ends[0]);
}

/* ---- Asking websites, with libcurl ----
 *
 * https needs encryption, which this file leaves to curl. Starting the
 * curl program for each request takes several milliseconds of processor
 * time, so where libcurl (which the program is made from) is on the
 * computer, it's loaded the first time it's needed, and one thread runs
 * all the requests. What a server says goes through a socket pair, so to
 * the rest of Rove an answer is a connection like any other. Without
 * libcurl, net.ask gives back nothing, and http starts the program.
 *
 * libcurl's names and numbers are written out here, so that building a
 * program doesn't need its header files. They never change. */

#ifdef __linux__
/* In a library of its own before glibc 2.34: then this is NULL. */
extern void *dlopen(const char *, int) __attribute__((weak));
extern void *dlsym(void *, const char *) __attribute__((weak));
#define RV_HAS_DLOPEN (dlopen != NULL && dlsym != NULL)
#else
extern void *dlopen(const char *, int);
extern void *dlsym(void *, const char *);
#define RV_HAS_DLOPEN true
#endif

struct RvAsk {
    void *easy;
    void *lines; /* its headers, a curl_slist */
    char *body;
    int out;     /* our end of the socket pair */
    char *held;  /* what the program hasn't had room for yet */
    size_t held_len, held_at;
    bool paused, over; /* over: curl has finished */
    bool dropped; /* the program hung up (under the lock) */
    bool unwanted; /* and the thread knows */
    int code;
    char why[256];
    int users;   /* the thread and the program: the last one frees it */
    struct RvAsk *next;
};

typedef struct { int fd; short events, revents; } RvCurlWatch;
typedef struct { int msg; void *easy; union { void *whatever; int result; } data; } RvCurlSaid;

typedef struct {
    bool tried, works, quit;
    pthread_t thread;
    pthread_mutex_t lock;
    int wake[2];
    RvAsk *fresh; /* waiting for the thread to take them */
    void *multi;
    int (*global_init)(long);
    void *(*easy_init)(void);
    int (*easy_setopt)(void *, int, ...);
    int (*easy_getinfo)(void *, int, ...);
    int (*easy_pause)(void *, int);
    void (*easy_cleanup)(void *);
    const char *(*easy_strerror)(int);
    void *(*slist_append)(void *, const char *);
    void (*slist_free_all)(void *);
    void *(*multi_init)(void);
    int (*multi_add)(void *, void *);
    int (*multi_remove)(void *, void *);
    int (*multi_perform)(void *, int *);
    int (*multi_wait)(void *, RvCurlWatch *, unsigned, int, int *);
    RvCurlSaid *(*multi_info_read)(void *, int *);
} RvCurl;
static RvCurl rv_curl = {.lock = PTHREAD_MUTEX_INITIALIZER};

static void rv_curl_wake(void) {
    while (write(rv_curl.wake[1], "", 1) < 0 && errno == EINTR) {}
}

/* The thread is done with one (it), or the program is. */
static void rv_ask_done_with(RvAsk *a, bool program) {
    pthread_mutex_lock(&rv_curl.lock);
    int left = --a->users;
    if (program) a->dropped = true;
    pthread_mutex_unlock(&rv_curl.lock);
    if (left && program) rv_curl_wake();
    if (left) return;
    free(a->body);
    free(a->held);
    free(a);
}

static void rv_ask_let_go(RvAsk *a) { rv_ask_done_with(a, true); }

/* Give the program what was held back. False once it has hung up. */
static bool rv_ask_hand_over(RvAsk *a) {
    while (a->held_at < a->held_len) {
        ssize_t n = send(a->out, a->held + a->held_at, a->held_len - a->held_at, RV_NET_FLAGS);
        if (n > 0) a->held_at += (size_t)n;
        else if (n < 0 && errno == EINTR) continue;
        else return n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK);
    }
    a->held_at = a->held_len = 0;
    return true;
}

/* curl calls this with each piece of an answer. */
static size_t rv_ask_heard(char *data, size_t size, size_t count, void *whose) {
    RvAsk *a = whose;
    size_t len = size * count;
    if (a->held_len) { a->paused = true; return 0x10000001; /* CURL_WRITEFUNC_PAUSE */ }
    size_t at = 0;
    while (at < len) {
        ssize_t n = send(a->out, data + at, len - at, RV_NET_FLAGS);
        if (n > 0) { at += (size_t)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) break;
        return 0; /* the program hung up: stop */
    }
    if (at < len) {
        char *held = realloc(a->held, len - at);
        if (!held) return 0;
        memcpy(held, data + at, len - at);
        a->held = held;
        a->held_len = len - at;
        a->held_at = 0;
    }
    return len;
}

/* curl has no more to say about this one, or nobody wants to hear it. */
static void rv_ask_stop(RvAsk *a) {
    if (!a->easy) return;
    rv_curl.multi_remove(rv_curl.multi, a->easy);
    rv_curl.easy_cleanup(a->easy);
    rv_curl.slist_free_all(a->lines);
    a->easy = a->lines = NULL;
    a->over = true;
}

static void *rv_ask_thread(void *unused) {
    (void)unused;
    RvAsk *all = NULL;
    RvCurlWatch *watch = NULL;
    int room = 0;
    double last = 0;
    bool busy = false;
    while (true) {
        /* With many answers coming at once, what arrives within the same
         * two milliseconds is handled together. */
        double since = rv_net_now() - last;
        if (busy && since < 0.002) usleep((useconds_t)((0.002 - since) * 1e6));
        last = rv_net_now();
        pthread_mutex_lock(&rv_curl.lock);
        for (RvAsk *a = all; a; a = a->next)
            if (a->dropped) a->unwanted = true;
        bool quit = rv_curl.quit;
        RvAsk *fresh = rv_curl.fresh;
        rv_curl.fresh = NULL;
        pthread_mutex_unlock(&rv_curl.lock);
        if (quit) break;
        while (fresh) {
            RvAsk *a = fresh;
            fresh = a->next;
            a->next = all;
            all = a;
            rv_curl.multi_add(rv_curl.multi, a->easy);
        }
        int running = 0, left = 0;
        rv_curl.multi_perform(rv_curl.multi, &running);
        RvCurlSaid *said;
        while ((said = rv_curl.multi_info_read(rv_curl.multi, &left))) {
            if (said->msg != 1 /* CURLMSG_DONE */) continue;
            int result = said->data.result; /* said is gone once it's removed */
            RvAsk *a = all;
            while (a && a->easy != said->easy) a = a->next;
            if (!a) continue;
            if (result && !a->why[0]) snprintf(a->why, sizeof a->why, "%s", rv_curl.easy_strerror(result));
            a->code = result;
            rv_ask_stop(a);
        }
        int n = 0;
        for (RvAsk **p = &all; *p;) {
            RvAsk *a = *p;
            bool there = !a->unwanted && rv_ask_hand_over(a);
            if (!there) rv_ask_stop(a);
            if (there && a->paused && !a->held_len) {
                a->paused = false;
                if (a->easy) rv_curl.easy_pause(a->easy, 0);
            }
            if (a->over && (!there || !a->held_len)) {
                *p = a->next;
                close(a->out); /* the program now gets "", and asks how it went */
                rv_ask_done_with(a, false);
                continue;
            }
            p = &a->next;
            n++;
        }
        if (n + 1 > room) {
            RvCurlWatch *more = realloc(watch, (size_t)(n + 1) * 2 * sizeof *watch);
            if (!more) rv_out_of_memory();
            watch = more;
            room = (n + 1) * 2;
        }
        watch[0] = (RvCurlWatch){rv_curl.wake[0], 1 /* CURL_WAIT_POLLIN */, 0};
        n = 1;
        busy = running >= 8;
        for (RvAsk *a = all; a; a = a->next)
            if (a->held_len) watch[n++] = (RvCurlWatch){a->out, 4 /* CURL_WAIT_POLLOUT */, 0};
        int ready;
        rv_curl.multi_wait(rv_curl.multi, watch, (unsigned)n, all ? 1000 : 60000, &ready);
        char bits[64];
        if (watch[0].revents)
            while (read(rv_curl.wake[0], bits, sizeof bits) > 0) {}
    }
    free(watch);
    return NULL;
}

/* The thread has to be done before the libraries it uses clean up. */
static void rv_curl_end(void) {
    pthread_mutex_lock(&rv_curl.lock);
    rv_curl.quit = true;
    pthread_mutex_unlock(&rv_curl.lock);
    rv_curl_wake();
    pthread_join(rv_curl.thread, NULL);
}

static bool rv_curl_load(void) {
    if (!RV_HAS_DLOPEN) return false;
    static const char *names[] = {
#ifdef __APPLE__
        "/usr/lib/libcurl.4.dylib", "libcurl.4.dylib",
#else
        "libcurl.so.4", "libcurl-gnutls.so.4", "libcurl.so",
#endif
    };
    void *library = NULL;
    for (size_t i = 0; !library && i < sizeof names / sizeof *names; i++) library = dlopen(names[i], 2 /* RTLD_NOW */);
    if (!library) return false;
    struct { void *where; const char *name; } wanted[] = {
        {&rv_curl.global_init, "curl_global_init"}, {&rv_curl.easy_init, "curl_easy_init"},
        {&rv_curl.easy_setopt, "curl_easy_setopt"}, {&rv_curl.easy_getinfo, "curl_easy_getinfo"},
        {&rv_curl.easy_pause, "curl_easy_pause"}, {&rv_curl.easy_cleanup, "curl_easy_cleanup"},
        {&rv_curl.easy_strerror, "curl_easy_strerror"}, {&rv_curl.slist_append, "curl_slist_append"},
        {&rv_curl.slist_free_all, "curl_slist_free_all"}, {&rv_curl.multi_init, "curl_multi_init"},
        {&rv_curl.multi_add, "curl_multi_add_handle"}, {&rv_curl.multi_remove, "curl_multi_remove_handle"},
        {&rv_curl.multi_perform, "curl_multi_perform"}, {&rv_curl.multi_wait, "curl_multi_wait"},
        {&rv_curl.multi_info_read, "curl_multi_info_read"},
    };
    for (size_t i = 0; i < sizeof wanted / sizeof *wanted; i++) {
        void *found = dlsym(library, wanted[i].name);
        if (!found) return false;
        memcpy(wanted[i].where, &found, sizeof found);
    }
    if (rv_curl.global_init(3 /* CURL_GLOBAL_ALL */) != 0) return false;
    if (!(rv_curl.multi = rv_curl.multi_init()) || pipe(rv_curl.wake) != 0) return false;
    for (int i = 0; i < 2; i++) {
        fcntl(rv_curl.wake[i], F_SETFD, FD_CLOEXEC);
        fcntl(rv_curl.wake[i], F_SETFL, O_NONBLOCK);
    }
    sigset_t every, before; /* signals are for the program's own thread */
    sigfillset(&every);
    pthread_sigmask(SIG_SETMASK, &every, &before);
    int failed = pthread_create(&rv_curl.thread, NULL, rv_ask_thread, NULL);
    pthread_sigmask(SIG_SETMASK, &before, NULL);
    if (failed) return false;
    atexit(rv_curl_end);
    return true;
}

/* Ask a website for something, and give back a connection its answer
 * comes over, from its status line on: or nothing, where that needs the
 * curl program. net.outcome says how it went. */
static RV rv_net_ask(RV options, RvWhere w) {
    if (options.kind != RV_DICT) rv_stop(w, NULL, "net.ask needs a dictionary, but got %s.", rv_brief(options));
    RvDict *d = rv_tidy(options.as.dict);
    RV url = rv_option(d, "url"), method = rv_option(d, "method"), body = rv_option(d, "body");
    RV headers = rv_option(d, "headers"), seconds = rv_option(d, "seconds");
    if (url.kind != RV_TEXT || method.kind != RV_TEXT || body.kind != RV_TEXT || headers.kind != RV_LIST || !rv_is_number(seconds))
        rv_stop(w, NULL, "net.ask needs a \"url\", \"method\" and \"body\" (text), \"headers\" (a list) and \"seconds\".");
    rv_uncut_text(url, "an address", w);
    rv_uncut_text(method, "a method", w);
    for (int64_t i = 0; i < headers.as.l->len; i++)
        if (rv_item(headers.as.l, i).kind == RV_TEXT) rv_uncut_text(rv_item(headers.as.l, i), "a header", w);
    pthread_mutex_lock(&rv_curl.lock);
    if (!rv_curl.tried) {
        rv_curl.tried = true;
        rv_curl.works = rv_curl_load();
    }
    bool works = rv_curl.works;
    pthread_mutex_unlock(&rv_curl.lock);
    if (!works) return rv_nothing();

    int ends[2];
    RvAsk *a = calloc(1, sizeof *a);
    if (!a) rv_out_of_memory();
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, ends) != 0) {
        free(a);
        rv_stop(w, NULL, "net.ask couldn't start: %s.", strerror(errno));
    }
    for (int i = 0; i < 2; i++) {
        fcntl(ends[i], F_SETFD, FD_CLOEXEC);
#ifdef SO_NOSIGPIPE
        int yes = 1;
        setsockopt(ends[i], SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof yes);
#endif
    }
    fcntl(ends[1], F_SETFL, O_NONBLOCK);
    a->out = ends[1];
    a->users = 2;
    size_t len = (size_t)body.as.t->len;
    a->body = malloc(len + 1); /* its own copy: the thread reads it later */
    void *easy = a->easy = rv_curl.easy_init();
    if (!a->body || !easy) rv_out_of_memory();
    memcpy(a->body, body.as.t->data, len);
    a->body[len] = 0;
    for (int64_t i = 0; i < headers.as.l->len; i++) {
        RV line = rv_item(headers.as.l, i);
        if (line.kind == RV_TEXT) a->lines = rv_curl.slist_append(a->lines, line.as.t->data);
    }
    const char *verb = method.as.t->data;
    bool get = strcmp(verb, "GET") == 0, head = strcmp(verb, "HEAD") == 0;
    bool typed = get || head || len;
    for (int64_t i = 0; i < headers.as.l->len && !typed; i++) {
        RV line = rv_item(headers.as.l, i);
        typed = line.kind == RV_TEXT && strncasecmp(line.as.t->data, "content-type:", 13) == 0;
    }
    if (!typed) a->lines = rv_curl.slist_append(a->lines, "Content-Type:"); /* there's nothing to have a type */
    int (*set)(void *, int, ...) = rv_curl.easy_setopt;
    set(easy, 10002 /* URL */, url.as.t->data);
    set(easy, 181 /* PROTOCOLS */, 3L /* http and https */);
    set(easy, 10023 /* HTTPHEADER */, a->lines);
    if (len || !(get || head)) {
        set(easy, 47 /* POST */, 1L);
        set(easy, 10015 /* POSTFIELDS */, a->body);
        set(easy, 30120 /* POSTFIELDSIZE_LARGE */, (int64_t)len);
    }
    if (head) set(easy, 44 /* NOBODY */, 1L);
    else if (len || !get) set(easy, 10036 /* CUSTOMREQUEST */, verb);
    /* A connection used before can turn out to be dead, and curl then asks
     * again on a new one. Asking twice is harmless only for these two. */
    if (!get && !head) set(easy, 74 /* FRESH_CONNECT */, 1L);
    set(easy, 42 /* HEADER */, 1L);
    set(easy, 99 /* NOSIGNAL */, 1L);
    double ms = rv_as_double(seconds) * 1000;
    set(easy, 155 /* TIMEOUT_MS */, ms > 2e9 ? 2000000000L : ms < 1 ? 1L : (long)ms);
    set(easy, 10010 /* ERRORBUFFER */, a->why);
    set(easy, 20011 /* WRITEFUNCTION */, rv_ask_heard);
    set(easy, 10001 /* WRITEDATA */, a);
    /* The curl program looks at these; the library leaves it to us. */
    const char *file = getenv("CURL_CA_BUNDLE"), *folder = getenv("SSL_CERT_DIR");
    if (!file || !*file) file = getenv("SSL_CERT_FILE");
    if (file && *file) set(easy, 10065 /* CAINFO */, file);
    if (folder && *folder) set(easy, 10097 /* CAPATH */, folder);

    RvLine *l = rv_net_line(ends[0]);
    l->peer[0] = 0;
    l->ask = a;
    rv_net_opened(ends[0]);
    pthread_mutex_lock(&rv_curl.lock);
    a->next = rv_curl.fresh;
    rv_curl.fresh = a;
    pthread_mutex_unlock(&rv_curl.lock);
    rv_curl_wake();
    return rv_whole(ends[0]);
}

/* How an answer from net.ask ended, in the words the curl program uses. */
static RV rv_ask_outcome(int fd) {
    RvAsk *a = rv_net_lines[fd].ask;
    char errors[320] = "";
    /* The thread closed its end after it had written this down. */
    pthread_mutex_lock(&rv_curl.lock);
    int code = a->code;
    if (code) snprintf(errors, sizeof errors, "curl: (%d) %s", code, a->why);
    pthread_mutex_unlock(&rv_curl.lock);
    rv_net_forget(fd);
    close(fd);
    RvDict *d = rv_dict_new(3);
    rv_dict_put(d, rv_text("code"), rv_whole(code));
    rv_dict_put(d, rv_text("signal"), rv_nothing());
    rv_dict_put(d, rv_text("errors"), rv_text(errors));
    return rv_dict_value(d);
}

/* How a program from net.run ended: its code, signal and errors. It's
 * asked once net.receive has given "", so the program is about to end;
 * one that goes on for 5 seconds more is stopped. Its connection is
 * closed. */
static RV rv_net_outcome(RV conn, RvWhere w) {
    int fd = rv_net_handle(conn, "outcome", w);
    if (!rv_net_closed(fd) && fd < rv_net_lines_size && rv_net_lines[fd].ask) return rv_ask_outcome(fd);
    if (rv_net_closed(fd) || fd >= rv_net_lines_size || !rv_net_lines[fd].program)
        rv_stop(w, NULL, "net.outcome needs a program from net.run, but %d isn't one (or it was closed).", fd);
    RvLine *l = &rv_net_lines[fd];
    shutdown(fd, SHUT_RDWR); /* it can't be stuck printing to us */
    int status = 0;
    double end = rv_net_now() + 5;
    while (true) {
        l = &rv_net_lines[fd]; /* it can move while others go on */
        pid_t got = waitpid(l->program, &status, WNOHANG);
        if (got == l->program || (got < 0 && errno != EINTR)) break;
        if (rv_net_now() > end) kill(-l->program, SIGKILL);
        rv_wait_time(0.0005);
    }
    RvBuf said;
    rv_buf_init(&said);
    char chunk[4096];
    ssize_t n;
    lseek(l->errors, 0, SEEK_SET);
    while (said.len < 1 << 20 && (n = read(l->errors, chunk, sizeof chunk)) > 0) rv_buf_add(&said, chunk, n);
    close(l->errors);
    l->program = 0;
    rv_net_forget(fd);
    close(fd);
    RvDict *d = rv_dict_new(3);
    rv_status_into(d, status);
    rv_dict_put(d, rv_text("errors"), rv_buf_done(&said));
    return rv_dict_value(d);
}

static bool rv_ws_has_frame(int fd);

/* Wait until any of several servers or connections has something to
 * read (a connection to accept, or text to receive), and give back the
 * ones that do, in the order given. [] if the seconds pass first (0 waits
 * as long as it takes). This is how one program serves many visitors at
 * once without waiting on the slowest. */
static RV rv_net_ready(RV handles, RV seconds, RvWhere w) {
    if (handles.kind != RV_LIST)
        rv_stop(w, NULL, "net.ready needs a list of servers and connections, but got %s.", rv_brief(handles));
    int ms = rv_net_wait_ms(seconds, "ready", w);
    int64_t n = handles.as.l->len;
    if (n > 100000) rv_stop(w, NULL, "net.ready can watch at most 100000 at once, but was given %" PRId64 ".", n);
    if (!rv_net_many) {
        rv_net_many = true;
        atexit(rv_net_finish);
    }
    struct pollfd *watch = calloc((size_t)(n ? n : 1), sizeof *watch);
    if (!watch) rv_out_of_memory();
    for (int64_t i = 0; i < n; i++) {
        int fd = rv_net_handle(rv_item(handles.as.l, i), "ready", w);
        if (rv_net_closed(fd)) {
            free(watch);
            rv_stop(w, NULL, "net.ready was given %d, which isn't an open server or connection.", fd);
        }
        watch[i].fd = fd;
        watch[i].events = POLLIN;
        if (rv_ws_has_frame(fd)) ms = 0; /* it came with the one before */
    }
    fflush(stdout); /* show what was printed before waiting */
    int got = rv_net_poll(watch, (int)n, ms);
    RvList *out = rv_list_new(0);
    for (int64_t i = 0; got >= 0 && i < n; i++) {
        /* It was open when this began, so another task hung it up meanwhile:
         * there's nothing to hear from it any more. */
        if (watch[i].revents & POLLNVAL) continue;
        /* A hang-up or error counts as ready: receive then gives "". */
        if (watch[i].revents & (POLLIN | POLLHUP | POLLERR) || rv_ws_has_frame(watch[i].fd)) rv_list_push(out, rv_item(handles.as.l, i));
    }
    free(watch);
    return rv_list_value(out);
}

static void rv_ws_goodbye(int fd);

/* Hang up a connection, or stop a server. A WebSocket is hung up
 * politely: the other side is told the conversation is over first, so a
 * browser sees a clean close (code 1000) instead of a dropped line. */
static RV rv_net_close(RV handle, RvWhere w) {
    int fd = rv_net_handle(handle, "close", w);
    if (rv_net_closed(fd)) return rv_nothing();
    if (fd < rv_net_lines_size && rv_net_lines[fd].websocket) rv_ws_goodbye(fd);
    if (fd < rv_net_lines_size && (rv_net_lines[fd].first || rv_net_lines[fd].lingering)) {
        rv_net_lines[fd].closed = true; /* closed for real once all is sent */
        int closed = 0, slowest = fd;
        for (int i = 0; i < rv_net_sending_len; i++) {
            int other = rv_net_sending[i];
            if (!rv_net_lines[other].closed) continue;
            closed++;
            if (rv_net_lines[other].moved < rv_net_lines[slowest].moved) slowest = other;
        }
        if (closed > RV_NET_MOST_CLOSED) rv_net_give_up(slowest);
        return rv_nothing();
    }
    rv_net_forget(fd);
    close(fd);
    return rv_nothing();
}

/* The port a server is listening on: handy after net.listen(host, 0). */
static RV rv_net_port(RV handle, RvWhere w) {
    int fd = rv_net_handle(handle, "port", w);
    struct sockaddr_storage a;
    socklen_t len = sizeof a;
    if (getsockname(fd, (struct sockaddr *)&a, &len) != 0)
        rv_stop(w, NULL, "net.port needs an open server, but %d isn't one.", fd);
    if (a.ss_family == AF_INET6) return rv_whole(ntohs(((struct sockaddr_in6 *)&a)->sin6_port));
    return rv_whole(ntohs(((struct sockaddr_in *)&a)->sin_port));
}

/* Who is on the other end of a connection: their address, like
 * "127.0.0.1". */
static RV rv_net_peer(RV conn, RvWhere w) {
    int fd = rv_net_handle(conn, "peer", w);
    if (fd < rv_net_lines_size && rv_net_lines[fd].peer[0]) return rv_text(rv_net_lines[fd].peer);
    struct sockaddr_storage a;
    socklen_t len = sizeof a;
    if (getpeername(fd, (struct sockaddr *)&a, &len) != 0) return rv_nothing();
    if (a.ss_family != AF_INET && a.ss_family != AF_INET6) return rv_nothing(); /* a program from net.run */
    char name[INET6_ADDRSTRLEN] = "";
    if (a.ss_family == AF_INET6) inet_ntop(AF_INET6, &((struct sockaddr_in6 *)&a)->sin6_addr, name, sizeof name);
    else inet_ntop(AF_INET, &((struct sockaddr_in *)&a)->sin_addr, name, sizeof name);
    if (rv_net_many && fd >= 0) memcpy(rv_net_line(fd)->peer, name, sizeof name);
    return rv_text(name);
}

/* ---- WebSockets (RFC 6455), the server's side ----
 * A browser asks for a WebSocket with an ordinary HTTP request that has
 * an "Upgrade: websocket" header and a Sec-WebSocket-Key. net.websocket
 * answers it; after that the connection carries whole messages, each
 * wrapped in a small frame, instead of a stream of text. */

/* SHA-1, only for the handshake's answer (it isn't used for security). */
static void rv_sha1(const unsigned char *data, size_t len, unsigned char out[20]) {
    uint32_t h[5] = {0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0};
    size_t total = ((len + 8) / 64 + 1) * 64;
    unsigned char *m = calloc(total, 1);
    if (!m) rv_out_of_memory();
    memcpy(m, data, len);
    m[len] = 0x80;
    uint64_t bits = (uint64_t)len * 8;
    for (int i = 0; i < 8; i++) m[total - 1 - i] = (unsigned char)(bits >> (8 * i));
    for (size_t at = 0; at < total; at += 64) {
        uint32_t w[80];
        for (int i = 0; i < 16; i++)
            w[i] = (uint32_t)m[at + 4 * i] << 24 | (uint32_t)m[at + 4 * i + 1] << 16 |
                   (uint32_t)m[at + 4 * i + 2] << 8 | m[at + 4 * i + 3];
        for (int i = 16; i < 80; i++) {
            uint32_t x = w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16];
            w[i] = x << 1 | x >> 31;
        }
        uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
        for (int i = 0; i < 80; i++) {
            uint32_t f, k;
            if (i < 20) { f = (b & c) | (~b & d); k = 0x5A827999; }
            else if (i < 40) { f = b ^ c ^ d; k = 0x6ED9EBA1; }
            else if (i < 60) { f = (b & c) | (b & d) | (c & d); k = 0x8F1BBCDC; }
            else { f = b ^ c ^ d; k = 0xCA62C1D6; }
            uint32_t t = (a << 5 | a >> 27) + f + e + k + w[i];
            e = d; d = c; c = b << 30 | b >> 2; b = a; a = t;
        }
        h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e;
    }
    free(m);
    for (int i = 0; i < 20; i++) out[i] = (unsigned char)(h[i / 4] >> (24 - 8 * (i % 4)));
}

/* Answer a browser's request for a WebSocket: key is its
 * Sec-WebSocket-Key header. Gives back true, or false if the other side
 * has hung up. */
static RV rv_net_websocket(RV conn, RV key, RvWhere w) {
    int fd = rv_net_handle(conn, "websocket", w);
    const char *k = rv_net_text(key, "websocket", "the request's Sec-WebSocket-Key header", w);
    static const char guid[] = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    size_t klen = strlen(k);
    while (klen > 0 && (k[0] == ' ' || k[0] == '\t')) { k++; klen--; }
    while (klen > 0 && (k[klen - 1] == ' ' || k[klen - 1] == '\t' || k[klen - 1] == '\r')) klen--;
    if (klen == 0 || klen > 200)
        rv_stop(w, NULL, "net.websocket needs the request's Sec-WebSocket-Key header, but got \"%s\".", k);
    unsigned char both[256], digest[20];
    memcpy(both, k, klen);
    memcpy(both + klen, guid, sizeof guid - 1);
    rv_sha1(both, klen + sizeof guid - 1, digest);
    static const char b64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    char accept[29];
    int o = 0;
    for (int i = 0; i < 21; i += 3) {
        uint32_t v = (uint32_t)digest[i] << 16 | (i + 1 < 20 ? (uint32_t)digest[i + 1] << 8 : 0) |
                     (i + 2 < 20 ? digest[i + 2] : 0);
        accept[o++] = b64[v >> 18 & 63];
        accept[o++] = b64[v >> 12 & 63];
        accept[o++] = i + 1 < 20 ? b64[v >> 6 & 63] : '=';
        accept[o++] = i + 2 < 20 ? b64[v & 63] : '=';
    }
    accept[o] = 0;
    char reply[256];
    int n = snprintf(reply, sizeof reply,
                     "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                     "Sec-WebSocket-Accept: %s\r\n\r\n", accept);
    bool sent = rv_net_send_all(fd, reply, (size_t)n);
    rv_net_line(fd)->websocket = sent;
    return rv_bool(sent);
}

/* Send one frame from the server (servers don't mask what they send). */
static bool rv_ws_frame(int fd, int opcode, const char *data, int64_t len) {
    unsigned char head[10];
    int n = 0;
    head[n++] = (unsigned char)(0x80 | opcode);
    if (len < 126) head[n++] = (unsigned char)len;
    else if (len < 65536) { head[n++] = 126; head[n++] = (unsigned char)(len >> 8); head[n++] = (unsigned char)len; }
    else {
        head[n++] = 127;
        for (int i = 7; i >= 0; i--) head[n++] = (unsigned char)((uint64_t)len >> (8 * i));
    }
    return rv_net_send_all(fd, (const char *)head, (size_t)n) && rv_net_send_all(fd, data, (size_t)len);
}

/* Say goodbye on a WebSocket before hanging up: send a close frame
 * ("1000: normal"), stop sending, and give the other side up to a second
 * to answer. Reading what it still sends keeps the system from cutting
 * the line hard, which a browser would see as a dropped connection. */
static void rv_ws_goodbye(int fd) {
    static const char normal[2] = {0x03, (char)0xE8};
    if (rv_net_many) { /* the same, but without holding up the others */
        char *frame = malloc(4);
        if (!frame) rv_out_of_memory();
        memcpy(frame, "\x88\x02", 2);
        memcpy(frame + 2, normal, 2);
        rv_net_keep_unsent(fd, frame, -1, 0, 4);
        if (!rv_net_send_some(fd)) while (rv_net_lines[fd].first) rv_net_drop_first(&rv_net_lines[fd]);
        else if (!rv_net_lines[fd].first) {
            shutdown(fd, SHUT_WR);
            rv_net_lines[fd].lingering = rv_net_lines[fd].closed = true;
        }
        return;
    }
    if (!rv_ws_frame(fd, 8, normal, 2)) return;
    shutdown(fd, SHUT_WR);
    unsigned char sink[512];
    for (int tries = 0; tries < 64; tries++) {
        if (!rv_net_wait_for(fd, 1000)) return;
        ssize_t got = recv(fd, sink, sizeof sink, 0);
        if (got < 0 && errno == EINTR) continue;
        if (got <= 0) return;
    }
}

/* Send one text message over a WebSocket. False if the other side has
 * hung up. */
static bool rv_utf8_all(const char *s, int64_t n) {
    uint32_t code;
    for (int64_t i = 0; i < n;) {
        int size = rv_utf8_take(s + i, n - i, &code);
        if (size == 0) return false;
        i += size;
    }
    return true;
}

/* Bytes that aren't text go as a binary message: a browser hangs up when a
 * text one has them. */
static RV rv_net_send_message(RV conn, RV text, RvWhere w) {
    int fd = rv_net_handle(conn, "send_message", w);
    const char *data = rv_net_data(text, "send_message", "the message", w);
    return rv_bool(rv_ws_frame(fd, rv_utf8_all(data, text.as.t->len) ? 1 : 2, data, text.as.t->len));
}

/* The biggest message net.receive_message takes: a bigger one ends the
 * connection rather than filling the memory. */
#define RV_WS_MOST ((uint64_t)16 << 20)

/* Look at the frame that starts at from in what has arrived: 1 if all of
 * it is here, 0 if more has to come, -1 if it breaks the rules. */
static int rv_ws_measure(RvLine *l, size_t from, size_t *head, uint64_t *len) {
    const unsigned char *in = (const unsigned char *)l->in + from;
    size_t have = l->in_len - from;
    if (have < 2) return 0;
    int opcode = in[0] & 0x0F;
    *len = in[1] & 0x7F;
    int extra = *len == 126 ? 2 : *len == 127 ? 8 : 0;
    /* A browser always masks; control frames are small and whole. */
    if (!(in[1] & 0x80) || (opcode >= 8 && (*len > 125 || !(in[0] & 0x80)))) return -1;
    if (have < (size_t)(2 + extra)) return 0;
    if (extra) *len = 0;
    for (int i = 0; i < extra; i++) *len = *len << 8 | in[2 + i];
    if (*len > RV_WS_MOST || (opcode < 8 && l->message_len + *len > RV_WS_MOST)) return -1;
    *head = (size_t)(2 + extra + 4); /* with the mask */
    return have >= *head + *len;
}

/* Is there something here already for net.receive_message to take? */
static bool rv_ws_has_frame(int fd) {
    if (fd >= rv_net_lines_size || !rv_net_lines[fd].in_len) return false;
    size_t head;
    uint64_t len;
    return rv_ws_measure(&rv_net_lines[fd], 0, &head, &len) != 0;
}

/* Done with the first bytes of what has arrived. */
static void rv_ws_used(RvLine *l, size_t bytes) {
    if (!bytes) return;
    l->in_len -= bytes;
    if (l->in_len) memmove(l->in, l->in + bytes, l->in_len);
    else { /* most connections are quiet most of the time: keep nothing for them */
        free(l->in);
        l->in = NULL;
        l->in_room = 0;
    }
}

/* Receive one whole message from a WebSocket, waiting up to seconds for
 * it to start (0 waits as long as it takes). Gives back its text, "" once
 * the other side has hung up (or broke the rules), or nothing if no
 * message came: the time passed, or only a ping arrived, which is
 * answered here. */
static RV rv_net_receive_message(RV conn, RV seconds, RvWhere w) {
    int fd = rv_net_handle(conn, "receive_message", w);
    int ms = rv_net_wait_ms(seconds, "receive_message", w);
    if (rv_net_closed(fd))
        rv_stop(w, NULL, "net.receive_message needs an open connection, but %d isn't one (or it was closed).", fd);
    RvLine *l = rv_net_line(fd);
    if (!rv_ws_has_frame(fd) && !rv_net_wait_for(fd, ms)) return rv_nothing();
    bool read = false;
    for (;;) {
        /* Take the frames that are here. */
        size_t from = 0;
        for (;;) {
            unsigned char *in = (unsigned char *)l->in + from;
            size_t head;
            uint64_t len;
            int is = rv_ws_measure(l, from, &head, &len);
            if (is < 0) goto gone;
            if (is == 0) break;
            bool fin = in[0] & 0x80;
            int opcode = in[0] & 0x0F;
            unsigned char *body = in + head;
            for (uint64_t i = 0; i < len; i++) body[i] ^= body[(int64_t)(i % 4) - 4];
            from += head + (size_t)len;
            if (opcode == 8) { /* close: say goodbye back */
                rv_ws_frame(fd, 8, (const char *)body, len >= 2 ? 2 : 0);
                goto gone;
            }
            if (opcode >= 8) {
                /* a ping: answer with a pong */
                if (opcode == 9 && !rv_ws_frame(fd, 10, (const char *)body, (int64_t)len)) goto gone;
                if (l->in_message) continue; /* it came in the middle of a long message */
                rv_ws_used(l, from);
                return rv_nothing();
            }
            /* A piece out of place, or an opcode no one has defined. */
            if ((opcode == 0) != l->in_message || opcode > 2) goto gone;
            if (!l->in_message) l->in_text = opcode == 1;
            if (fin && !l->in_message) { /* the usual case: one whole message */
                if (l->in_text && !rv_utf8_all((const char *)body, (int64_t)len)) goto odd;
                RV v = len ? rv_text_n((const char *)body, (int64_t)len) : rv_nothing(); /* "" says they've gone */
                rv_ws_used(l, from);
                return v;
            }
            char *bigger = realloc(l->message, l->message_len + (size_t)len + 1);
            if (!bigger) rv_out_of_memory();
            memcpy(bigger + l->message_len, body, (size_t)len);
            l->message = bigger;
            l->message_len += (size_t)len;
            l->in_message = true;
            if (fin) {
                if (l->in_text && !rv_utf8_all(l->message, (int64_t)l->message_len)) goto odd;
                RV v = l->message_len ? rv_text_n(l->message, (int64_t)l->message_len) : rv_nothing();
                free(l->message);
                l->message = NULL;
                l->message_len = 0;
                l->in_message = false;
                rv_ws_used(l, from);
                return v;
            }
        }
        rv_ws_used(l, from);
        /* The rest is still to come. With others to serve, come back for it
         * later; otherwise each piece has 10 seconds. */
        if (read && rv_net_many) return rv_nothing();
        if (read && !rv_net_wait_for(fd, 10000)) {
            l = &rv_net_lines[fd];
            goto gone;
        }
        l = &rv_net_lines[fd]; /* it can move while others go on */
        if (l->in_room - l->in_len < 1 << 14) {
            size_t room = l->in_room ? l->in_room * 2 : 1 << 15;
            char *bigger = realloc(l->in, room);
            if (!bigger) rv_out_of_memory();
            l->in = bigger;
            l->in_room = room;
        }
        ssize_t got = recv(fd, l->in + l->in_len, l->in_room - l->in_len, rv_net_many ? MSG_DONTWAIT : 0);
        read = true;
        if (got < 0 && (errno == EINTR || errno == EAGAIN || errno == EWOULDBLOCK)) continue;
        if (got <= 0) goto gone;
        l->in_len += (size_t)got;
    }
odd: /* text that isn't text: the rules say to hang up, with this number */
    rv_ws_frame(fd, 8, "\x03\xef", 2);
gone:
    free(l->in);
    free(l->message);
    l->in = l->message = NULL;
    l->in_len = l->in_room = l->message_len = 0;
    l->in_message = l->websocket = false; /* nothing left to say goodbye to */
    return rv_text("");
}

#else /* Windows, web browsers and boards: not yet */

static RV rv_net_missing(RvWhere w) {
    rv_stop(w, NULL, "the net library doesn't work " RV_NOT_HERE " yet.");
    return rv_nothing();
}
static RV rv_net_listen(RV h, RV p, RvWhere w) { (void)h; (void)p; return rv_net_missing(w); }
static RV rv_net_accept(RV s, RV t, RvWhere w) { (void)s; (void)t; return rv_net_missing(w); }
static RV rv_net_connect(RV h, RV p, RV t, RvWhere w) { (void)h; (void)p; (void)t; return rv_net_missing(w); }
static RV rv_net_send(RV c, RV t, RvWhere w) { (void)c; (void)t; return rv_net_missing(w); }
static RV rv_net_receive(RV c, RV t, RvWhere w) { (void)c; (void)t; return rv_net_missing(w); }
static RV rv_net_send_file(RV c, RV p, RvWhere w) { (void)c; (void)p; return rv_net_missing(w); }
static RV rv_net_close(RV c, RvWhere w) { (void)c; return rv_net_missing(w); }
static RV rv_net_run(RV c, RV o, RvWhere w) { (void)c; (void)o; return rv_net_missing(w); }
static RV rv_net_outcome(RV c, RvWhere w) { (void)c; return rv_net_missing(w); }
static RV rv_net_ask(RV o, RvWhere w) { (void)o; (void)w; return rv_nothing(); }
static RV rv_net_port(RV c, RvWhere w) { (void)c; return rv_net_missing(w); }
static RV rv_net_peer(RV c, RvWhere w) { (void)c; return rv_net_missing(w); }
static RV rv_net_ready(RV h, RV t, RvWhere w) { (void)h; (void)t; return rv_net_missing(w); }
static RV rv_net_websocket(RV c, RV k, RvWhere w) { (void)c; (void)k; return rv_net_missing(w); }
static RV rv_net_send_message(RV c, RV t, RvWhere w) { (void)c; (void)t; return rv_net_missing(w); }
static RV rv_net_receive_message(RV c, RV t, RvWhere w) { (void)c; (void)t; return rv_net_missing(w); }

#endif

/* ------------------------------------------------------ js: the browser */

/*
 * A program built with `rove build --web` runs as WebAssembly in a web
 * page, next to rove-web.js, which loads it. The two talk in JSON:
 *
 *   Rove to the page: rv_web_ask() sends {"op": ..., "a": ..., "b": ...,
 *   "c": ...} and gets back the answer. The `js` library and the `page`
 *   and `wire` libraries built on it all go through here.
 *
 *   The page to Rove: rove_call() calls a Rove function the page was
 *   given, like a button's on_click, with its values as a JSON list.
 *
 * Values cross as JSON, with a few marks for what JSON has no words for:
 * {"$fn": 3} is a Rove function (kept in rv_web_functions until the page
 * lets it go), {"$js": 7} is something of JavaScript's that can't be
 * copied, like a canvas or a library, {"$ok": v} and {"$err": v} are
 * results, and a record is an object with its fields and "$type".
 */

#ifdef RV_WEB
RV_WEB_IMPORT("request") int32_t rv_web_request(const char *json, int32_t len);
RV_WEB_IMPORT("take") void rv_web_take(char *into);

static RV rv_web_functions;   /* a list: the functions the page holds, by number */
static int64_t *rv_web_free_ids = NULL, rv_web_free_count = 0, rv_web_free_cap = 0;
static int rv_web_running = 0; /* how many calls from the page are underway */

static int64_t rv_web_keep(RV f) {
    if (rv_web_functions.kind != RV_LIST) {
        rv_web_functions = rv_list_value(rv_list_new(64));
        rv_add_root(&rv_web_functions, sizeof(RV));
    }
    RvList *l = rv_web_functions.as.l;
    if (rv_web_free_count) {
        int64_t id = rv_web_free_ids[--rv_web_free_count];
        rv_put(l, id, f);
        return id;
    }
    rv_list_push(l, f);
    return l->len - 1;
}

RV_WEB_EXPORT("rove_release") void rove_release(int32_t id) {
    if (rv_web_functions.kind != RV_LIST || id < 0 || id >= rv_web_functions.as.l->len) return;
    if (rv_item(rv_web_functions.as.l, id).kind == RV_NOTHING) return;
    rv_put(rv_web_functions.as.l, id, rv_nothing());
    if (rv_web_free_count == rv_web_free_cap) {
        rv_web_free_cap = rv_web_free_cap ? rv_web_free_cap * 2 : 64;
        rv_web_free_ids = rv_malloc_realloc(rv_web_free_ids, (size_t)rv_web_free_cap * sizeof(int64_t));
    }
    rv_web_free_ids[rv_web_free_count++] = id;
}
#endif

static void rv_web_write(RvBuf *b, RV v, int depth, RvWhere w) {
    if (depth > 1000) rv_stop(w, NULL, "this value holds itself, or is nested more than 1000 levels, so it can't go to the page.");
    switch (v.kind) {
    case RV_NOTHING:
    case RV_UNSET:
    case RV_POINTER:
    case RV_OWNED:
    case RV_TASK: rv_buf_cstr(b, "null"); break;
    case RV_BOOL: rv_buf_cstr(b, v.as.b ? "true" : "false"); break;
    case RV_WHOLE:
    case RV_DECIMAL:
        if (v.kind == RV_DECIMAL && (isnan(v.as.d) || isinf(v.as.d))) rv_buf_cstr(b, "null");
        else rv_json_write(b, v, 0, 0, w);
        break;
    case RV_TEXT: rv_json_quote(b, v.as.t->data, v.as.t->len); break;
    case RV_LIST:
        rv_buf_cstr(b, "[");
        for (int64_t i = 0; i < v.as.l->len; i++) {
            if (i) rv_buf_cstr(b, ",");
            rv_web_write(b, rv_item(v.as.l, i), depth + 1, w);
        }
        rv_buf_cstr(b, "]");
        break;
    case RV_DICT:
        rv_buf_cstr(b, "{");
        rv_tidy(v.as.dict);
        for (int64_t i = 0; i < v.as.dict->len; i++) {
            RV key = v.as.dict->keys[i];
            if (key.kind != RV_TEXT) key = rv_to_text(key);
            if (i) rv_buf_cstr(b, ",");
            rv_json_quote(b, key.as.t->data, key.as.t->len);
            rv_buf_cstr(b, ":");
            rv_web_write(b, v.as.dict->values[i], depth + 1, w);
        }
        rv_buf_cstr(b, "}");
        break;
    case RV_RECORD: {
        const RvType *t = v.as.r->type;
        rv_buf_cstr(b, "{\"$type\":");
        rv_json_quote(b, t->name, (int64_t)strlen(t->name));
        for (int i = 0; i < t->nfields; i++) {
            rv_buf_cstr(b, ",");
            rv_json_quote(b, t->fields[i], (int64_t)strlen(t->fields[i]));
            rv_buf_cstr(b, ":");
            rv_web_write(b, v.as.r->fields[i], depth + 1, w);
        }
        rv_buf_cstr(b, "}");
        break;
    }
    case RV_RESULT:
        rv_buf_cstr(b, v.as.res->ok ? "{\"$ok\":" : "{\"$err\":");
        rv_web_write(b, v.as.res->value, depth + 1, w);
        rv_buf_cstr(b, "}");
        break;
    case RV_FUNC: {
#ifdef RV_WEB
        char mark[48];
        snprintf(mark, sizeof mark, "{\"$fn\":%" PRId64 "}", rv_web_keep(v));
        rv_buf_cstr(b, mark);
#else
        rv_buf_cstr(b, "null");
#endif
        break;
    }
    default: rv_buf_cstr(b, "null");
    }
}

/* What the page sent back, with its marks turned into Rove values again. */
#ifdef RV_WEB
/* Every type the program has, set by rove_start, so a record that went to
 * the page as {"$type": "Todo", ...} comes back as a Todo. */
static const RvType *const *rv_web_types = NULL;
#endif

/* A dictionary marked {"$type": "Todo", ...} as the record it stands for,
 * when exactly one type has that name, its fields are exactly that type's,
 * and each fits its kind. Anything else stays the dictionary it is. */
static RV rv_web_record(RV v) {
#ifdef RV_WEB
    RvDict *d = v.as.dict;
    if (rv_web_types == NULL) return v;
    RV mark = rv_nothing();
    for (int64_t i = 0; i < d->len; i++)
        if (d->keys[i].kind == RV_TEXT && strcmp(d->keys[i].as.t->data, "$type") == 0) mark = d->values[i];
    if (mark.kind != RV_TEXT) return v;
    const RvType *t = NULL;
    for (const RvType *const *each = rv_web_types; *each != NULL; each++) {
        if ((*each)->is_dict || strcmp((*each)->name, mark.as.t->data) != 0) continue;
        if (t != NULL) return v; /* two types share the name */
        t = *each;
    }
    if (t == NULL || d->len != t->nfields + 1) return v;
    RvRecord *r = rv_alloc(sizeof(RvRecord) + sizeof(RV) * (size_t)t->nfields);
    r->type = t;
    for (int f = 0; f < t->nfields; f++) {
        bool found = false;
        for (int64_t i = 0; i < d->len; i++) {
            if (d->keys[i].kind == RV_TEXT && strcmp(d->keys[i].as.t->data, t->fields[f]) == 0) {
                if (!rv_fits_kind(d->values[i], t->kinds[f])) return v;
                r->fields[f] = d->values[i];
                found = true;
            }
        }
        if (!found) return v;
    }
    return (RV){.kind = RV_RECORD, .as.r = r};
#else
    return v;
#endif
}

static RV rv_web_unmark(RV v) {
    if (v.kind == RV_LIST) {
        for (int64_t i = 0; i < v.as.l->len; i++) rv_put(v.as.l, i, rv_web_unmark(rv_item(v.as.l, i)));
        return v;
    }
    if (v.kind != RV_DICT) return v;
    RvDict *d = rv_tidy(v.as.dict);
    if (d->len == 1 && d->keys[0].kind == RV_TEXT) {
        const char *k = d->keys[0].as.t->data;
        if (strcmp(k, "$ok") == 0) return rv_ok(rv_web_unmark(d->values[0]));
        if (strcmp(k, "$err") == 0) return rv_err(rv_web_unmark(d->values[0]));
#ifdef RV_WEB
        if (strcmp(k, "$fn") == 0 && d->values[0].kind == RV_WHOLE && rv_web_functions.kind == RV_LIST) {
            int64_t id = d->values[0].as.i;
            if (id >= 0 && id < rv_web_functions.as.l->len) return rv_item(rv_web_functions.as.l, id);
        }
#endif
    }
    for (int64_t i = 0; i < d->len; i++) d->values[i] = rv_web_unmark(d->values[i]);
    return rv_web_record(v);
}

static RV rv_web_read(const char *data, int64_t len, RvWhere w) {
    if (len == 0) return rv_nothing();
    return rv_web_unmark(rv_json_parse(rv_text_n(data, len), w));
}

static RV rv_web_ask(const char *op, const char *shown, RV a, RV b, RV c, RvWhere w) {
#ifdef RV_WEB
    RvBuf buf;
    rv_buf_init(&buf);
    rv_buf_cstr(&buf, "{\"op\":\"");
    rv_buf_cstr(&buf, op);
    rv_buf_cstr(&buf, "\",\"a\":");
    rv_web_write(&buf, a, 0, w);
    rv_buf_cstr(&buf, ",\"b\":");
    rv_web_write(&buf, b, 0, w);
    rv_buf_cstr(&buf, ",\"c\":");
    rv_web_write(&buf, c, 0, w);
    rv_buf_cstr(&buf, "}");
    fflush(stdout); /* so what was printed shows up before what the page does */
    int32_t n = rv_web_request(buf.data, (int32_t)buf.len);
    rv_buf_free(&buf);
    /* The answer: its length, or minus its length if JavaScript threw an
     * error, which is then the message. */
    int32_t size = n < 0 ? -n : n;
    char *answer = rv_malloc((size_t)size + 1);
    rv_web_take(answer);
    answer[size] = 0;
    if (n < 0) {
        char message[900];
        snprintf(message, sizeof message, "%s", answer);
        free(answer);
        rv_stop(w, NULL, "%s: %s", shown, message);
    }
    RV got = rv_web_read(answer, size, w);
    free(answer);
    return got;
#else
    (void)op; (void)a; (void)b; (void)c;
    rv_stop(w, "build it for the web: rove build app.rv --web, or try it with rove web app.rv",
            "%s only works in a web browser.", shown);
    return rv_nothing();
#endif
}

static RV rv_js_call(RV path, RV args, RvWhere w) { return rv_web_ask("call", "js.call", path, args, rv_nothing(), w); }
static RV rv_js_method(RV object, RV name, RV args, RvWhere w) { return rv_web_ask("method", "js.method", object, name, args, w); }
static RV rv_js_get(RV path, RvWhere w) { return rv_web_ask("get", "js.get", path, rv_nothing(), rv_nothing(), w); }
static RV rv_js_set(RV path, RV value, RvWhere w) { return rv_web_ask("set", "js.set", path, value, rv_nothing(), w); }
static RV rv_js_new(RV path, RV args, RvWhere w) { return rv_web_ask("new", "js.new", path, args, rv_nothing(), w); }
static RV rv_js_run(RV code, RV values, RvWhere w) { return rv_web_ask("run", "js.run", code, values, rv_nothing(), w); }
static RV rv_js_load(RV name, RV then, RvWhere w) {
    if (then.kind != RV_FUNC) rv_stop(w, NULL, "js.load needs a function to call once it's loaded, but got %s.", rv_type_name(then));
    return rv_web_ask("load", "js.load", name, then, rv_nothing(), w);
}
static RV rv_js_free(RV object, RvWhere w) { return rv_web_ask("free", "js.free", object, rv_nothing(), rv_nothing(), w); }
static RV rv_js_in_browser(RvWhere w) {
    (void)w;
#ifdef RV_WEB
    return rv_bool(true);
#else
    return rv_bool(false);
#endif
}

#ifdef RV_WEB
/* Room for what the page sends: rove_call's values. */
static char *rv_web_in = NULL;
static int32_t rv_web_in_cap = 0;
static RvBuf rv_web_out;
static bool rv_web_out_ready = false;

RV_WEB_EXPORT("rove_buffer") char *rove_buffer(int32_t len) {
    if (len + 1 > rv_web_in_cap) {
        rv_web_in_cap = len + 1 > 4096 ? len + 1 : 4096;
        free(rv_web_in);
        rv_web_in = rv_malloc((size_t)rv_web_in_cap);
    }
    return rv_web_in;
}

RV_WEB_EXPORT("rove_reply") char *rove_reply(void) { return rv_web_out.data; }

static void rv_web_enter(void) {
    if (rv_web_running++ == 0) { /* a fresh start, even if the last call stopped part way */
        rv_depth = 0;
        rv_library_depth = 0;
        rv_section_depth = 0;
        rv_attempts = NULL;
    }
}

static void rv_web_leave(void) {
    rv_web_running--;
    fflush(stdout);
    fflush(stderr);
}

/* Call function number `id` with the values the page put in rove_buffer
 * (a JSON list). Gives back the length of the answer, in rove_reply. A
 * function that takes fewer values than the page offers gets the first
 * ones, so on_click can be fn() or fn(event). */
RV_WEB_EXPORT("rove_call") int32_t rove_call(int32_t id, int32_t len) {
    rv_web_enter();
    RV f = rv_web_functions.kind == RV_LIST && id >= 0 && id < rv_web_functions.as.l->len
               ? rv_item(rv_web_functions.as.l, id) : rv_nothing();
    RV got = rv_nothing();
    if (f.kind == RV_FUNC) {
        RV args = rv_web_read(rv_web_in, len, RV_NOWHERE);
        int argc = args.kind == RV_LIST ? (int)args.as.l->len : 0;
        if (f.as.f->nparams >= 0 && argc > f.as.f->nparams) argc = f.as.f->nparams;
        got = rv_call(f, argc, argc ? rv_items(args.as.l) : NULL, RV_NOWHERE);
    }
    rv_tasks_end(0);
    if (rv_web_out_ready) rv_buf_free(&rv_web_out);
    rv_buf_init(&rv_web_out);
    rv_web_out_ready = true;
    rv_web_write(&rv_web_out, got, 0, RV_NOWHERE);
    rv_web_leave();
    return (int32_t)rv_web_out.len;
}

/* The page calls this when no Rove code is running: the only time the
 * collector can tell for sure what's in use (see rv_collect_here). */
RV_WEB_EXPORT("rove_idle") void rove_idle(void) {
    if (rv_web_running == 0 && rv_web_want_collect && rv_stack_top) {
        rv_web_want_collect = false;
        rv_collect_here();
    }
}
#endif

/* The library functions as values, like map(paths, files.read). */
#define RV_LIB0(lib, name) static RV rvb_##lib##_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; (void)argv; return rv_##lib##_##name(RV_NOWHERE); }
#define RV_LIB1(lib, name) static RV rvb_##lib##_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_##lib##_##name(argv[0], RV_NOWHERE); }
#define RV_LIB2(lib, name) static RV rvb_##lib##_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_##lib##_##name(argv[0], argv[1], RV_NOWHERE); }
RV_LIB1(files, read) RV_LIB1(files, lines) RV_LIB2(files, write) RV_LIB2(files, append) RV_LIB1(files, exists) RV_LIB1(files, delete)
static RV rvb_files_list(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_files_list(argv[0], 0, RV_NOWHERE); }
RV_LIB1(files, is_folder) RV_LIB1(files, make_folder)
RV_LIB2(files, copy) RV_LIB2(files, move) RV_LIB1(files, modified) RV_LIB1(files, size) RV_LIB0(files, temp_folder)
RV_LIB1(files, delete_folder) RV_LIB2(files, wait_for_change) RV_LIB1(files, full_path)
RV_LIB0(time, now) RV_LIB0(time, seconds) RV_LIB1(time, sleep)
static RV rvb_time_date(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_time_date(argv[0], rv_text("local"), RV_NOWHERE); }
RV_LIB0(system, args) RV_LIB1(system, env) RV_LIB1(system, exit) RV_LIB0(system, is_terminal) RV_LIB0(system, is_testing)
RV_LIB2(system, run) RV_LIB2(system, run_all)
RV_LIB0(system, input_ended) RV_LIB0(system, folder) RV_LIB1(system, change_folder) RV_LIB2(system, set_env)
RV_LIB1(system, ignore_interrupts) RV_LIB2(system, pipeline) RV_LIB2(system, start) RV_LIB2(system, wait) RV_LIB1(system, end)
RV_LIB2(system, resume) RV_LIB0(system, jobs) RV_LIB0(system, read_key)
RV_LIB1(json, parse) RV_LIB1(json, text) RV_LIB1(json, pretty)
#define RV_LIB3(lib, name) static RV rvb_##lib##_##name(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_##lib##_##name(argv[0], argv[1], argv[2], RV_NOWHERE); }
RV_LIB2(net, listen) RV_LIB2(net, accept) RV_LIB3(net, connect) RV_LIB2(net, send) RV_LIB2(net, send_file) RV_LIB2(net, receive)
RV_LIB1(net, close) RV_LIB1(net, port) RV_LIB1(net, peer) RV_LIB2(net, ready) RV_LIB1(net, byte_size)
RV_LIB1(net, ask) RV_LIB2(net, run) RV_LIB1(net, outcome) RV_LIB2(net, websocket) RV_LIB2(net, send_message) RV_LIB2(net, receive_message)
RV_LIB2(js, call) RV_LIB3(js, method) RV_LIB1(js, get) RV_LIB2(js, set) RV_LIB2(js, new) RV_LIB2(js, run)
RV_LIB2(js, load) RV_LIB1(js, free) RV_LIB0(js, in_browser)
RV_LIB1(board, output) RV_LIB2(board, write) RV_LIB1(board, read) RV_LIB1(board, analog_read) RV_LIB2(board, analog_write)
RV_LIB0(board, led) RV_LIB0(board, on_board) RV_LIB2(board, pretend)
static RV rvb_board_input(RvFunc *self, int argc, RV *argv, const RV *s) { RV_UNUSED; return rv_board_input(argv[0], 0, RV_NOWHERE); }
RV_LIB2(random, number) RV_LIB2(random, whole) RV_LIB1(random, pick) RV_LIB1(random, shuffle) RV_LIB1(random, seed) RV_LIB1(random, token)

/* ------------------------------------------------- trying out promises */

/* Under `rove test`, every function at the top of a file that needs or
 * promises something is called with made-up values, to look for some that
 * break a promise or make it stop. A test for any values is a function too,
 * whose name is the test's in quotes ("rule" below): it's called the same
 * way, and any stop fails it. The values come from a fixed list of
 * "random" numbers, so a run always finds the same thing. What breaks it
 * is then made as simple as it can be. */
#if defined(RV_WEB) || defined(RV_BOARD)
#define rv_try_promises(name, f, n, params, promises, why_not, w) ((void)(f))
#else
#define RV_TRY_MOST 4        /* the most parameters it makes up values for */
#define RV_TRY_TIMES 200     /* how many calls to make */
#define RV_TRY_SHORT 16      /* longer than this, a list is halved first to make it simpler */
enum { RV_TRY_NUMBER, RV_TRY_NUMBERS, RV_TRY_TEXT, RV_TRY_TEXTS, RV_TRY_BOOL, RV_TRY_KINDS };
enum { RV_TRY_FINE, RV_TRY_NOT_ALLOWED, RV_TRY_BROKEN, RV_TRY_CRASHED, RV_TRY_ENDLESS, RV_TRY_WRONG_KIND };

static uint32_t rv_try_seed;
static int rv_try_random(int below) {
    rv_try_seed = (rv_try_seed * 1103515245u + 12345u) & 0x7fffffffu;
    return (int)((rv_try_seed >> 8) % (uint32_t)below);
}

/* Most made-up lists and texts have 8 items at most, which finds mistakes
 * fast and shows them small. Every tenth call past the first 50 gets long
 * ones, for what only goes wrong there. They're all as long as each other,
 * since a function often wants two lists that are. */
static int rv_try_long(int size) { return size >= 50 && size % 10 == 9 ? 10 + rv_try_random(91) : 0; }

/* `longer` is how long a list or text is, or 0 for any short one. */
static RV rv_try_make(int kind, int size, int longer) {
    static const char *const letters[] = {"a", "b", "c", " ", "A", "1", "\303\251"};
    int most = size < 10 ? 3 : size < 50 ? 20 : size < 150 ? 100 : 1000;
    int length = size == 0 ? 0 : rv_try_random(size / 20 + 3 > 9 ? 9 : size / 20 + 3);
    if (longer) length = longer;
    switch (kind) {
    case RV_TRY_NUMBER: return rv_whole(size == 0 ? 0 : rv_try_random(2 * most + 1) - most);
    case RV_TRY_BOOL: return rv_bool(size != 0 && rv_try_random(2) == 1);
    case RV_TRY_TEXT: {
        RvBuf b;
        rv_buf_init(&b);
        for (int i = 0; i < length; i++) {
            const char *letter = letters[rv_try_random(7)];
            rv_buf_add(&b, letter, (int64_t)strlen(letter));
        }
        return rv_buf_done(&b);
    }
    default: {
        RV list = rv_list_of(0, NULL);
        for (int i = 0; i < length; i++)
            rv_list_push(list.as.l, rv_try_make(kind == RV_TRY_NUMBERS ? RV_TRY_NUMBER : RV_TRY_TEXT, size, 0));
        return list;
    }
    }
}

static volatile int rv_try_ticks = 0;
static int rv_try_patience = 3; /* how many ticks a call gets */
static const char *rv_try_name;
static char rv_try_call[600]; /* the call being tried, like mean([]) */
static const char *rv_try_params; /* a rule's values, like "a, b: number" */
static bool rv_try_strict = false; /* any stop is a failure: the kinds are chosen */

/* Which value of a rule this is, and the kind it says it is, or "". */
static int rv_try_param(int nth, const char **name, const char **kind, int *kind_length) {
    const char *at = rv_try_params;
    for (; nth > 0; nth--) at = strstr(at, ", ") + 2;
    const char *end = strstr(at, ", ");
    if (!end) end = at + strlen(at);
    int length = (int)strcspn(at, ":,");
    *name = at;
    *kind = at + length < end ? at + length + 2 : end;
    *kind_length = (int)(end - *kind);
    return length;
}

/* What a list holds is only looked at when it's used, so go by what's said. */
static bool rv_try_said(int nth, int kind) {
    const char *name, *said;
    int length;
    rv_try_param(nth, &name, &said, &length);
    if (length >= 12 && strncmp(said, "list of text", 12) == 0) return kind == RV_TRY_TEXTS;
    if (length >= 14 && strncmp(said, "list of number", 14) == 0) return kind == RV_TRY_NUMBERS;
    if (length >= 7 && strncmp(said, "list of", 7) == 0) return false;
    return true;
}

/* Did `rove test` prove this one? It gives their names, one on each line. */
static bool rv_try_proved(const char *name) {
    const char *at = getenv("ROVE_PROVED");
    size_t length = strlen(name);
    while (at && *at) {
        const char *end = strchr(at, '\n');
        size_t here = end ? (size_t)(end - at) : strlen(at);
        if (here == length && strncmp(at, name, length) == 0) return true;
        at = end ? end + 1 : NULL;
    }
    return false;
}

/* Runs ten times a second during a call. One that takes too long is ended
 * at the next function it calls or turn of a `while`; one that never gets
 * that far ends the whole run, since it can't be left from outside. */
static void rv_try_tick(int sig) {
    (void)sig;
    rv_try_ticks++;
    if (rv_try_ticks >= rv_try_patience) {
        rv_try_slow = true;
        rv_depth = RV_MAX_DEPTH + RV_DEPTH_TO_SPARE;
    }
    if (rv_try_ticks >= 100) {
        printf("FAILED  %s\n        %s was still running after 10 seconds, so the rest of this file wasn't tested.\n",
               rv_try_name, rv_try_call);
        printf("#rove-tests %d %d\n", rv_tests_passed, rv_tests_failed + 1);
        fflush(stdout);
        _exit(1);
    }
}

static void rv_try_timer(bool on) {
#ifdef _WIN32
    (void)on;
    rv_try_ticks = 0; /* so one that never ends isn't stopped there */
#else
    struct itimerval timer = {{0, on ? 100000 : 0}, {0, on ? 100000 : 0}};
    rv_try_ticks = 0;
    setitimer(ITIMER_REAL, &timer, NULL);
#endif
}

/* Numbers that should go wrong, going by the same proofs: "name 1 -2". */
static bool rv_try_example(const char *name, int n, RV *values) {
    const char *at = getenv("ROVE_EXAMPLES");
    size_t length = strlen(name);
    while (at && *at) {
        if (strncmp(at, name, length) == 0 && at[length] == ' ') {
            char *next = (char *)at + length;
            for (int i = 0; i < n; i++) values[i] = rv_whole(strtoll(next, &next, 10));
            return true;
        }
        at = strchr(at, '\n');
        if (at) at++;
    }
    return false;
}

/* Call f with these values (copies of them: it may change a list). With
 * `small` values a call that takes a whole second is one that never ends;
 * with bigger ones it may only have a lot to do. */
static int rv_try_once(const char *name, RV f, int n, const RV *values, bool small) {
    RV given[RV_TRY_MOST];
    RvBuf b;
    rv_buf_init(&b);
    if (!rv_try_rule) {
        rv_buf_add(&b, name, (int64_t)strlen(name));
        rv_buf_add(&b, "(", 1);
    }
    for (int i = 0; i < n; i++) {
        given[i] = values[i].kind == RV_LIST ? rv_list_value(rv_list_part(values[i].as.l, 0, values[i].as.l->len)) : values[i];
        RV shown = rv_show(values[i], true);
        if (rv_try_rule) {
            const char *param, *kind;
            int length, param_length = rv_try_param(i, &param, &kind, &length);
            const char *before = i == 0 ? "" : i == n - 1 ? " and " : ", ";
            rv_buf_add(&b, before, (int64_t)strlen(before));
            rv_buf_add(&b, param, param_length);
            rv_buf_add(&b, " is ", 4);
        } else if (i) {
            rv_buf_add(&b, ", ", 2);
        }
        rv_buf_add(&b, shown.as.t->data, shown.as.t->len);
    }
    if (!rv_try_rule) rv_buf_add(&b, ")", 1);
    snprintf(rv_try_call, sizeof rv_try_call, "%s", rv_buf_done(&b).as.t->data);

    RvAttempt *a = &rv_try_attempt;
    a->outer = NULL;
    a->depth = rv_depth;
    a->library_depth = rv_library_depth;
    a->set_aside = rv_set_aside_count;
    a->sections = rv_section_depth;
    a->lines = rv_open_lines;
    a->tasks = rv_task_mark();
    a->task = NULL;
    rv_attempts = a;
    rv_broke = RV_BROKE_NOTHING;
    rv_broke_kind = false;
    rv_try_slow = false;
    rv_try_patience = small ? 10 : 3;
    if (setjmp(a->jump) == 0) {
        rv_try_timer(true);
        rv_call(f, n, given, RV_NOWHERE);
        rv_try_timer(false);
        rv_attempts = NULL;
        rv_depth = a->depth;
        return RV_TRY_FINE;
    }
    rv_try_timer(false);
    rv_attempts = NULL;
    rv_depth = a->depth;
    rv_library_depth = a->library_depth;
    rv_stand_ins_back_to(a->set_aside);
    rv_section_depth = a->sections;
    rv_lines_close_to(a->lines);
    rv_tasks_cancel(a->tasks);
    if (rv_try_slow) return small ? RV_TRY_ENDLESS : RV_TRY_NOT_ALLOWED;
    /* Its own needs weren't met: these values were never meant for it. */
    if (rv_broke == RV_BROKE_NEEDS && rv_broke_depth == a->depth + 1) return RV_TRY_NOT_ALLOWED;
    if (rv_try_rule && rv_broke != RV_BROKE_PROMISE) return rv_try_strict ? RV_TRY_CRASHED : RV_TRY_WRONG_KIND;
    if (rv_broke != RV_BROKE_NOTHING) return RV_TRY_BROKEN;
    if (strstr(a->message, "divide by zero") || strstr(a->message, "no item at position") ||
        strstr(a->message, "kept calling itself"))
        return RV_TRY_CRASHED;
    return RV_TRY_WRONG_KIND;
}

static bool rv_try_fails(int outcome) { return outcome >= RV_TRY_BROKEN && outcome <= RV_TRY_ENDLESS; }

/* The nth way to make a value simpler, or false when there are no more. */
static bool rv_try_simpler(RV v, int nth, RV *out) {
    if (v.kind == RV_WHOLE) {
        int64_t i = v.as.i;
        int64_t ways[4] = {0, i / 2, i > 0 ? i - 1 : i + 1, i < 0 ? -i : i};
        if (i == 0 || nth >= 4) return false;
        *out = rv_whole(ways[nth]);
        return true;
    }
    if (v.kind == RV_BOOL) {
        *out = rv_bool(false);
        return nth == 0;
    }
    /* A long list or text: first keep only the first half, or the last. */
    bool is_long = v.kind == RV_TEXT ? v.as.t->len > RV_TRY_SHORT : v.as.l->len > RV_TRY_SHORT;
    if (is_long && nth < 2) {
        if (v.kind == RV_LIST) {
            int64_t half = v.as.l->len / 2;
            *out = rv_list_value(nth == 0 ? rv_list_part(v.as.l, 0, half) : rv_list_part(v.as.l, half, v.as.l->len - half));
            return true;
        }
        int64_t half = v.as.t->len / 2;
        while (((unsigned char)v.as.t->data[half] & 0xc0) == 0x80) half++;
        *out = nth == 0 ? rv_text_n(v.as.t->data, half) : rv_text_n(v.as.t->data + half, v.as.t->len - half);
        return true;
    }
    if (is_long) nth -= 2;
    if (v.kind == RV_TEXT) { /* leave out one character */
        int64_t at = 0;
        const char *data = v.as.t->data;
        for (int i = 0; i < nth && at < v.as.t->len; i++) {
            at++;
            while (at < v.as.t->len && ((unsigned char)data[at] & 0xc0) == 0x80) at++;
        }
        if (at >= v.as.t->len) return false;
        int64_t after = at + 1;
        while (after < v.as.t->len && ((unsigned char)data[after] & 0xc0) == 0x80) after++;
        RvBuf b;
        rv_buf_init(&b);
        rv_buf_add(&b, data, at);
        rv_buf_add(&b, data + after, v.as.t->len - after);
        *out = rv_buf_done(&b);
        return true;
    }
    /* A list: leave out one item, or make one simpler. */
    int64_t len = v.as.l->len;
    RV list = rv_list_of(0, NULL);
    if (nth < len) {
        for (int64_t i = 0; i < len; i++)
            if (i != nth) rv_list_push(list.as.l, rv_item(v.as.l, i));
        *out = list;
        return true;
    }
    int rest = nth - (int)len;
    if (len > 8 && rest-- == 0) { /* what most of them hold often doesn't matter */
        bool texts = rv_item(v.as.l, 0).kind == RV_TEXT;
        for (int64_t i = 0; i < len; i++) rv_list_push(list.as.l, texts ? rv_text("") : rv_whole(0));
        *out = list;
        return true;
    }
    for (int64_t i = 0; i < len; i++) {
        RV item;
        for (int way = 0; rv_try_simpler(rv_item(v.as.l, i), way, &item); way++) {
            if (rest-- > 0) continue;
            list = rv_list_value(rv_list_part(v.as.l, 0, len));
            rv_put(list.as.l, i, item);
            *out = list;
            return true;
        }
    }
    return false;
}

/* Two lists that have to be as long as each other get shorter only when the
 * same is left out of both. True when that worked. */
static bool rv_try_shorter_together(const char *name, RV f, int n, RV *values, bool small, int *runs) {
    int64_t len = -1;
    int alike = 0;
    for (int i = 0; i < n; i++) {
        if (values[i].kind != RV_LIST) continue;
        if (len < 0) len = values[i].as.l->len;
        if (values[i].as.l->len == len) alike++;
    }
    if (alike < 2) return false;
    int ways = (int)len + (len > RV_TRY_SHORT ? 2 : 0);
    for (int way = 0; way < ways; way++) {
        RV before[RV_TRY_MOST];
        for (int i = 0; i < n; i++) {
            before[i] = values[i];
            if (before[i].kind == RV_LIST && before[i].as.l->len == len) rv_try_simpler(before[i], way, &values[i]);
        }
        ++*runs;
        if (rv_try_fails(rv_try_once(name, f, n, values, small))) return true;
        for (int i = 0; i < n; i++) values[i] = before[i];
    }
    return false;
}

/* A test for any values that couldn't be tried has shown nothing. */
/* Does the function say that it takes this kind of value here? */
static bool rv_try_meant(int nth, int kind) {
    static const char *const words[] = {"number", "list of number", "text", "list of text", "bool"};
    const char *name, *said;
    int length;
    rv_try_param(nth, &name, &said, &length);
    return (int)strlen(words[kind]) == length && strncmp(said, words[kind], (size_t)length) == 0;
}

static void rv_try_gave_up(const char *title, RvWhere w, const char *why, const char *more) {
    rv_tests_failed++;
    printf("FAILED  %s\n        %s%s.\n", title, why, more);
    if (w.line > 0 && w.file < rv_file_count) printf("        --> %s, line %d\n", rv_files[w.file].name, w.line);
}

static void rv_try_promises(const char *name, RV f, int n, const char *params, bool promises, const char *why_not,
                            RvWhere w) {
    bool rule = name[0] == '"';
    if (rv_test_only && (rv_test_only[0] == '<' || !strstr(name, rv_test_only))) return;
    char title[300];
    if (rule) snprintf(title, sizeof title, "%.*s", (int)strlen(name) - 2, name + 1);
    else snprintf(title, sizeof title, promises ? "%s keeps its promises" : "%s works with what it needs", name);
    if (n > RV_TRY_MOST) why_not = "it takes more than 4 values";
    if (rule && why_not) {
        rv_try_gave_up(title, w, "a test for any values can only call what works things out, but ", why_not);
        return;
    }
    if (why_not) {
        printf("skipped %s: %s, so it isn't called with made-up values\n", title, why_not);
        return;
    }
    rv_try_name = title;
    rv_try_params = params;
    rv_try_strict = false;
    rv_try_rule = rule;
    rv_try_seed = 1;
#ifndef _WIN32
    signal(SIGALRM, rv_try_tick);
#endif
    double started = rv_now();
    RV values[RV_TRY_MOST];
    int kinds[RV_TRY_MOST] = {0};
    int ways = 1, chosen = -1, best = -1, best_good = -1;
    bool fits = false;
    static char always[1400]; /* one call, when it stops for every value of its kinds */
    always[0] = '\0';
    int most = RV_TRY_TIMES; /* the biggest values that don't take too long */
    for (int i = 0; i < n; i++) ways *= RV_TRY_KINDS;
    /* Nothing says what kind of value each parameter takes, so find the
     * first kinds that mostly work. */
    for (int way = 0; way < ways && chosen < 0 && rv_now() - started < 5; way++) {
        int good = 0, bad = 0;
        char seen[sizeof always] = "";
        for (int i = n - 1, rest = way; i >= 0; i--, rest /= RV_TRY_KINDS) kinds[i] = rest % RV_TRY_KINDS;
        bool said = true;
        for (int i = 0; rule && i < n; i++) said = said && rv_try_said(i, kinds[i]);
        if (!said) continue;
        for (int t = 0; t < 20; t++) {
            int size = t * 10 < most ? t * 10 : most;
            for (int i = 0; i < n; i++) values[i] = rv_try_make(kinds[i], size, 0);
            int outcome = rv_try_once(name, f, n, values, size < 10);
            if (rv_try_slow) most = size / 2;
            rv_try_slow = false;
            if (outcome == RV_TRY_FINE || rv_try_fails(outcome)) good++;
            if (outcome == RV_TRY_WRONG_KIND) bad++;
            if (outcome == RV_TRY_WRONG_KIND && !*seen)
                snprintf(seen, sizeof seen, "%s stopped: %s", rv_try_call, rv_try_attempt.message);
            if (outcome == RV_TRY_NOT_ALLOWED && !(rule && rv_broke_kind)) fits = true;
            if (outcome == RV_TRY_ENDLESS) break;
        }
        bool meant = good == 0 && bad > 0 && !*always;
        for (int i = 0; meant && i < n; i++) meant = rv_try_meant(i, kinds[i]);
        if (meant) memcpy(always, seen, sizeof seen);
        if (good > 0 && (rule ? bad == 0 : good >= bad)) chosen = way;
        if (rule && good + bad == 0 && fits) break;
        if (good + bad > 0 && good > best_good) {
            best = way;
            best_good = good;
        }
    }
    if (rule && chosen < 0 && best >= 0 && !(fits && best_good == 0)) {
        /* Nothing works every time, so the test is wrong for some values. */
        chosen = best;
        for (int i = n - 1, rest = best; i >= 0; i--, rest /= RV_TRY_KINDS) kinds[i] = rest % RV_TRY_KINDS;
    }
    rv_try_strict = rule;
    if (rule && chosen < 0) {
        rv_try_rule = false;
        if (fits) rv_try_gave_up(title, w, "none of the values I made up fit what it needs", "");
        else rv_try_gave_up(title, w, "I can only make up numbers, text, true or false, and lists of numbers or text", "");
        return;
    }
    if (chosen < 0) {
        if (*always) printf("skipped %s: it stopped for every value I made up. %s\n", title, always);
        else printf("skipped %s: I couldn't make up values that %s\n", title, fits ? "fit what it needs" : "it can work with");
        return;
    }
    int fine = 0;
    bool long_ones = true; /* until one of them takes too long */
    bool numbers = n > 0;
    for (int i = 0; i < n; i++) numbers = numbers && kinds[i] == RV_TRY_NUMBER;
    started = rv_now();
    for (int t = 0; t < RV_TRY_TIMES * 5 && fine < RV_TRY_TIMES && rv_now() - started < 3; t++) {
        int size = t % RV_TRY_TIMES < most ? t % RV_TRY_TIMES : most;
        int longer = long_ones ? rv_try_long(size) : 0;
        for (int i = 0; i < n; i++) values[i] = rv_try_make(kinds[i], size, longer);
        if (t == 0 && numbers) rv_try_example(name, n, values);
        int outcome = rv_try_once(name, f, n, values, size < 10);
        if (rv_try_slow && longer) long_ones = false;
        else if (rv_try_slow) most = size / 2;
        rv_try_slow = false;
        if (outcome == RV_TRY_FINE) fine++;
        if (n == 0 && outcome == RV_TRY_FINE) break;
        if (!rv_try_fails(outcome)) continue;
        /* Found one. Make the values simpler for as long as it still fails. */
        bool simpler = true, small = outcome == RV_TRY_ENDLESS;
        started = rv_now();
        for (int runs = 0; simpler && runs < 2000 && rv_now() - started < 5;) {
            simpler = rv_try_shorter_together(name, f, n, values, small, &runs);
            for (int i = 0; i < n && !simpler; i++) {
                RV before = values[i], next;
                for (int way = 0; !simpler && rv_try_simpler(before, way, &next); way++) {
                    if (rv_equal(before, next)) continue;
                    values[i] = next;
                    runs++;
                    if (rv_try_fails(rv_try_once(name, f, n, values, small))) simpler = true;
                    else values[i] = before;
                }
            }
        }
        outcome = rv_try_once(name, f, n, values, small);
        rv_tests_failed++;
        printf("FAILED  %s\n", title);
        rv_try_rule = false;
        if (rule) {
            printf("        when %s", rv_try_call);
            if (outcome == RV_TRY_ENDLESS) printf(", it was still running after a second");
            else if (outcome == RV_TRY_CRASHED) printf(", it stopped: %s", rv_try_attempt.message);
            else
                for (const char *p = rv_try_attempt.message; *p; p++) {
                    if (p == rv_try_attempt.message || p[-1] == '\n') fputs(p == rv_try_attempt.message ? ":\n        " : "        ", stdout);
                    fputc(*p, stdout);
                }
            fputc('\n', stdout);
            if (outcome != RV_TRY_BROKEN) printf("        If those values should never get there, say so with a needs line.\n");
        } else if (outcome == RV_TRY_CRASHED)
            printf("        %s stopped: %s\n        If it should never be called like that, say so with a needs line.\n",
                   rv_try_call, rv_try_attempt.message);
        else if (outcome == RV_TRY_ENDLESS)
            printf("        %s was still running after a second.\n        If it should never be called like that, say so with a needs line.\n",
                   rv_try_call);
        else
            printf("        called as %s\n        %s\n", rv_try_call, rv_try_attempt.message);
        RvWhere at = rv_your_line(rv_stopped_at);
        if (at.line <= 0 || outcome == RV_TRY_ENDLESS) at = w;
        if (at.line > 0 && at.file < rv_file_count) printf("        --> %s, line %d\n", rv_files[at.file].name, at.line);
        return;
    }
    rv_try_rule = false;
    if (rule && fine == 0) {
        rv_try_gave_up(title, w, "none of the values I made up fit what it needs", "");
        return;
    }
    rv_tests_passed++;
    if (rv_try_proved(name)) printf("ok      %s (proved for whole numbers)\n", title);
    else if (rule) printf("ok      %s (tried %d %s)\n", title, fine, fine == 1 ? "time" : "times");
    else printf("ok      %s (tried %d %s)\n", title, fine, fine == 1 ? "call" : "calls");
}
#endif

/* -------------------------------------------------------------- startup */

static void rv_setup(const RvFile *files, int count, int argc, char **argv) {
    /* Text is UTF-8, so the C library should know characters (for case
     * and patterns). Only LC_CTYPE: numbers still print with a dot. */
#ifndef RV_BOARD
    if (!setlocale(LC_CTYPE, "C.UTF-8")) setlocale(LC_CTYPE, "en_US.UTF-8");
#endif
    rv_argc = argc;
    rv_argv = argv;
    rv_files = files;
    rv_file_count = count;
    rv_started_at = rv_now();
#ifdef RV_BOARD
    return; /* printing goes straight out of the serial port, and there are no settings */
#endif
#ifdef RV_LIBRARY
    return; /* the output and the settings are the other program's */
#endif
#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
    /* Started with its output closed (`>&-`), the next file it opens would
     * take the output's place, and get everything that's printed. */
    for (int fd = 0; fd <= 2; fd++)
        if (fcntl(fd, F_GETFD) == -1 && errno == EBADF && open("/dev/null", O_RDWR) < 0) break;
#endif
    static char out_buffer[1 << 16];
    setvbuf(stdout, out_buffer, _IOFBF, sizeof out_buffer);
    if (getenv("ROVE_TIME")) atexit(rv_print_times);
    if (getenv("ROVE_TESTING")) {
        rv_testing = true;
        rv_test_only = getenv("ROVE_TEST_ONLY");
        if (rv_test_only && !*rv_test_only) rv_test_only = NULL;
    }
}

#ifdef RV_WEB
/* In a browser the program's top-level code runs when the page starts it,
 * then the page calls Rove functions as things happen. */
static void rv_web_start(const RvFile *files, int count, void (*program)(void)) {
    rv_setup(files, count, 0, NULL);
    volatile char top = 0;
    rv_stack_top = (char *)&top; /* only used to tell that the program has started */
    rv_web_enter();
    program();
    rv_tasks_end(0);
    rv_web_leave();
}
#endif

#ifdef RV_LIBRARY
static void (*rv_host_program)(void) = NULL;
static int rv_host_inside = 0;   /* calls from the other program going on, one in another */
static bool rv_host_away = false; /* its tasks have the turn */

/* Call a Rove function from the program that loaded this one: always on the
 * same thread, maybe while Rove code is calling that program. Gives back
 * false when it stopped, after saying why. `f` may be nothing: then it runs
 * the program's own lines. The values in argv aren't kept from the
 * collector, so they can only be numbers and the like. */
static bool __attribute__((noinline)) rv_host_call(RV f, int argc, RV *argv, RV *got) {
    volatile char top = 0;
    (void)top;
#ifdef RV_TASKS
    if (rv_host_away) {
        rv_host_away = false;
        rv_turn_back_first(true, &rv_program_runner);
    }
#endif
    if (rv_host_inside++ == 0) rv_stack_top = (char *)__builtin_frame_address(0) + 2 * sizeof(void *);
    /* One inside another is kept for the next time: this is called for every
     * node, every frame. */
    static RvAttempt *kept[32];
    int volatile level = rv_host_inside - 1;
    RvAttempt *made = level < 32 ? kept[level] : NULL;
    if (!made) {
        made = calloc(1, sizeof(RvAttempt));
        if (!made) rv_out_of_memory();
        if (level < 32) kept[level] = made;
    }
    RvAttempt *volatile a = made;
    a->outermost = true;
    a->outer = rv_attempts;
    a->depth = rv_depth;
    a->library_depth = rv_library_depth;
    a->set_aside = rv_set_aside_count;
    a->sections = rv_section_depth;
    a->lines = rv_open_lines;
    a->tasks = rv_task_mark();
    a->task = NULL;
    rv_attempts = a;
    bool volatile fine = false;
    if (setjmp(a->jump) == 0) {
        if (f.kind == RV_FUNC) {
            RV given = rv_call(f, argc, argv, RV_NOWHERE);
            if (got) *got = given;
        } else {
            rv_host_program();
        }
        fine = true;
    }
    rv_attempts = a->outer;
    if (!fine) {
        rv_depth = a->depth;
        rv_library_depth = a->library_depth;
        rv_stand_ins_back_to(a->set_aside);
        rv_section_depth = a->sections;
        rv_lines_close_to(a->lines);
        rv_tasks_cancel(a->tasks);
    }
    if (level >= 32) free(a);
    if (--rv_host_inside == 0) {
        rv_host_flush();
#ifdef RV_TASKS
        rv_host_away = rv_turn_away(); /* until the next call */
#endif
    }
    return fine;
}

/* Get ready, and run the program's own lines. */
static bool rv_host_start(const RvFile *files, int count, void (*program)(void)) {
    rv_setup(files, count, 0, NULL);
    rv_host_program = program;
    return rv_host_call(rv_nothing(), 0, NULL, NULL);
}
#endif

static void *rv_thread_main(void *program) {
    volatile char top = 0;
    rv_stack_top = (char *)&top + sizeof top;
    ((void (*)(void))program)();
    rv_tasks_end(0);
    return NULL;
}

/* Run the program on a thread with a big stack, so deep recursion stops
 * with a clear message instead of crashing. */
static int rv_run(void (*program)(void)) {
#if !defined(_WIN32) && !defined(RV_WEB) && !defined(RV_BOARD)
    pthread_attr_t attr;
    pthread_t thread;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, (size_t)1 << 30);
    if (pthread_create(&thread, &attr, rv_thread_main, (void *)program) == 0) pthread_join(thread, NULL);
    else rv_thread_main((void *)program);
#else
    rv_thread_main((void *)program);
#endif
    if (rv_testing) {
        /* For `rove test`, which adds up every file's tests. */
        printf("#rove-tests %d %d\n", rv_tests_passed, rv_tests_failed);
        return rv_out_end(rv_tests_failed ? 1 : 0);
    }
    return rv_out_end(0);
}
