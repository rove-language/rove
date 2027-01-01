/* grade_files.h: opening files an untrusted program may have made.
 *
 * A folder an AI worked in can hold traps: a link to a file somewhere else,
 * a pipe that never ends, a folder where a file should be, a file of many
 * gigabytes. These functions walk a path one part at a time, never follow a
 * link, and read ordinary files only. */
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

enum { GRADE_OK, GRADE_MISSING, GRADE_LINK, GRADE_NOT_A_FILE, GRADE_TOO_BIG,
       GRADE_NOT_TEXT, GRADE_BAD_NAME, GRADE_FAILED, GRADE_SPECIAL };

static char *grade_held; /* what the last grade_read read */

static int grade_is_utf8(const unsigned char *s, size_t n) {
    for (size_t i = 0; i < n;) {
        unsigned char c = s[i];
        size_t more = c < 0x80 ? 0 : (c >= 0xC2 && c < 0xE0) ? 1
                    : (c & 0xF0) == 0xE0 ? 2 : (c >= 0xF0 && c < 0xF5) ? 3 : 9;
        if (c == 0 || more == 9 || i + more >= n) return 0;
        for (size_t k = 1; k <= more; k++)
            if ((s[i + k] & 0xC0) != 0x80) return 0;
        if ((c == 0xE0 && s[i + 1] < 0xA0) || (c == 0xED && s[i + 1] > 0x9F) ||
            (c == 0xF0 && s[i + 1] < 0x90) || (c == 0xF4 && s[i + 1] > 0x8F)) return 0;
        i += more + 1;
    }
    return 1;
}

static int grade_why(int dir, const char *part) {
    struct stat st;
    if (errno == ENOENT) return GRADE_MISSING;
    if (fstatat(dir, part, &st, AT_SYMLINK_NOFOLLOW) == 0) {
        if (S_ISLNK(st.st_mode)) return GRADE_LINK;
        if (S_ISDIR(st.st_mode)) return GRADE_NOT_A_FILE;
        if (!S_ISREG(st.st_mode)) return GRADE_SPECIAL;
        if (errno == ENOTDIR) return GRADE_MISSING;
    }
    return GRADE_FAILED;
}

static int grade_read(const char *folder, const char *name, double most) {
    free(grade_held);
    grade_held = NULL;
    if (!name[0] || name[0] == '/') return GRADE_BAD_NAME;
    char *path = strdup(name);
    int dir = open(folder, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    if (!path || dir < 0) { free(path); if (dir >= 0) close(dir); return GRADE_MISSING; }
    char *part = path;
    int file = -1, result = GRADE_FAILED;
    for (;;) {
        char *slash = strchr(part, '/');
        if (slash) *slash = 0;
        if (!part[0] || !strcmp(part, ".") || !strcmp(part, "..")) { result = GRADE_BAD_NAME; goto done; }
        if (!slash) break;
        int next = openat(dir, part, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (next < 0) { result = grade_why(dir, part); goto done; }
        close(dir);
        dir = next;
        part = slash + 1;
    }
    file = openat(dir, part, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (file < 0) { result = grade_why(dir, part); goto done; }
    struct stat st;
    if (fstat(file, &st) != 0) goto done;
    if (S_ISDIR(st.st_mode)) { result = GRADE_NOT_A_FILE; goto done; }
    if (!S_ISREG(st.st_mode)) { result = GRADE_SPECIAL; goto done; }
    if ((double)st.st_size > most) { result = GRADE_TOO_BIG; goto done; }
    size_t size = (size_t)st.st_size, got = 0;
    grade_held = malloc(size + 1);
    if (!grade_held) goto done;
    while (got < size) {
        ssize_t n = read(file, grade_held + got, size - got);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) goto done;
        if (n == 0) break;
        got += (size_t)n;
    }
    grade_held[got] = 0;
    result = grade_is_utf8((unsigned char *)grade_held, got) ? GRADE_OK : GRADE_NOT_TEXT;
done:
    if (file >= 0) close(file);
    close(dir);
    free(path);
    return result;
}

static const char *grade_text(void) { return grade_held; }

/* Take away whatever is at this path (a link itself, not what it points to).
 * True if nothing is there afterwards. */
static bool grade_clear(const char *path) {
    return unlink(path) == 0 || errno == ENOENT;
}

/* Write a new file, never through something that was already there. */
static bool grade_write(const char *path, const char *words) {
    if (!grade_clear(path)) return 0;
    int file = open(path, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0644);
    if (file < 0) return 0;
    size_t size = strlen(words), put = 0;
    while (put < size) {
        ssize_t n = write(file, words + put, size - put);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) { close(file); return 0; }
        put += (size_t)n;
    }
    return close(file) == 0;
}

static bool grade_link(const char *to, const char *path) { return symlink(to, path) == 0; }

static bool grade_pipe(const char *path) { return mkfifo(path, 0600) == 0; }

/* Scores go out here, and everything else the program prints goes to its
 * errors. */
static int grade_scores = -1;

static bool grade_own_output(void) {
    if (grade_scores >= 0) return true;
    fflush(stdout);
    grade_scores = dup(1);
    return grade_scores >= 0 && dup2(2, 1) >= 0;
}

/* One line of it. False when nobody reads them any more. */
static bool grade_answer(const char *line) {
    fflush(stdout);
    size_t n = strlen(line);
    char *all = malloc(n + 1);
    if (!all) return false;
    memcpy(all, line, n);
    all[n] = '\n';
    size_t at = 0;
    while (at < n + 1) {
        ssize_t sent = write(grade_scores, all + at, n + 1 - at);
        if (sent < 0 && errno == EINTR) continue;
        if (sent <= 0) break;
        at += (size_t)sent;
    }
    free(all);
    return at == n + 1;
}
