/* Base64 (RFC 4648), the way email carries anything that isn't plain
 * short lines: 76 characters a line, each ending in CR LF. In C because
 * an attached file can hold any bytes, and Rove text can't. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char *mail_held; /* what the last call gave; the next one frees it */

static const char *mail_coded(const unsigned char *in, size_t size) {
    static const char letters[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t groups = (size + 2) / 3;
    free(mail_held);
    mail_held = malloc(groups * 4 + groups / 19 * 2 + 3);
    if (!mail_held) return NULL;
    char *out = mail_held;
    for (size_t i = 0, group = 0; i < size; i += 3, group++) {
        if (group && group % 19 == 0) { *out++ = '\r'; *out++ = '\n'; }
        unsigned b = i + 1 < size ? in[i + 1] : 0, c = i + 2 < size ? in[i + 2] : 0;
        unsigned long three = (unsigned long)in[i] << 16 | b << 8 | c;
        *out++ = letters[three >> 18 & 63];
        *out++ = letters[three >> 12 & 63];
        *out++ = i + 1 < size ? letters[three >> 6 & 63] : '=';
        *out++ = i + 2 < size ? letters[three & 63] : '=';
    }
    *out = 0;
    return mail_held;
}

static const char *mail_base64(const char *words) {
    return mail_coded((const unsigned char *)words, strlen(words));
}

/* The file's bytes, or NULL if it can't be read. */
static const char *mail_base64_file(const char *path) {
    FILE *file = fopen(path, "rb");
    if (!file) return NULL;
    size_t room = 65536, size = 0;
    unsigned char *bytes = malloc(room);
    while (bytes) {
        size += fread(bytes + size, 1, room - size, file);
        if (size < room) break;
        unsigned char *more = realloc(bytes, room *= 2);
        if (!more) free(bytes);
        bytes = more;
    }
    int failed = ferror(file);
    fclose(file);
    const char *coded = bytes && !failed ? mail_coded(bytes, size) : NULL;
    free(bytes);
    return coded;
}
