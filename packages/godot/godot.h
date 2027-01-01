/* Rove inside Godot: the C between a Rove program and the game engine.
 *
 * Godot loads the program as a library, and the two talk through functions
 * Godot hands over by name. This file has the few of those Rove needs,
 * described in its own words, and keeps values on their way between the two
 * in a pile: Rove puts what goes to Godot on top, and takes what comes back
 * from the top. godot.rv is the only file that calls what's in here.
 *
 * Without RV_LIBRARY (a `rove test`, or the program on its own) there's no
 * Godot, and every call says so. */

#ifndef ROVE_GODOT_H
#define ROVE_GODOT_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The kinds of value Godot has, in its order. */
enum {
    GV_NIL, GV_BOOL, GV_INT, GV_FLOAT, GV_STRING, GV_VECTOR2, GV_VECTOR2I, GV_RECT2, GV_RECT2I, GV_VECTOR3,
    GV_VECTOR3I, GV_TRANSFORM2D, GV_VECTOR4, GV_VECTOR4I, GV_PLANE, GV_QUATERNION, GV_AABB, GV_BASIS,
    GV_TRANSFORM3D, GV_PROJECTION, GV_COLOR, GV_STRING_NAME, GV_NODE_PATH, GV_RID, GV_OBJECT, GV_CALLABLE,
    GV_SIGNAL, GV_DICTIONARY, GV_ARRAY, GV_PACKED_BYTES, GV_PACKED_COLORS = 37, GV_PACKED_VECTOR4, GV_KINDS
};

#ifndef RV_LIBRARY

static bool gd_inside(void) { return false; }
static bool gd_put(void) { return true; }
static void gd_put_number(double v) { (void)v; }
static void gd_put_kept(void *v) { (void)v; }
static void gd_put_call(int64_t id, void *of) { (void)id, (void)of; }
static bool gd_build(const char *kind, int64_t n) { (void)kind, (void)n; return false; }
static void gd_take_me(void) {}
static void gd_take(void) {}
static void gd_drop(int64_t n) { (void)n; }
static void *gd_keep(void) { return NULL; }
static void gd_let_go(void *kept) { (void)kept; }
static int64_t gd_call(const char *method, int64_t n) { (void)method, (void)n; return -1; }
static bool gd_get(const char *name) { (void)name; return false; }
static bool gd_set(const char *name) { (void)name; return false; }
static bool gd_the(const char *name) { (void)name; return false; }
static const char *gd_kind_name(void) { return "nothing"; }
static const char *gd_wanted(void) { return ""; }
static int64_t gd_which(void) { return 0; }
static bool gd_is_object(void) { return false; }
static bool gd_is_gone(void) { return false; }
static int64_t gd_class(const char *name, const char *parent, int64_t does) {
    static bool said = false;
    if (!said && !rv_testing) fprintf(stderr, "%s is a kind of node for Godot, and this isn't Godot. Build it with: rove build FILE.rv --godot\n", name);
    said = true;
    (void)parent, (void)does;
    return 0;
}
static void gd_class_setting(int64_t c, const char *name, int64_t hint, const char *hints) { (void)c, (void)name, (void)hint, (void)hints; }
static void gd_class_signal(int64_t c, const char *name) { (void)c, (void)name; }
static void gd_class_method(int64_t c, const char *name) { (void)c, (void)name; }

#else /* inside Godot */

#include <stdio.h>
#ifdef _WIN32
/* The few things needed from Windows, in its own names, without its big
 * header, whose words could be yours too. */
typedef struct { void *p; } GdLock;
#define GD_LOCK {0}
__declspec(dllimport) void __stdcall AcquireSRWLockExclusive(void *lock);
__declspec(dllimport) void __stdcall ReleaseSRWLockExclusive(void *lock);
__declspec(dllimport) unsigned long __stdcall GetCurrentThreadId(void);
typedef unsigned long GdThread;
#define gd_lock(l) AcquireSRWLockExclusive(l)
#define gd_unlock(l) ReleaseSRWLockExclusive(l)
#define gd_this_thread() GetCurrentThreadId()
#else
#include <pthread.h>
typedef pthread_mutex_t GdLock;
#define GD_LOCK PTHREAD_MUTEX_INITIALIZER
typedef pthread_t GdThread;
#define gd_lock(l) pthread_mutex_lock(l)
#define gd_unlock(l) pthread_mutex_unlock(l)
#define gd_this_thread() pthread_self()
#endif

#if defined(_WIN32)
#define GD_OUT __declspec(dllexport)
#else
#define GD_OUT __attribute__((visibility("default")))
#endif

/* Before each call to C, a program writes out what it printed. Here that's
 * Godot's work, and the calls are many. */
#define fflush(file) 0

/* Any Godot value. They take 24 bytes, or 40 when Godot is built with
 * bigger numbers. */
typedef struct { _Alignas(8) char bytes[40]; } GdValue;
typedef struct { _Alignas(8) char bytes[8]; } GdName; /* a name or a text of Godot's */
typedef struct { int error, argument, expected; } GdTrouble;
typedef void (*GdFunction)(void);

typedef struct {
    int type;
    void *name, *class_name;
    uint32_t hint;
    void *hint_string;
    uint32_t usage;
} GdProperty;

typedef struct {
    void *name, *data;
    void (*call)(void *data, void *self, const void *const *args, int64_t n, void *out, GdTrouble *trouble);
    void (*typed_call)(void *data, void *self, const void *const *args, void *out);
    uint32_t flags;
    uint8_t gives_back;
    GdProperty *given;
    int given_detail;
    uint32_t count;
    GdProperty *takes;
    int *takes_details;
    uint32_t default_count;
    void **defaults;
} GdMethod;

typedef struct {
    uint8_t is_virtual, is_abstract, is_exposed, is_runtime;
    const void *icon;
    uint8_t (*set)(void *self, const void *name, const void *value);
    uint8_t (*get)(void *self, const void *name, void *out);
    void *list_properties, *free_properties, *can_revert, *get_revert, *validate, *notification, *to_text, *reference, *unreference;
    void *(*create)(void *of, uint8_t notify);
    void (*free_instance)(void *of, void *self);
    void *(*create_again)(void *of, void *object);
    void *get_virtual;
    void *(*find_virtual)(void *of, const void *name, uint32_t hash);
    void (*call_virtual)(void *self, const void *name, void *which, const void *const *args, void *out);
    void *of;
} GdClassInfo;

typedef struct {
    void *data, *token;
    uint64_t object;
    void (*call)(void *data, const void *const *args, int64_t n, void *out, GdTrouble *trouble);
    void *is_valid;
    void (*free_data)(void *data);
    void *hash, *equal, *less, *to_text, *count;
} GdCallable;

