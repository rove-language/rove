/* photo's bridge to the stb image libraries, three C files that anybody
 * may use for anything (see the end of each). They read, shrink and write
 * pictures; the few functions here put them together in the shapes that
 * photo.rv asks for.
 *
 * Only JPEG and PNG are read. Every other kind is left out of the build,
 * because pictures come from strangers and each kind is more code that a
 * bad file could trip up. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* What a picture unpacks to has to fit its size. A PNG of 8 by 8 dots can
 * hold 3 GB of zeros in a 3 MB file, and stb_image would unpack them all
 * before it looked. So no piece of memory may be bigger than this, which
 * photo_copy works out for each picture. */
static size_t photo_most_bytes = 0;

static void *photo_get(size_t n) { return n > photo_most_bytes ? NULL : malloc(n); }
static void *photo_grow(void *old, size_t n) { return n > photo_most_bytes ? NULL : realloc(old, n); }

#define STBI_MALLOC(n) photo_get(n)
#define STBI_REALLOC(old, n) photo_grow(old, n)
#define STBI_FREE(old) free(old)
#define STBI_ONLY_JPEG
#define STBI_ONLY_PNG
#define STBI_MAX_DIMENSIONS 30000
#define STB_IMAGE_STATIC
#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#define STB_IMAGE_RESIZE_STATIC
#define STB_IMAGE_RESIZE_IMPLEMENTATION
#include "stb_image_resize.h"
#define STB_IMAGE_WRITE_STATIC
#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"

/* A small file can say it's a huge picture and fill the memory. 60 million
 * dots is more than nearly any phone takes, and about 240 MB while open. */
#define PHOTO_MOST_DOTS 60000000

static const char *photo_why = "";
static int photo_wide, photo_high;

static const char *photo_problem(void) { return photo_why; }
static int photo_width(void) { return photo_wide; }
static int photo_height(void) { return photo_high; }

/* Phones save a picture as the sensor saw it, with a note saying how to
 * turn it (1 to 8, as EXIF counts them). 1 when there's no note. */
static int photo_turn_noted(const char *path) {
    unsigned char head[65536];
    FILE *f = fopen(path, "rb");
    if (!f) return 1;
    size_t n = fread(head, 1, sizeof head, f);
    fclose(f);
    if (n < 4 || head[0] != 0xFF || head[1] != 0xD8) return 1;
    size_t at = 2;
    while (at + 4 <= n && head[at] == 0xFF && head[at + 1] != 0xDA) {
        size_t size = (size_t)head[at + 2] << 8 | head[at + 3];
        const unsigned char *part = head + at + 4;
        size_t room = n - at - 4;
        if (size < 2) return 1;
        if (size - 2 < room) room = size - 2;
        if (head[at + 1] == 0xE1 && room > 14 && memcmp(part, "Exif\0\0", 6) == 0) {
            const unsigned char *t = part + 6;
            size_t m = room - 6;
            int little = t[0] == 'I';
#define TWO(p) (little ? (size_t)(p)[0] | (size_t)(p)[1] << 8 : (size_t)(p)[0] << 8 | (p)[1])
#define FOUR(p) (little ? TWO(p) | TWO((p) + 2) << 16 : TWO(p) << 16 | TWO((p) + 2))
            size_t list = FOUR(t + 4);
            if (list > m || m - list < 2) return 1;
            size_t count = TWO(t + list);
            for (size_t i = 0; i < count; i++) {
                size_t entry = list + 2 + i * 12;
                if (entry + 12 > m) return 1;
                if (TWO(t + entry) == 0x0112) {
                    size_t turn = TWO(t + entry + 8);
                    return turn >= 1 && turn <= 8 ? (int)turn : 1;
                }
            }
            return 1;
#undef TWO
#undef FOUR
        }
        at += 2 + size;
    }
    return 1;
}

static size_t photo_file_size(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) return 0;
    long n = fseek(f, 0, SEEK_END) == 0 ? ftell(f) : 0;
    fclose(f);
    return n > 0 ? (size_t)n : 0;
}

/* How big a picture is, the right way up: 1, or 0 and photo_problem. */
static int photo_look(const char *path) {
    int parts;
    photo_most_bytes = 1 << 20; /* plenty for the start of a file */
    if (!stbi_info(path, &photo_wide, &photo_high, &parts)) {
        photo_why = "it isn't a JPEG or PNG picture";
        return 0;
    }
    if ((long long)photo_wide * photo_high > PHOTO_MOST_DOTS) {
        photo_why = "it's more than 60 million dots";
        return 0;
    }
    if (photo_turn_noted(path) >= 5) {
        int wide = photo_wide;
        photo_wide = photo_high;
        photo_high = wide;
    }
    return 1;
}

