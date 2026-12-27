/* SQLite, loaded from the computer when it's there: see database.rv. The
 * database is only in memory. Every function that gives back text gives NULL,
 * which is `nothing` in Rove, where there is nothing to say. */
#include <ctype.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
static int rvsql_open(void) { return 0; }
static int rvsql_make(const char *sql) { (void)sql; return 0; }
static const char *rvsql_trouble(const char *sql) { (void)sql; return NULL; }
static const char *rvsql_columns(const char *sql) { (void)sql; return NULL; }
static const char *rvsql_rows(const char *sql) { (void)sql; return NULL; }
#else
#include <dlfcn.h>

static struct {
    void *db;
    int (*open)(const char *, void **);
    int (*close)(void *);
    int (*prepare)(void *, const char *, int, void **, const char **);
    int (*step)(void *);
    int (*finalize)(void *);
    const char *(*text)(void *, int);
    int (*count)(void *);
    const char *(*name)(void *, int);
    const char *(*kind)(void *, int); /* not in every SQLite */
    const char *(*message)(void *);
    void (*progress)(void *, int, int (*)(void *), void *);
} rvsql;

/* What was given back last. */
static char *rvsql_said;
static size_t rvsql_length;

static void rvsql_say(const char *text) {
    size_t more = strlen(text);
    char *room = realloc(rvsql_said, rvsql_length + more + 1);
    if (!room) abort();
    rvsql_said = room;
    memcpy(room + rvsql_length, text, more + 1);
    rvsql_length += more;
}

static void rvsql_begin(void) {
    rvsql_length = 0;
    rvsql_say("");
}

static int rvsql_give_up(void *unused) {
    (void)unused;
    return 1;
}

static int rvsql_find(void) {
#ifdef __APPLE__
    const char *names[] = {"/usr/lib/libsqlite3.dylib", "libsqlite3.dylib"};
#else
    const char *names[] = {"libsqlite3.so.0", "libsqlite3.so"};
#endif
    void *library = NULL;
    for (int i = 0; i < 2 && !library; i++) library = dlopen(names[i], RTLD_NOW);
    if (!library) return 0;
#define RVSQL_NEED(field, from)                                  \
    do {                                                         \
        void *found = dlsym(library, from);                      \
        if (!found) return 0;                                    \
        memcpy(&rvsql.field, &found, sizeof found);              \
    } while (0)
    RVSQL_NEED(close, "sqlite3_close");
    RVSQL_NEED(prepare, "sqlite3_prepare_v2");
    RVSQL_NEED(step, "sqlite3_step");
    RVSQL_NEED(finalize, "sqlite3_finalize");
    RVSQL_NEED(text, "sqlite3_column_text");
    RVSQL_NEED(count, "sqlite3_column_count");
    RVSQL_NEED(name, "sqlite3_column_name");
    RVSQL_NEED(message, "sqlite3_errmsg");
    RVSQL_NEED(progress, "sqlite3_progress_handler");
    RVSQL_NEED(open, "sqlite3_open");
    void *found = dlsym(library, "sqlite3_column_decltype");
    memcpy(&rvsql.kind, &found, sizeof found);
    return 1;
}

/* A new, empty database in place of the last one. 0 without SQLite. */
static int rvsql_open(void) {
    if (rvsql.db) rvsql.close(rvsql.db);
    rvsql.db = NULL;
    if (!rvsql.open && !rvsql_find()) return 0;
    if (rvsql.open(":memory:", &rvsql.db) != 0) return 0;
    /* A statement that takes this many steps is given up on. */
    rvsql.progress(rvsql.db, 10000000, rvsql_give_up, NULL);
    return 1;
}

/* Is it one that makes tables? Rows don't matter, and nothing here may
 * reach a file. */
static int rvsql_makes(const char *sql) {
    for (;;) {
        while (isspace((unsigned char)*sql)) sql++;
        if (strncmp(sql, "--", 2) != 0) break;
        while (*sql && *sql != '\n') sql++;
    }
    const char *may[] = {"create", "alter", "drop"};
    for (int i = 0; i < 3; i++) {
        size_t n = strlen(may[i]), at = 0;
        while (at < n && tolower((unsigned char)sql[at]) == may[i][at]) at++;
        if (at == n && !isalpha((unsigned char)sql[n])) return 1;
    }
    return 0;
}

/* Runs the statements in `sql` that make tables. 0 if one can't be. */
static int rvsql_make(const char *sql) {
    while (*sql) {
        void *statement = NULL;
        const char *rest = sql;
        if (rvsql.prepare(rvsql.db, sql, -1, &statement, &rest) != 0) return 0;
        if (statement) {
            int how = rvsql_makes(sql) ? rvsql.step(statement) : 101;
            rvsql.finalize(statement);
            if (how != 101 && how != 100) return 0;
        } else if (rest == sql) {
            break; /* only a comment was left */
        }
        sql = rest;
    }
    return 1;
}

/* What SQLite says about this SQL, when it can't be run. Nothing runs. */
static const char *rvsql_trouble(const char *sql) {
    void *statement = NULL;
    if (rvsql.prepare(rvsql.db, sql, -1, &statement, NULL) == 0) {
        rvsql.finalize(statement);
        return NULL;
    }
    rvsql_begin();
    rvsql_say(rvsql.message(rvsql.db));
    return rvsql_said;
}

/* The columns this would give: for each, its name, a \x1f, the kind that its
 * table says it is, and a \x1e. */
static const char *rvsql_columns(const char *sql) {
    void *statement = NULL;
    if (rvsql.prepare(rvsql.db, sql, -1, &statement, NULL) != 0 || !statement) return NULL;
    rvsql_begin();
    for (int i = 0; i < rvsql.count(statement); i++) {
        const char *name = rvsql.name(statement, i);
        const char *kind = rvsql.kind ? rvsql.kind(statement, i) : NULL;
        rvsql_say(name ? name : "");
        rvsql_say("\x1f");
        rvsql_say(kind ? kind : "");
        rvsql_say("\x1e");
    }
    rvsql.finalize(statement);
    return rvsql_said;
}

/* The first two columns of each row, written the same way. */
static const char *rvsql_rows(const char *sql) {
    void *statement = NULL;
    if (rvsql.prepare(rvsql.db, sql, -1, &statement, NULL) != 0) return NULL;
    rvsql_begin();
    while (rvsql.step(statement) == 100) {
        for (int i = 0; i < 2; i++) {
            const char *text = rvsql.text(statement, i);
            rvsql_say(text ? text : "");
            rvsql_say(i ? "\x1e" : "\x1f");
        }
    }
    rvsql.finalize(statement);
    return rvsql_said;
}
#endif