typedef struct {
    int level;
    void *data;
    void (*start)(void *data, int level);
    void (*end)(void *data, int level);
} GdStart;

/* What Godot hands over. */
static void *gd_library;
static GdThread gd_thread;
static struct {
    void (*value_copy)(void *to, const void *from);
    void (*value_nil)(void *to);
    void (*value_drop)(void *v);
    int (*value_type)(const void *v);
    void (*value_call)(void *self, const void *method, const void *const *args, int64_t n, void *out, GdTrouble *trouble);
    void (*value_make)(int type, void *out, const void *const *args, int32_t n, GdTrouble *trouble);
    void (*value_get)(const void *self, const void *name, void *out, uint8_t *fine);
    void (*value_set)(void *self, const void *name, const void *value, uint8_t *fine);
    void (*value_get_at)(const void *self, int64_t i, void *out, uint8_t *fine, uint8_t *past);
    void (*value_set_key)(void *self, const void *key, const void *value, uint8_t *fine);
    void (*value_words)(const void *self, void *text);
    uint64_t (*value_object_id)(const void *self);
    void (*(*from_type)(int type))(void *value, void *typed);
    void (*(*to_type)(int type))(void *typed, void *value);
    void (*(*dropper)(int type))(void *typed);
    void (*name_make)(void *out, const char *words);
    void (*text_make)(void *out, const char *words, int64_t size);
    int64_t (*text_read)(const void *text, char *out, int64_t most);
    void *(*singleton)(const void *name);
    void *(*construct)(const void *class_name);
    void (*set_instance)(void *object, const void *class_name, void *self);
    uint64_t (*object_id)(const void *object);
    void *(*object_at)(uint64_t id);
    void *(*reference_object)(const void *reference);
    void (*add_class)(void *library, const void *name, const void *parent, const GdClassInfo *info);
    void (*add_method)(void *library, const void *class_name, const GdMethod *method);
    void (*add_property)(void *library, const void *class_name, const GdProperty *p, const void *set, const void *get);
    void (*add_signal)(void *library, const void *class_name, const void *name, const GdProperty *takes, int64_t n);
    void (*remove_class)(void *library, const void *name);
    void (*make_callable)(void *out, GdCallable *info);
    void (*say_error)(const char *what, const char *function, const char *file, int32_t line, uint8_t tell_editor);
    void *(*utility)(const void *name, int64_t hash);
} gd;
static void (*gd_print_line)(void *out, const void *const *args, int count);

/* ---- Names: Godot's are made once and kept ---- */

typedef struct { char *words; GdName *name; } GdKnown;
static GdLock gd_names_lock = GD_LOCK;
static GdKnown *gd_names = NULL;
static size_t gd_names_size = 0, gd_names_count = 0;

static size_t gd_name_place(const char *words) {
    uint64_t h = 14695981039346656037ull;
    for (const char *p = words; *p; p++) h = (h ^ (unsigned char)*p) * 1099511628211ull;
    size_t i = (size_t)h & (gd_names_size - 1);
    while (gd_names[i].words && strcmp(gd_names[i].words, words) != 0) i = (i + 1) & (gd_names_size - 1);
    return i;
}

/* A name for good. */
static void *gd_own_name(const char *words) {
    GdName *name = calloc(1, sizeof(GdName));
    gd.name_make(name, words);
    return name;
}

static void *gd_name_of(const char *words) {
    /* A name written in the program is the same text each time. */
    static __thread struct { const char *at, *words; void *name; } last[256];
    unsigned quick = (unsigned)((uintptr_t)words >> 4) & 255;
    if (last[quick].at == words && strcmp(last[quick].words, words) == 0) return last[quick].name;
    gd_lock(&gd_names_lock);
    if (gd_names_count * 2 >= gd_names_size) {
        GdKnown *old = gd_names;
        size_t n = gd_names_size;
        gd_names_size = n ? n * 2 : 256;
        gd_names = calloc(gd_names_size, sizeof(GdKnown));
        for (size_t i = 0; i < n; i++)
            if (old[i].words) gd_names[gd_name_place(old[i].words)] = old[i];
        free(old);
    }
    size_t i = gd_name_place(words);
    if (!gd_names[i].words) {
        gd_names[i].words = strdup(words);
        gd_names[i].name = gd_own_name(words);
        gd_names_count++;
    }
    void *name = gd_names[i].name;
    last[quick].at = words;
    last[quick].words = gd_names[i].words;
    last[quick].name = name;
    gd_unlock(&gd_names_lock);
    return name;
}

static bool gd_same_name(const void *a, const void *b) { return *(void *const *)a == *(void *const *)b; }

/* ---- The pile: one for each thread, as scenes load on others ---- */

static __thread GdValue *gd_pile = NULL;
static __thread int64_t gd_high = 0, gd_room = 0;
static __thread GdTrouble gd_trouble;
static int64_t gd_call(const char *method, int64_t n);
static __thread char *gd_words = NULL;
static __thread size_t gd_words_room = 0;

static GdValue *gd_push(void) {
    if (gd_high == gd_room) {
        gd_room = gd_room ? gd_room * 2 : 64;
        gd_pile = realloc(gd_pile, (size_t)gd_room * sizeof(GdValue));
    }
    return &gd_pile[gd_high++];
}
static GdValue *gd_top(void) { return &gd_pile[gd_high - 1]; }

static void gd_down_to(int64_t height) {
    while (gd_high > height) {
        GdValue v = gd_pile[--gd_high]; /* dropping one may bring Rove back in here */
        gd.value_drop(&v);
    }
}
static void gd_drop(int64_t n) { gd_down_to(gd_high - n); }

/* One more of the value at this height. */
static void gd_push_again(int64_t at) {
    GdValue *to = gd_push();
    gd.value_copy(to, &gd_pile[at]);
}

/* A value on top, from one of Godot's own types. */
static void gd_push_typed(int type, void *typed) { gd.from_type(type)(gd_push(), typed); }

static bool gd_inside(void) { return gd_this_thread() == gd_thread; }
static void gd_put_nothing(void) { gd.value_nil(gd_push()); }
static void gd_put_bool(bool v) { uint8_t b = v; gd_push_typed(GV_BOOL, &b); }
static void gd_put_whole(int64_t v) { gd_push_typed(GV_INT, &v); }
static void gd_put_number(double v) { gd_push_typed(GV_FLOAT, &v); }
static void gd_put_text(const char *v, int64_t size) {
    GdName text;
    gd.text_make(&text, v, size);
    gd_push_typed(GV_STRING, &text);
    gd.dropper(GV_STRING)(&text);
}
static void gd_put_kept(void *v) { gd.value_copy(gd_push(), v); }

