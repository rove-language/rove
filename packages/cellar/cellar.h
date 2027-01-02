/* cellar's bridge to SQLite, the small database that lives in one file.
 *
 * SQLite is written in C. Most of its functions can be called from Rove
 * directly (see the c fn lines in cellar.rv). The few here take or give
 * back values Rove can't pass to C on its own, like "the place to put the
 * new database", so each wraps one SQLite call in a simpler shape. */
#include <sqlite3.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Open (or make) a database file. Gives back the database, or NULL if it
 * couldn't be opened; cellar_open_error says why. */
static char cellar_why[512];

/* The databases that are open now. Using one after it was closed would read
 * memory that isn't its own any more, so every use looks here first. */
static sqlite3 **cellar_opened;
static int cellar_opened_count;

static int cellar_is_open(sqlite3 *db) {
    for (int i = 0; i < cellar_opened_count; i++)
        if (cellar_opened[i] == db) return 1;
    return 0;
}

static sqlite3 *cellar_open(const char *path) {
    sqlite3 *db = NULL;
    if (sqlite3_open(path, &db) != SQLITE_OK) {
        snprintf(cellar_why, sizeof cellar_why, "%s", db ? sqlite3_errmsg(db) : "out of memory");
        sqlite3_close(db);
        return NULL;
    }
    sqlite3 **more = realloc(cellar_opened, (size_t)(cellar_opened_count + 1) * sizeof *more);
    if (!more) {
        snprintf(cellar_why, sizeof cellar_why, "out of memory");
        sqlite3_close(db);
        return NULL;
    }
    cellar_opened = more;
    cellar_opened[cellar_opened_count++] = db;
    sqlite3_busy_timeout(db, 5000); /* wait for another program's write instead of failing at once */
    return db;
}

static const char *cellar_open_error(void) { return cellar_why; }

/* Run several statements in one go, up to the first that fails. */
static int cellar_script(sqlite3 *db, const char *sql) {
    return sqlite3_exec(db, sql, NULL, NULL, NULL);
}

/* Reading SQL and planning it often takes longer than running it, and a
 * website asks the same few questions again and again. So statements are
 * kept, ready to run, each in the place its SQL's hash picks. SQLite plans
 * a kept one again by itself when a table changes. */
#define CELLAR_KEPT 256
static sqlite3_stmt *cellar_kept[CELLAR_KEPT];

static size_t cellar_place(sqlite3 *db, const char *sql) {
    uint64_t hash = 1469598103934665603ULL ^ (uint64_t)(uintptr_t)db; /* FNV-1a */
    for (; *sql; sql++) hash = (hash ^ (unsigned char)*sql) * 1099511628211ULL;
    return (size_t)((hash ^ hash >> 32) % CELLAR_KEPT);
}

/* Get a statement ready to run. NULL if it can't be: cellar_open_error says
 * why. */
static sqlite3_stmt *cellar_prepare(sqlite3 *db, const char *sql) {
    if (!cellar_is_open(db)) {
        snprintf(cellar_why, sizeof cellar_why, "this database was closed, with cellar.close");
        return NULL;
    }
    size_t place = cellar_place(db, sql);
    sqlite3_stmt *statement = cellar_kept[place];
    /* Out of its place while it's in use, so nothing else can take it. */
    if (statement && sqlite3_db_handle(statement) == db && strcmp(sqlite3_sql(statement), sql) == 0) {
        cellar_kept[place] = NULL;
        return statement;
    }
    const char *rest = NULL;
    if (sqlite3_prepare_v3(db, sql, -1, SQLITE_PREPARE_PERSISTENT, &statement, &rest) != SQLITE_OK) {
        snprintf(cellar_why, sizeof cellar_why, "%s", sqlite3_errmsg(db));
        return NULL;
    }
    if (!statement) {
        snprintf(cellar_why, sizeof cellar_why, "there's no SQL in this");
        return NULL;
    }
    /* SQLite reads one statement and leaves the rest, without a word. Spaces
     * and comments may follow, but not another statement. */
    while (rest && *rest) {
        sqlite3_stmt *second = NULL;
        const char *from = rest;
        int read = sqlite3_prepare_v2(db, from, -1, &second, &rest);
        if (read != SQLITE_OK || second) {
            sqlite3_finalize(second);
            sqlite3_finalize(statement);
            snprintf(cellar_why, sizeof cellar_why, "there's more than one statement in this SQL, and only the first would run. Give each its own call");
            return NULL;
        }
        if (rest == from) break;
    }
    return statement;
}