/* A new copy of the dots, turned as the note says. */
static unsigned char *photo_turned(unsigned char *from, int w, int h, int parts, int turn) {
    int wide = turn >= 5 ? h : w, high = turn >= 5 ? w : h;
    unsigned char *to = malloc((size_t)wide * high * parts);
    if (!to) return NULL;
    for (int y = 0; y < high; y++)
        for (int x = 0; x < wide; x++) {
            int fx, fy;
            switch (turn) {
                case 2: fx = w - 1 - x; fy = y; break;
                case 3: fx = w - 1 - x; fy = h - 1 - y; break;
                case 4: fx = x; fy = h - 1 - y; break;
                case 5: fx = y; fy = x; break;
                case 6: fx = y; fy = h - 1 - x; break;
                case 7: fx = w - 1 - y; fy = h - 1 - x; break;
                default: fx = w - 1 - y; fy = x; break;
            }
            memcpy(to + ((size_t)y * wide + x) * parts, from + ((size_t)fy * w + fx) * parts, parts);
        }
    return to;
}

/* Make a copy that's at most wide by high dots, never bigger than it was.
 * cut: fill the whole of wide by high, and cut off what sticks out. */
static int photo_copy(const char *from, const char *to, int wide, int high, int cut, int quality, int as_png) {
    int w, h, kept;
    if (!photo_look(from)) return 0;
    /* A dot takes 8 bytes at most, and buffers grow by doubling. */
    photo_most_bytes = (size_t)photo_wide * photo_high * 16 + photo_file_size(from) * 2 + (1 << 20);
    unsigned char *dots = stbi_load(from, &w, &h, &kept, 0);
    if (!dots) {
        photo_why = "the picture is damaged";
        return 0;
    }
    int parts = kept;
    /* Grey becomes colour, so there are only two cases below. */
    if (parts < 3) {
        int new_parts = parts == 1 ? 3 : 4;
        unsigned char *more = malloc((size_t)w * h * new_parts);
        if (more)
            for (size_t i = 0; i < (size_t)w * h; i++) {
                more[i * new_parts] = more[i * new_parts + 1] = more[i * new_parts + 2] = dots[i * parts];
                if (parts == 2) more[i * new_parts + 3] = dots[i * parts + 1];
            }
        stbi_image_free(dots);
        dots = more;
        parts = new_parts;
    }
    /* A JPEG has no see-through dots: put them on white. */
    if (dots && parts == 4 && !as_png) {
        for (size_t i = 0; i < (size_t)w * h; i++) {
            int a = dots[i * 4 + 3];
            for (int c = 0; c < 3; c++) dots[i * 3 + c] = (unsigned char)((dots[i * 4 + c] * a + 255 * (255 - a) + 127) / 255);
        }
        parts = 3;
    }
    /* What to use of the picture, as it lies in the file. */
    int turn = photo_turn_noted(from);
    if (turn >= 5) { int swap = wide; wide = high; high = swap; }
    int x = 0, y = 0, use_w = w, use_h = h, new_w, new_h;
    if (cut) {
        if ((long long)w * high > (long long)h * wide) use_w = (int)((long long)h * wide / high);
        else use_h = (int)((long long)w * high / wide);
        if (use_w < 1) use_w = 1;
        if (use_h < 1) use_h = 1;
        x = (w - use_w) / 2;
        y = (h - use_h) / 2;
    }
    double scale = (double)wide / use_w;
    if ((double)high / use_h < scale) scale = (double)high / use_h;
    if (scale > 1) scale = 1;
    new_w = (int)(use_w * scale + 0.5);
    new_h = (int)(use_h * scale + 0.5);
    if (new_w < 1) new_w = 1;
    if (new_h < 1) new_h = 1;
    unsigned char *small = dots ? malloc((size_t)new_w * new_h * parts) : NULL;
    int fine = small && stbir_resize_uint8_srgb(dots + ((size_t)y * w + x) * parts, use_w, use_h, w * parts, small, new_w, new_h, 0, parts, parts == 4 ? 3 : STBIR_ALPHA_CHANNEL_NONE, 0);
    free(dots);
    if (fine && turn > 1) {
        unsigned char *right = photo_turned(small, new_w, new_h, parts, turn);
        free(small);
        small = right;
        if (turn >= 5) { int swap = new_w; new_w = new_h; new_h = swap; }
    }
    if (!fine || !small) {
        free(small);
        photo_why = "there isn't enough memory for a picture that big";
        return 0;
    }
    int written = as_png ? stbi_write_png(to, new_w, new_h, parts, small, 0) : stbi_write_jpg(to, new_w, new_h, parts, small, quality);
    free(small);
    photo_wide = new_w;
    photo_high = new_h;
    if (!written) photo_why = "the new picture couldn't be written";
    return written;
}