/* How many numbers a kind of value is made of, and whether they're whole. */
static int gd_numbers(int type, bool *whole) {
    *whole = type == GV_VECTOR2I || type == GV_VECTOR3I || type == GV_VECTOR4I || type == GV_RECT2I;
    switch (type) {
    case GV_VECTOR2: case GV_VECTOR2I: return 2;
    case GV_VECTOR3: case GV_VECTOR3I: return 3;
    case GV_VECTOR4: case GV_VECTOR4I: case GV_RECT2: case GV_RECT2I: case GV_PLANE: case GV_QUATERNION: case GV_COLOR: return 4;
    case GV_AABB: return 6;
    default: return 0;
    }
}

/* The numbers in a value, as in [1, 2, 3]. Gives back how many. */
static int gd_read_numbers(const void *value, double *out) {
    union { float f[12]; int32_t i[12]; } parts;
    bool whole;
    int type = gd.value_type(value), n = gd_numbers(type, &whole);
    if (!n) return 0;
    gd.to_type(type)(&parts, (void *)value);
    for (int k = 0; k < n; k++) out[k] = whole ? parts.i[k] : parts.f[k];
    return n;
}

static void gd_push_numbers(int type, const double *v) {
    union { float f[12]; int32_t i[12]; } parts;
    bool whole;
    int n = gd_numbers(type, &whole);
    for (int k = 0; k < n; k++) {
        if (whole) parts.i[k] = (int32_t)v[k];
        else parts.f[k] = (float)v[k];
    }
    gd_push_typed(type, &parts);
}

static bool gd_make(int type, const void *const *args, int n, GdValue *out) {
    GdTrouble trouble = {0};
    gd.value_make(type, out, args, n, &trouble);
    return trouble.error == 0;
}

/* The top `n` become a list. */
static void gd_put_list(int64_t n) {
    GdValue list, nothing;
    GdTrouble trouble;
    gd_make(GV_ARRAY, NULL, 0, &list);
    for (int64_t k = 0; k < n; k++) {
        const void *args[] = {&gd_pile[gd_high - n + k]};
        gd.value_call(&list, gd_name_of("append"), args, 1, &nothing, &trouble);
        gd.value_drop(&nothing);
    }
    gd_drop(n);
    *gd_push() = list;
}

/* The top `n` pairs, each a key and then its value, become a dictionary. */
static void gd_put_dict(int64_t n) {
    GdValue dict;
    gd_make(GV_DICTIONARY, NULL, 0, &dict);
    for (int64_t k = 0; k < n; k++) {
        uint8_t fine;
        GdValue *pair = &gd_pile[gd_high - 2 * (n - k)];
        gd.value_set_key(&dict, pair, pair + 1, &fine);
    }
    gd_drop(2 * n);
    *gd_push() = dict;
}

/* Turn a value into another kind, where that makes sense. */
static bool gd_fit(GdValue *v, int type) {
    int have = gd.value_type(v);
    if (have == type) return true;
    /* Text is a name or a path too, but never a number. */
    bool words = have == GV_STRING || have == GV_STRING_NAME || have == GV_NODE_PATH;
    if (words != (type == GV_STRING || type == GV_STRING_NAME || type == GV_NODE_PATH)) return false;
    double parts[12] = {0};
    bool whole;
    int n = gd_read_numbers(v, parts), want = gd_numbers(type, &whole);
    GdValue made;
    if (!n && have == GV_ARRAY && want) { /* six numbers, for an AABB */
        for (int k = 0; k < want; k++) {
            GdValue item;
            uint8_t fine, past;
            gd.value_get_at(v, k, &item, &fine, &past);
            if (!fine || past) return false;
            int is = gd.value_type(&item);
            int64_t w = 0;
            if (is == GV_INT) gd.to_type(GV_INT)(&w, &item), parts[k] = (double)w;
            else if (is == GV_FLOAT) gd.to_type(GV_FLOAT)(&parts[k], &item);
            gd.value_drop(&item);
            if (is != GV_INT && is != GV_FLOAT) return false;
        }
        n = want;
    }
    if (n && want) {
        if (type == GV_COLOR && n == 3) parts[3] = 1;
        else if (n != want) return false;
        gd_push_numbers(type, parts);
        made = gd_pile[--gd_high];
    } else if (n && type == GV_ARRAY) {
        int64_t at = gd_high;
        GdTrouble trouble;
        gd_make(GV_ARRAY, NULL, 0, &made);
        for (int k = 0; k < n; k++) {
            GdValue nothing;
            gd_put_number(parts[k]);
            const void *args[] = {gd_top()};
            gd.value_call(&made, gd_name_of("append"), args, 1, &nothing, &trouble);
            gd.value_drop(&nothing);
        }
        gd_down_to(at);
    } else if (n && type >= GV_PACKED_BYTES && type < GV_KINDS) {
        GdValue list = *v, copy;
        gd.value_copy(&copy, &list);
        bool fine = gd_fit(&copy, GV_ARRAY);
        const void *args[] = {&copy};
        fine = fine && gd_make(type, args, 1, &made);
        gd.value_drop(&copy);
        if (!fine) return false;
    } else {
        const void *args[] = {v};
        if (type <= GV_NIL || type >= GV_KINDS || !gd_make(type, args, 1, &made)) return false;
    }
    gd.value_drop(v);
    *v = made;
    return true;
}

static const char *const gd_kind_names[GV_KINDS] = {
    "nothing", "true or false", "a whole number", "a number", "text", "Vector2", "Vector2i", "Rect2", "Rect2i", "Vector3",
    "Vector3i", "Transform2D", "Vector4", "Vector4i", "Plane", "Quaternion", "AABB", "Basis",
    "Transform3D", "Projection", "Color", "text", "NodePath", "RID", "a Godot object", "a function",
    "a signal", "a dictionary", "a list", "PackedByteArray", "PackedInt32Array", "PackedInt64Array", "PackedFloat32Array",
    "PackedFloat64Array", "PackedStringArray", "PackedVector2Array", "PackedVector3Array", "PackedColorArray",
    "PackedVector4Array"};

/* A value of the kind called `kind`, made from the top `n`, which go. */
static bool gd_build(const char *kind, int64_t n) {
    const void *args[16];
    GdValue made;
    for (int t = GV_VECTOR2; t < GV_KINDS; t++) {
        if (strcmp(gd_kind_names[t], kind) != 0 || n > 16) continue;
        for (int64_t k = 0; k < n; k++) args[k] = &gd_pile[gd_high - n + k];
        if (!gd_make(t, args, (int)n, &made)) break;
        gd_drop(n);
        *gd_push() = made;
        return true;
    }
    gd_drop(n);
    return false;
}

static const char *gd_read_text(const void *text) {
    size_t n = (size_t)gd.text_read(text, NULL, 0);
    if (n + 1 > gd_words_room) gd_words = realloc(gd_words, gd_words_room = n + 256);
    gd.text_read(text, gd_words, (int64_t)n);
    gd_words[n] = 0;
    return gd_words;
}

