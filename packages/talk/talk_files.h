/* A picture file in base64 (RFC 4648), on one line, the way models take
 * them. In C because a file can hold any bytes, and Rove text can't. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char *talk_held; /* what the last call gave; the next one frees it */

static const char *talk_coded(const unsigned char *in, size_t size) {
    static const char letters[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t groups = (size + 2) / 3;
    free(talk_held);
    talk_held = malloc(groups * 4 + 1);
    if (!talk_held) return NULL;
    char *out = talk_held;
    for (size_t i = 0; i < size; i += 3) {
        unsigned b = i + 1 < size ? in[i + 1] : 0, c = i + 2 < size ? in[i + 2] : 0;
        unsigned long three = (unsigned long)in[i] << 16 | b << 8 | c;
        *out++ = letters[three >> 18 & 63];
        *out++ = letters[three >> 12 & 63];
        *out++ = i + 1 < size ? letters[three >> 6 & 63] : '=';
        *out++ = i + 2 < size ? letters[three & 63] : '=';
    }
    *out = 0;
    return talk_held;
}

/* The file's bytes in base64, or NULL if it can't be read. */
static const char *talk_base64_file(const char *path) {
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
    const char *coded = bytes && !failed ? talk_coded(bytes, size) : NULL;
    free(bytes);
    return coded;
}
