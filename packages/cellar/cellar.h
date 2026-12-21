/* cellar's bridge to SQLite, the small database that lives in one file.
 *
 * SQLite is written in C. Most of its functions can be called from Rove
 * directly (see the c fn lines in cellar.rv). The few here take or give
 * back values Rove can't pass to C on its own, like "the place to put the
 * new database", so each wraps one SQLite call in a simpler shape. */
#include <sqlite3.h>

/* Open (or make) a database file. Gives back the database, or NULL if it
 * couldn't be opened; cellar_open_error says why. */
static char cellar_why[512];

static sqlite3 *cellar_open(const char *path) {
    sqlite3 *db = NULL;
    if (sqlite3_open(path, &db) != SQLITE_OK) {
        snprintf(cellar_why, sizeof cellar_why, "%s", db ? sqlite3_errmsg(db) : "out of memory");
        sqlite3_close(db);
        return NULL;
    }
    sqlite3_busy_timeout(db, 5000); /* wait for another program's write instead of failing at once */
    return db;
}

static const char *cellar_open_error(void) { return cellar_why; }

/* Get a statement ready to run. NULL if the SQL has a mistake. */
static sqlite3_stmt *cellar_prepare(sqlite3 *db, const char *sql) {
    sqlite3_stmt *statement = NULL;
    if (sqlite3_prepare_v2(db, sql, -1, &statement, NULL) != SQLITE_OK) return NULL;
    return statement;
}

/* Put text in a statement's nth ?. SQLITE_TRANSIENT makes SQLite keep
 * its own copy, so Rove can tidy its text away whenever it likes. */
static int cellar_bind_text(sqlite3_stmt *statement, int n, const char *text) {
    return sqlite3_bind_text(statement, n, text, -1, SQLITE_TRANSIENT);
}