/* ---- Values Rove holds on to ---- */

typedef struct GdKept {
    GdValue value; /* first, so a pointer to one is a pointer to the other */
    struct GdKept *before, *after;
} GdKept;
static GdKept *gd_all_kept = NULL;
static GdKept *gd_dropped = NULL; /* let go of by the collector, which may be in the middle of anything */

static void *gd_keep(void) {
    GdKept *kept = malloc(sizeof(GdKept));
    kept->value = gd_pile[--gd_high];
    kept->before = NULL;
    kept->after = gd_all_kept;
    if (gd_all_kept) gd_all_kept->before = kept;
    gd_all_kept = kept;
    return kept;
}
static void gd_let_go(void *value) {
    GdKept *kept = value;
    if (kept->before) kept->before->after = kept->after;
    else gd_all_kept = kept->after;
    if (kept->after) kept->after->before = kept->before;
    kept->after = gd_dropped;
    gd_dropped = kept;
}
static void gd_tidy(void) {
    while (gd_dropped) {
        GdKept *kept = gd_dropped;
        gd_dropped = kept->after;
        gd.value_drop(&kept->value);
        free(kept);
    }
}

/* ---- Node kinds ---- */

enum { GD_READY, GD_FRAME, GD_PHYSICS, GD_INPUT, GD_UNHANDLED, GD_DRAW, GD_ENTER, GD_LEAVE, GD_GUI, GD_FORCES, GD_VIRTUALS,
       GD_METHOD = 20, GD_FUNCTION, GD_GONE, GD_FORGET };
static const char *const gd_virtual_names[GD_VIRTUALS] = {"_ready", "_process", "_physics_process", "_input", "_unhandled_input",
    "_draw", "_enter_tree", "_exit_tree", "_gui_input", "_integrate_forces"};
static void *gd_virtuals[GD_VIRTUALS];

typedef struct GdClass {
    void *name, *parent;
    int64_t number, does; /* a bit for each of the functions above it has */
    int settings;
    void **setting_names;
    GdValue *setting_first;
    struct GdClass *next;
} GdClass;
typedef struct { GdClass *of; void *name; } GdMethodData;
static GdClass *gd_classes = NULL;
static int64_t gd_class_count = 0;

typedef struct {
    GdClass *of;
    void *object;
    uint64_t id;
    int64_t slot;
    GdValue *settings;
    RV rove; /* what Rove holds it in, once it knows it. `mine` keeps that alive */
} GdNode;
static int64_t gd_slots = 0;

/* Nodes by their object's number, so a node found in the scene is known to
 * be one of Rove's. Scenes load on other threads too. */
static GdLock gd_nodes_lock = GD_LOCK;
static GdNode **gd_nodes = NULL;
static size_t gd_nodes_size = 0, gd_nodes_count = 0;
/* What Rove hasn't heard of yet: freed nodes, by slot, and functions of
 * signals that are gone, as less than 0. */
static int64_t *gd_gone = NULL;
static size_t gd_gone_count = 0, gd_gone_room = 0;

static size_t gd_node_place(uint64_t id) {
    size_t i = (size_t)(id * 11400714819323198485ull >> 20) & (gd_nodes_size - 1);
    while (gd_nodes[i] && gd_nodes[i]->id != id) i = (i + 1) & (gd_nodes_size - 1);
    return i;
}
static void gd_nodes_fill(size_t size) {
    GdNode **old = gd_nodes;
    size_t n = gd_nodes_size;
    gd_nodes_size = size;
    gd_nodes = calloc(size, sizeof(GdNode *));
    for (size_t i = 0; i < n; i++)
        if (old[i]) gd_nodes[gd_node_place(old[i]->id)] = old[i];
    free(old);
}
static void gd_node_add(GdNode *node) {
    gd_lock(&gd_nodes_lock);
    node->slot = ++gd_slots;
    if (gd_nodes_count * 2 >= gd_nodes_size) gd_nodes_fill(gd_nodes_size ? gd_nodes_size * 2 : 256);
    gd_nodes[gd_node_place(node->id)] = node;
    gd_nodes_count++;
    gd_unlock(&gd_nodes_lock);
}
static void gd_note_gone(int64_t what) { /* with gd_nodes_lock */
    if (gd_gone_count == gd_gone_room) {
        gd_gone_room = gd_gone_room ? gd_gone_room * 2 : 64;
        gd_gone = realloc(gd_gone, gd_gone_room * sizeof(int64_t));
    }
    gd_gone[gd_gone_count++] = what;
}
static void gd_node_remove(GdNode *node) {
    gd_lock(&gd_nodes_lock);
    size_t i = gd_node_place(node->id), mask = gd_nodes_size - 1;
    gd_nodes[i] = NULL;
    gd_nodes_count--;
    for (size_t k = (i + 1) & mask; gd_nodes[k]; k = (k + 1) & mask) { /* the ones after it may have wanted its place */
        GdNode *moved = gd_nodes[k];
        gd_nodes[k] = NULL;
        gd_nodes[gd_node_place(moved->id)] = moved;
    }
    gd_note_gone(node->slot);
    gd_unlock(&gd_nodes_lock);
}

/* If the top is a node of a kind made in Rove: that. */
static GdNode *gd_own_node(void) {
    if (gd.value_type(gd_top()) != GV_OBJECT || !gd_nodes_size) return NULL;
    uint64_t id = gd.value_object_id(gd_top());
    gd_lock(&gd_nodes_lock);
    GdNode *node = gd_nodes[gd_node_place(id)];
    gd_unlock(&gd_nodes_lock);
    return node;
}

static int gd_kind(void) {
    int type = gd.value_type(gd_top());
    return type == GV_OBJECT && !gd.value_object_id(gd_top()) ? GV_NIL : type; /* an object that is no object */
}

/* ---- Values to and from Rove ---- */

/* One goes from Rove to here, or back, in this variable of godot.rv's. */
static RV g_godot__hand;
static RV g_godot__mine;      /* the nodes Rove knows, by slot */
static RvType T_godot__Thing; /* what Rove holds something of Godot's in */