/* Done with a statement: keep it for the next time the same SQL is asked. */
static void cellar_finish(sqlite3_stmt *statement) {
    const char *sql = sqlite3_sql(statement);
    sqlite3_reset(statement);
    sqlite3_clear_bindings(statement);
    size_t place = cellar_place(sqlite3_db_handle(statement), sql);
    sqlite3_finalize(cellar_kept[place]);
    cellar_kept[place] = statement;
}

static void cellar_end_turn(sqlite3 *db);

static int cellar_close(sqlite3 *db) {
    if (!cellar_is_open(db)) return 0; /* closed already */
    cellar_end_turn(db);
    for (int i = 0; i < cellar_opened_count; i++)
        if (cellar_opened[i] == db) {
            cellar_opened[i] = cellar_opened[--cellar_opened_count];
            break;
        }
    for (int i = 0; i < CELLAR_KEPT; i++)
        if (cellar_kept[i] && sqlite3_db_handle(cellar_kept[i]) == db) {
            sqlite3_finalize(cellar_kept[i]);
            cellar_kept[i] = NULL;
        }
    return sqlite3_close(db);
}

/* Put text of so many bytes in a statement's nth ?. SQLITE_TRANSIENT makes
 * SQLite keep its own copy, so Rove can tidy its text away whenever it
 * likes. */
static int cellar_bind_text(sqlite3_stmt *statement, int n, const char *text, int64_t size) {
    return sqlite3_bind_text64(statement, n, text, (sqlite3_uint64)size, SQLITE_TRANSIENT, SQLITE_UTF8);
}

/* A column's text from a byte on, up to its end or the next zero byte. */
static const char *cellar_text_from(sqlite3_stmt *statement, int n, int from) {
    return (const char *)sqlite3_column_text(statement, n) + from;
}

/* While a task is in `together`, another task's changes would be part of
 * them, and be undone with them. So each waits for its turn. */
typedef struct {
    sqlite3 *db;
    int64_t owner, after; /* see rv_task_within */
} CellarTurn;
static CellarTurn *cellar_turns;
static int cellar_turn_count;

/* 1 when the task going on now may use the database, and 0 when another one
 * is in `together`. */
static int cellar_my_turn(sqlite3 *db) {
    for (int i = 0; i < cellar_turn_count; i++) {
        if (cellar_turns[i].db != db) continue;
        if (rv_task_within(cellar_turns[i].owner, cellar_turns[i].after)) return 1;
        if (rv_task_going(cellar_turns[i].owner)) return 0;
        /* It was cancelled half way, so none of it happened. */
        cellar_turns[i] = cellar_turns[--cellar_turn_count];
        if (!sqlite3_get_autocommit(db)) sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
        return 1;
    }
    return 1;
}

static int cellar_take_turn(sqlite3 *db) {
    CellarTurn *more = realloc(cellar_turns, (size_t)(cellar_turn_count + 1) * sizeof *more);
    if (!more) return 0;
    cellar_turns = more;
    cellar_turns[cellar_turn_count++] = (CellarTurn){db, rv_task_now(), rv_task_number};
    return 1;
}

static void cellar_end_turn(sqlite3 *db) {
    for (int i = 0; i < cellar_turn_count; i++)
        if (cellar_turns[i].db == db) {
            cellar_turns[i] = cellar_turns[--cellar_turn_count];
            return;
        }
}