static bool gd_put_value(RV v, int deep) {
    if (deep > 60) return false; /* a list in itself */
    switch (v.kind) {
    case RV_NOTHING: gd_put_nothing(); return true;
    case RV_BOOL: gd_put_bool(v.as.b); return true;
    case RV_WHOLE: gd_put_whole(v.as.i); return true;
    case RV_DECIMAL: gd_put_number(v.as.d); return true;
    case RV_TEXT: gd_put_text(v.as.t->data, v.as.t->len); return true;
    case RV_LIST: {
        int64_t n = v.as.l->len;
        bool numbers = n >= 2 && n <= 4;
        double parts[4];
        for (int64_t i = 0; i < n && numbers; i++) {
            RV item = rv_list_at(v, i);
            numbers = rv_is_number(item);
            if (numbers) parts[i] = rv_as_double(item);
        }
        if (numbers) {
            /* Two, three or four numbers are a place, a size or a colour far
             * more often than a list, so they become that. Where Godot wants
             * something else, gd_fit turns it into that. */
            gd_push_numbers(n == 2 ? GV_VECTOR2 : n == 3 ? GV_VECTOR3 : GV_COLOR, parts);
            return true;
        }
        for (int64_t i = 0; i < n; i++)
            if (!gd_put_value(rv_list_at(v, i), deep + 1)) return false;
        gd_put_list(n);
        return true;
    }
    case RV_DICT: {
        int64_t n = 0;
        for (int64_t i = 0; i < v.as.dict->len; i++) {
            if (v.as.dict->values[i].kind == RV_UNSET) continue;
            if (!gd_put_value(v.as.dict->keys[i], deep + 1) || !gd_put_value(v.as.dict->values[i], deep + 1)) return false;
            n++;
        }
        gd_put_dict(n);
        return true;
    }
    case RV_RECORD:
        if (v.as.r->type != &T_godot__Thing) return false;
        gd_put_kept(rv_c_pointer(v.as.r->fields[0], "a Thing", RV_NOWHERE));
        return true;
    default: return false;
    }
}
/* What's in the hand goes on the pile. False when Godot can't have it. */
static bool gd_put(void) {
    int64_t floor = gd_high;
    if (gd_put_value(g_godot__hand, 0)) return true;
    gd_down_to(floor);
    return false;
}

/* The top, as a value of Rove's. It goes. */
static RV gd_take_value(void) {
    int type = gd_kind();
    RV v = rv_nothing();
    double parts[12];
    int n;
    switch (type) {
    case GV_NIL: break;
    case GV_BOOL: { uint8_t b; gd.to_type(type)(&b, gd_top()); v = rv_bool(b); break; }
    case GV_INT: { int64_t w; gd.to_type(type)(&w, gd_top()); v = rv_whole(w); break; }
    case GV_FLOAT: { double d; gd.to_type(type)(&d, gd_top()); v = rv_decimal(d); break; }
    case GV_STRING: case GV_STRING_NAME: case GV_NODE_PATH: {
        GdName text;
        gd.value_words(gd_top(), &text);
        size_t size = (size_t)gd.text_read(&text, NULL, 0);
        v = rv_text_n(gd_read_text(&text), (int64_t)size);
        gd.dropper(GV_STRING)(&text);
        break;
    }
    case GV_DICTIONARY: {
        RvDict *d = rv_dict_new(0);
        v = rv_dict_value(d);
        int64_t at = gd_high - 1;
        gd_push_again(at);
        gd_call("keys", 0);
        RV keys = gd_take_value();
        gd_push_again(at);
        gd_call("values", 0);
        RV values = gd_take_value();
        for (int64_t i = 0; i < keys.as.l->len; i++) {
            RV key = rv_list_at(keys, i);
            if (key.kind != RV_TEXT && key.kind != RV_WHOLE && key.kind != RV_DECIMAL && key.kind != RV_BOOL) key = rv_to_text(key);
            rv_dict_put(d, key, rv_list_at(values, i));
        }
        break;
    }
    case GV_TRANSFORM2D: case GV_BASIS: case GV_TRANSFORM3D: case GV_PROJECTION: case GV_RID: case GV_OBJECT:
    case GV_CALLABLE: case GV_SIGNAL: {
        GdNode *own = gd_own_node();
        if (own && own->rove.kind == RV_RECORD) {
            v = own->rove;
            break;
        }
        RV fields[] = {rv_from_c_owned(gd_keep(), gd_let_go), rv_dict_value(rv_dict_new(0)), rv_whole(own ? own->slot : 0)};
        v = rv_record_new(&T_godot__Thing, fields, RV_NOWHERE);
        if (own) {
            own->rove = v;
            rv_dict_put(g_godot__mine.as.dict, rv_whole(own->slot), v);
        }
        return v;
    }
    default:
        n = gd_read_numbers(gd_top(), parts);
        if (n) {
            RV items[12];
            for (int i = 0; i < n; i++) items[i] = rv_decimal(parts[i]);
            v = rv_list_of(n, items);
            break;
        }
        /* One of the kinds of list. */
        int64_t at = gd_high - 1;
        gd_push_again(at);
        int64_t size = gd_call("size", 0) == 0 && gd_kind() == GV_INT ? gd_take_value().as.i : (gd_drop(1), 0);
        v = rv_list_of(0, NULL);
        for (int64_t i = 0; i < size; i++) {
            uint8_t fine = 0, past = 0;
            GdValue item;
            gd.value_get_at(&gd_pile[at], i, &item, &fine, &past);
            *gd_push() = item;
            rv_list_push(v.as.l, gd_take_value());
        }
    }
    gd_drop(1);
    return v;
}
static void gd_take(void) { g_godot__hand = gd_take_value(); }

/* ---- Into Rove ---- */

static GdNode *gd_me = NULL; /* the node the event is about */
static void gd_take_me(void) {
    if (gd_me->rove.kind == RV_RECORD) {
        g_godot__hand = gd_me->rove;
        return;
    }
    gd_push_typed(GV_OBJECT, &gd_me->object);
    gd_take();
}

static RV g_godot__event; /* the function in godot.rv that hears of everything */

/* Tell Rove that something happened, with the values given to it on the
 * pile. What the Rove function gives back goes into `out`, if there is one. */
static void gd_event(int what, GdNode *node, int64_t which, int64_t n, int64_t floor, void *out) {
    while (gd_gone_count) {
        gd_lock(&gd_nodes_lock);
        int64_t slot_gone = gd_gone[--gd_gone_count];
        gd_unlock(&gd_nodes_lock);
        RV argv[] = {rv_whole(slot_gone < 0 ? GD_FORGET : GD_GONE), rv_whole(slot_gone < 0 ? -slot_gone : slot_gone), rv_whole(0), rv_whole(0), rv_bool(false)};
        rv_host_call(g_godot__event, 5, argv, NULL);
    }
    RV argv[] = {rv_whole(what), rv_whole(node ? node->slot : 0), rv_whole(which), rv_whole(n), rv_bool(out != NULL)};
    gd_me = node;
    bool fine = rv_host_call(g_godot__event, 5, argv, NULL);
    if (fine && out && gd_high > floor) gd.value_copy(out, gd_top());
    gd_down_to(floor);
    if (!rv_host_inside) gd_tidy();
}

static bool gd_right_thread(const char *what) {
    if (gd_inside()) return true;
    gd.say_error("Rove only runs on the game's main thread, and this was called from another.", what, "", 0, 1);
    return false;
}

static void gd_give_args(const void *const *args, int64_t n) {
    for (int64_t i = 0; i < n; i++) gd.value_copy(gd_push(), args[i]);
}

static void gd_call_virtual(void *self, const void *name, void *which, const void *const *args, void *out) {
    (void)name, (void)out;
    GdNode *node = self;
    int what = (int)((char *)which - (char *)gd_virtuals) / (int)sizeof(void *);
    if (!node || !gd_right_thread(gd_virtual_names[what])) return;
    int64_t floor = gd_high, n = 0;
    if (what == GD_FRAME || what == GD_PHYSICS) {
        gd_put_number(*(const double *)args[0]);
        n = 1;
    } else if (what == GD_INPUT || what == GD_UNHANDLED || what == GD_GUI) {
        void *object = gd.reference_object(args[0]);
        gd_push_typed(GV_OBJECT, &object);
        n = 1;
    } else if (what == GD_FORCES) {
        void *object = *(void *const *)args[0];
        gd_push_typed(GV_OBJECT, &object);
        n = 1;
    }
    gd_event(what, node, node->of->number, n, floor, NULL);
}

static void *gd_find_virtual(void *of, const void *name, uint32_t hash) {
    (void)hash;
    GdClass *c = of;
    for (int i = 0; i < GD_VIRTUALS; i++)
        if ((c->does >> i & 1) && gd_same_name(name, &gd_virtuals[i])) return &gd_virtuals[i];
    return NULL;
}

static void *gd_start_node(GdClass *c, void *object) {
    GdNode *node = calloc(1, sizeof(GdNode));
    node->of = c;
    node->object = object;
    node->id = gd.object_id(object);
    node->settings = calloc((size_t)c->settings + 1, sizeof(GdValue));
    for (int i = 0; i < c->settings; i++) gd.value_copy(&node->settings[i], &c->setting_first[i]);
    gd_node_add(node);
    return node;
}
static void *gd_create(void *of, uint8_t notify) {
    GdClass *c = of;
    void *object = gd.construct(c->parent);
    gd.set_instance(object, c->name, gd_start_node(c, object));
    if (notify) { /* NOTIFICATION_POSTINITIALIZE */
        GdValue self, what, nothing;
        GdTrouble trouble;
        int64_t zero = 0;
        gd.from_type(GV_OBJECT)(&self, &object);
        gd.from_type(GV_INT)(&what, &zero);
        const void *args[] = {&what};
        gd.value_call(&self, gd_name_of("notification"), args, 1, &nothing, &trouble);
        gd.value_drop(&nothing);
        gd.value_drop(&self);
    }
    return object;
}
static void *gd_create_again(void *of, void *object) { return gd_start_node(of, object); }
static void gd_free_node(void *of, void *self) {
    (void)of;
    GdNode *node = self;
    if (!node) return;
    gd_node_remove(node);
    for (int i = 0; i < node->of->settings; i++) gd.value_drop(&node->settings[i]);
    free(node->settings);
    free(node);
}

/* Settings are asked for by name, so they need no functions of their own.
 * Each belongs to the class itself, in Godot's list of properties, and is
 * read and written through these two. */
static uint8_t gd_setting_set(void *self, const void *name, const void *value) {
    GdNode *node = self;
    for (int i = 0; i < node->of->settings; i++)
        if (gd_same_name(name, node->of->setting_names[i])) {
            GdValue v;
            gd.value_copy(&v, value);
            int type = gd.value_type(&node->of->setting_first[i]);
            if (gd.value_type(&v) != type && !gd_fit(&v, type)) {
                gd.value_drop(&v);
                return 0;
            }
            gd.value_drop(&node->settings[i]);
            node->settings[i] = v;
            return 1;
        }
    return 0;
}
static uint8_t gd_setting_get(void *self, const void *name, void *out) {
    GdNode *node = self;
    for (int i = 0; i < node->of->settings; i++)
        if (gd_same_name(name, node->of->setting_names[i])) {
            gd.value_copy(out, &node->settings[i]);
            return 1;
        }
    return 0;
}

static int64_t gd_class(const char *name, const char *parent, int64_t does) {
    GdClass *c = calloc(1, sizeof(GdClass));
    c->name = gd_own_name(name);
    c->parent = gd_own_name(parent);
    c->number = ++gd_class_count;
    c->does = does;
    c->next = gd_classes;
    gd_classes = c;
    GdClassInfo info = {.is_exposed = 1, .is_runtime = 1, .set = gd_setting_set, .get = gd_setting_get, .create = gd_create,
        .free_instance = gd_free_node, .create_again = gd_create_again, .find_virtual = gd_find_virtual,
        .call_virtual = gd_call_virtual, .of = c};
    gd.add_class(gd_library, c->name, c->parent, &info);
    return c->number;
}

static GdName gd_empty_name, gd_empty_text;

/* Called by a property's own set and get, which Godot wants to exist. */
static void gd_setting_call(void *data, void *self, const void *const *args, int64_t n, void *out, GdTrouble *trouble) {
    GdMethodData *m = data;
    trouble->error = 0;
    if (!self) return;
    if (n) gd_setting_set(self, m->name, args[0]);
    else {
        GdValue v;
        if (gd_setting_get(self, m->name, &v)) {
            gd.value_drop(out);
            gd.value_copy(out, &v);
            gd.value_drop(&v);
        }
    }
}
/* The same, from code that knows the types already. */
static void gd_setting_typed(void *data, void *self, const void *const *args, void *out) {
    GdMethodData *m = data;
    GdNode *node = self;
    if (!node) return;
    for (int i = 0; i < node->of->settings; i++) {
        if (!gd_same_name(m->name, node->of->setting_names[i])) continue;
        int type = gd.value_type(&node->of->setting_first[i]);
        if (args && args[0]) {
            gd.value_drop(&node->settings[i]);
            gd.from_type(type)(&node->settings[i], (void *)args[0]);
        } else {
            if (gd.dropper(type)) gd.dropper(type)(out);
            gd.to_type(type)(out, &node->settings[i]);
        }
    }
}

static GdClass *gd_class_at(int64_t number) {
    GdClass *c = gd_classes;
    while (c && c->number != number) c = c->next;
    return c;
}

/* A setting, whose first value is the top: it's taken. */
static void gd_class_setting(int64_t number, const char *name, int64_t hint, const char *hints) {
    GdClass *c = gd_class_at(number);
    int i = c->settings++;
    c->setting_names = realloc(c->setting_names, (size_t)c->settings * sizeof(void *));
    c->setting_first = realloc(c->setting_first, (size_t)c->settings * sizeof(GdValue));
    c->setting_names[i] = gd_own_name(name);
    c->setting_first[i] = gd_pile[--gd_high];
    GdMethodData *data = calloc(1, sizeof(GdMethodData));
    data->of = c;
    data->name = c->setting_names[i];
    GdName hint_text;
    gd.text_make(&hint_text, hints, (int64_t)strlen(hints));
    GdProperty p = {.type = gd.value_type(&c->setting_first[i]), .name = c->setting_names[i], .class_name = &gd_empty_name,
        .hint = (uint32_t)hint, .hint_string = &hint_text, .usage = 6};
    char words[300];
    int detail = 0;
    snprintf(words, sizeof words, "_rove_set_%s", name);
    void *set = gd_own_name(words);
    GdMethod method = {.name = set, .data = data, .call = gd_setting_call, .typed_call = gd_setting_typed, .flags = 1,
        .count = 1, .takes = &p, .takes_details = &detail};
    gd.add_method(gd_library, c->name, &method);
    snprintf(words, sizeof words, "_rove_get_%s", name);
    void *get = gd_own_name(words);
    method = (GdMethod){.name = get, .data = data, .call = gd_setting_call, .typed_call = gd_setting_typed, .flags = 1,
        .gives_back = 1, .given = &p};
    gd.add_method(gd_library, c->name, &method);
    gd.add_property(gd_library, c->name, &p, set, get);
    gd.dropper(GV_STRING)(&hint_text);
}

static void gd_class_signal(int64_t number, const char *name) {
    GdClass *c = gd_class_at(number);
    gd.add_signal(gd_library, c->name, gd_name_of(name), NULL, 0);
}

/* A function of Rove's that other languages in the game can call. */
typedef struct { GdClass *of; int64_t number; } GdOwnMethod;
static int64_t gd_own_methods = 0;

static void gd_own_method_call(void *data, void *self, const void *const *args, int64_t n, void *out, GdTrouble *trouble) {
    GdOwnMethod *m = data;
    trouble->error = 0;
    if (!self || !gd_right_thread("a method")) return;
    int64_t floor = gd_high;
    gd_give_args(args, n);
    gd_event(GD_METHOD, self, m->number, n, floor, out);
}
static void gd_class_method(int64_t number, const char *name) {
    GdClass *c = gd_class_at(number);
    GdOwnMethod *data = calloc(1, sizeof(GdOwnMethod));
    data->of = c;
    data->number = ++gd_own_methods;
    GdProperty given = {.name = &gd_empty_name, .class_name = &gd_empty_name, .hint_string = &gd_empty_text, .usage = 6 | 131072};
    GdMethod method = {.name = gd_name_of(name), .data = data, .call = gd_own_method_call, .flags = 1 | 16,
        .gives_back = 1, .given = &given};
    gd.add_method(gd_library, c->name, &method);
}

/* ---- Functions Godot can call: for signals ---- */

static void gd_function_call(void *data, const void *const *args, int64_t n, void *out, GdTrouble *trouble) {
    trouble->error = 0;
    if (!gd_right_thread("a function for a signal")) return;
    int64_t floor = gd_high;
    gd_give_args(args, n);
    gd_event(GD_FUNCTION, NULL, *(int64_t *)data, n, floor, out);
}
static void gd_function_free(void *data) {
    gd_lock(&gd_nodes_lock);
    gd_note_gone(-*(int64_t *)data);
    gd_unlock(&gd_nodes_lock);
    free(data);
}

static void gd_put_call(int64_t id, void *of) {
    int64_t *data = malloc(sizeof(int64_t));
    *data = id;
    GdCallable info = {.data = data, .token = gd_library, .object = of ? gd.value_object_id(of) : 0, .call = gd_function_call,
        .free_data = gd_function_free};
    _Alignas(8) char callable[16];
    gd.make_callable(callable, &info);
    gd_push_typed(GV_CALLABLE, callable);
    gd.dropper(GV_CALLABLE)(callable);
}

/* ---- Out to Godot ---- */

/* Call a method of the value under the top `n`, which are what it gets.
 * All of those go, and what it gives back takes their place. Gives back 0,
 * or what's wrong: 1 no such method, 2 a value of the wrong kind (gd_which
 * says which, and gd_wanted what it should be), 3 too many, 4 too few, 5
 * it's gone. Then only the first stays. */
static int64_t gd_call(const char *method, int64_t n) {
    const void *few[16], **args = n > 16 ? malloc((size_t)n * sizeof(void *)) : few;
    GdValue out;
    /* The values are copied away first: the call may come back into Rove,
     * which uses the pile too, and may move it. */
    GdValue some[16], *own = n + 1 > 16 ? malloc((size_t)(n + 1) * sizeof(GdValue)) : some;
    for (int64_t i = n; i >= 0; i--) own[i] = gd_pile[--gd_high];
    for (int64_t i = 0; i < n; i++) args[i] = &own[i + 1];
    void *name = gd_name_of(method);
    for (int64_t tries = 0; tries <= n; tries++) {
        gd_trouble = (GdTrouble){0};
        gd.value_call(&own[0], name, args, n, &out, &gd_trouble);
        if (gd_trouble.error != 2 || gd_trouble.argument < 0 || gd_trouble.argument >= n) break;
        GdValue *wrong = &own[gd_trouble.argument + 1];
        if (gd.value_type(wrong) == gd_trouble.expected || !gd_fit(wrong, gd_trouble.expected)) break;
        gd.value_drop(&out);
    }
    for (int64_t i = 1; i <= n; i++) gd.value_drop(&own[i]);
    if (gd_trouble.error) {
        gd.value_drop(&out);
        *gd_push() = own[0];
    } else {
        gd.value_drop(&own[0]);
        *gd_push() = out;
    }
    if (own != some) free(own);
    if (args != few) free(args);
    return gd_trouble.error;
}
static int64_t gd_which(void) { return gd_trouble.argument + 1; }
static const char *gd_wanted(void) {
    return gd_trouble.expected >= 0 && gd_trouble.expected < GV_KINDS ? gd_kind_names[gd_trouble.expected] : "something else";
}

/* The top's property takes its place. If it has none, the top stays. */
static bool gd_get(const char *name) {
    uint8_t fine = 0;
    GdValue out;
    gd.value_get(gd_top(), gd_name_of(name), &out, &fine);
    if (!fine) {
        gd.value_drop(&out);
        return false;
    }
    gd_drop(1);
    *gd_push() = out;
    return true;
}

/* Under the top, a value: set its property to the top, which goes. The
 * value stays: one that isn't an object, like a Transform3D, is what
 * changed. */
static bool gd_set(const char *name) {
    uint8_t fine = 0;
    void *called = gd_name_of(name);
    GdValue value = gd_pile[--gd_high], self = gd_pile[--gd_high], now; /* it may call Rove */
    gd_trouble = (GdTrouble){0};
    gd.value_set(&self, called, &value, &fine);
    if (!fine) { /* make it the kind that's there now, and try again */
        uint8_t there = 0;
        gd.value_get(&self, called, &now, &there);
        gd_trouble.error = there ? 2 : 1;
        if (there) {
            int type = gd_trouble.expected = gd.value_type(&now);
            if (gd.value_type(&value) != type && gd_fit(&value, type)) gd.value_set(&self, called, &value, &fine);
        }
        gd.value_drop(&now);
    }
    gd.value_drop(&value);
    *gd_push() = self;
    return fine;
}

static bool gd_the(const char *name) {
    void *object = gd.singleton(gd_name_of(name));
    if (!object) return false;
    gd_push_typed(GV_OBJECT, &object);
    return true;
}

/* What the top is, for a message: "a Sprite2D called Ship". */
static const char *gd_kind_name(void) { return gd_kind_names[gd.value_type(gd_top())]; }
static bool gd_is_object(void) { return gd.value_type(gd_top()) == GV_OBJECT; }
static bool gd_is_gone(void) { return gd_is_object() && !gd.object_at(gd.value_object_id(gd_top())); }

/* ---- Starting ---- */

#ifndef ROVE_TYPED_FOLDER
#define ROVE_TYPED_FOLDER ""
#endif

static void gd_say_line(const char *line) {
    gd_put_text(line, (int64_t)strlen(line));
    GdValue v = gd_pile[--gd_high];
    const void *args[] = {&v};
    gd_print_line(NULL, args, 1);
    gd.value_drop(&v);
}

static void gd_say_stopped(const char *file, int line, const char *message, const char *fix) {
    /* A mistake in something that runs every frame comes 60 times a second.
     * Twice is enough to know that. */
    static struct { uint64_t what; int times; } seen[64];
    static unsigned next = 0;
    uint64_t what = (uint64_t)line * 31;
    for (const char *p = message; *p; p++) what = (what ^ (unsigned char)*p) * 1099511628211ull;
    unsigned at = 0;
    while (at < 64 && seen[at].what != what) at++;
    if (at == 64) at = next++ % 64, seen[at].what = what, seen[at].times = 0;
    if (++seen[at].times > 2) return;
    char words[2048], place[1024];
    snprintf(words, sizeof words, "%s%s%s%s", message, fix ? "\n   Fix: " : "", fix ? fix : "",
             seen[at].times == 2 ? "\n   This is the second time. Rove won't say it again." : "");
#ifdef ROVE_GAME_FOLDER
    size_t typed = strlen(ROVE_TYPED_FOLDER);
    if (strncmp(file, ROVE_TYPED_FOLDER, typed) == 0 && *file) snprintf(place, sizeof place, "%s%s", ROVE_GAME_FOLDER, file + typed);
    else
#endif
        snprintf(place, sizeof place, "%s", file);
    gd.say_error(words, "Rove", place, line, 1);
}

static bool rove_library_start(void);

static void gd_start_level(void *data, int level) {
    (void)data;
    if (level != 2) return; /* once Godot knows its own nodes */
    gd_thread = gd_this_thread();
    gd.name_make(&gd_empty_name, "");
    gd.text_make(&gd_empty_text, "", 0);
    for (int i = 0; i < GD_VIRTUALS; i++) gd.name_make(&gd_virtuals[i], gd_virtual_names[i]);
    gd_print_line = (void (*)(void *, const void *const *, int))gd.utility(gd_name_of("print"), 2648703342);
    rv_host = (RvHost){gd_say_line, gd_say_stopped};
    rove_library_start();
    gd_down_to(0);
}

static void gd_end_level(void *data, int level) {
    (void)data;
    if (level != 2) return;
    /* The newest first, as one may be a kind of another. */
    for (GdClass *c = gd_classes; c; c = c->next) gd.remove_class(gd_library, c->name);
    while (gd_all_kept) gd_let_go(gd_all_kept);
    gd_tidy();
    gd_down_to(0);
    for (size_t i = 0; i < gd_names_size; i++)
        if (gd_names[i].words) gd.dropper(GV_STRING_NAME)(gd_names[i].name);
}

GD_OUT uint8_t rove_godot_start(GdFunction (*find)(const char *), void *library, GdStart *start) {
    gd_library = library;
    bool all = true;
#define GD_FIND(where, name) all = (*(GdFunction *)&gd.where = find(name)) != NULL && all
    GD_FIND(value_copy, "variant_new_copy");
    GD_FIND(value_nil, "variant_new_nil");
    GD_FIND(value_drop, "variant_destroy");
    GD_FIND(value_type, "variant_get_type");
    GD_FIND(value_call, "variant_call");
    GD_FIND(value_make, "variant_construct");
    GD_FIND(value_get, "variant_get_named");
    GD_FIND(value_set, "variant_set_named");
    GD_FIND(value_get_at, "variant_get_indexed");
    GD_FIND(value_set_key, "variant_set_keyed");
    GD_FIND(value_words, "variant_stringify");
    GD_FIND(value_object_id, "variant_get_object_instance_id");
    GD_FIND(from_type, "get_variant_from_type_constructor");
    GD_FIND(to_type, "get_variant_to_type_constructor");
    GD_FIND(dropper, "variant_get_ptr_destructor");
    GD_FIND(name_make, "string_name_new_with_utf8_chars");
    GD_FIND(text_make, "string_new_with_utf8_chars_and_len");
    GD_FIND(text_read, "string_to_utf8_chars");
    GD_FIND(singleton, "global_get_singleton");
    GD_FIND(construct, "classdb_construct_object2");
    GD_FIND(set_instance, "object_set_instance");
    GD_FIND(object_id, "object_get_instance_id");
    GD_FIND(object_at, "object_get_instance_from_id");
    GD_FIND(reference_object, "ref_get_object");
    GD_FIND(add_class, "classdb_register_extension_class4");
    GD_FIND(add_method, "classdb_register_extension_class_method");
    GD_FIND(add_property, "classdb_register_extension_class_property");
    GD_FIND(add_signal, "classdb_register_extension_class_signal");
    GD_FIND(remove_class, "classdb_unregister_extension_class");
    GD_FIND(make_callable, "callable_custom_create2");
    GD_FIND(say_error, "print_script_error");
    GD_FIND(utility, "variant_get_ptr_utility_function");
#undef GD_FIND
    if (!all) {
        fprintf(stderr, "Rove needs Godot 4.4 or newer.\n");
        return 0;
    }
    *start = (GdStart){.level = 2, .start = gd_start_level, .end = gd_end_level};
    return 1;
}

#endif
#endif
