/* The sums behind secrets.rv: SHA-256 (FIPS 180-4), HMAC (RFC 2104),
 * PBKDF2 (RFC 8018) and scrypt (RFC 7914). Plain C with no library to
 * install. The tests in secrets.rv check them against the examples those
 * documents print. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* ---- SHA-256 ---- */

typedef struct {
    uint32_t h[8];
    uint64_t length;
    uint8_t block[64];
    size_t used;
} secrets_sha;

static const uint32_t secrets_k[64] = {
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2};

static uint32_t secrets_right(uint32_t x, int n) { return (x >> n) | (x << (32 - n)); }

static void secrets_sha_block(secrets_sha *s, const uint8_t *p) {
    uint32_t w[64], v[8];
    for (int i = 0; i < 16; i++)
        w[i] = (uint32_t)p[i * 4] << 24 | (uint32_t)p[i * 4 + 1] << 16 | (uint32_t)p[i * 4 + 2] << 8 | p[i * 4 + 3];
    for (int i = 16; i < 64; i++) {
        uint32_t a = secrets_right(w[i - 15], 7) ^ secrets_right(w[i - 15], 18) ^ (w[i - 15] >> 3);
        uint32_t b = secrets_right(w[i - 2], 17) ^ secrets_right(w[i - 2], 19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + a + w[i - 7] + b;
    }
    memcpy(v, s->h, sizeof v);
    for (int i = 0; i < 64; i++) {
        uint32_t e = secrets_right(v[4], 6) ^ secrets_right(v[4], 11) ^ secrets_right(v[4], 25);
        uint32_t t1 = v[7] + e + ((v[4] & v[5]) ^ (~v[4] & v[6])) + secrets_k[i] + w[i];
        uint32_t a = secrets_right(v[0], 2) ^ secrets_right(v[0], 13) ^ secrets_right(v[0], 22);
        uint32_t t2 = a + ((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
        memmove(v + 1, v, 7 * sizeof v[0]);
        v[4] += t1;
        v[0] = t1 + t2;
    }
    for (int i = 0; i < 8; i++) s->h[i] += v[i];
}

static void secrets_sha_start(secrets_sha *s) {
    static const uint32_t first[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                                      0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
    memcpy(s->h, first, sizeof first);
    s->length = 0;
    s->used = 0;
}

static void secrets_sha_add(secrets_sha *s, const uint8_t *data, size_t n) {
    s->length += n;
    while (n > 0) {
        size_t take = 64 - s->used;
        if (take > n) take = n;
        memcpy(s->block + s->used, data, take);
        s->used += take;
        data += take;
        n -= take;
        if (s->used == 64) {
            secrets_sha_block(s, s->block);
            s->used = 0;
        }
    }
}

static void secrets_sha_end(secrets_sha *s, uint8_t out[32]) {
    uint64_t bits = s->length * 8;
    uint8_t one = 0x80, zero = 0, size[8];
    secrets_sha_add(s, &one, 1);
    while (s->used != 56) secrets_sha_add(s, &zero, 1);
    for (int i = 0; i < 8; i++) size[i] = (uint8_t)(bits >> (56 - 8 * i));
    secrets_sha_add(s, size, 8);
    for (int i = 0; i < 32; i++) out[i] = (uint8_t)(s->h[i / 4] >> (24 - 8 * (i % 4)));
}

/* ---- HMAC and PBKDF2, with SHA-256 ---- */

typedef struct {
    secrets_sha inner, outer;
} secrets_mac;

static void secrets_mac_start(secrets_mac *m, const uint8_t *key, size_t n) {
    uint8_t k[64] = {0}, pad[64];
    secrets_sha_start(&m->inner);
    if (n > 64) {
        secrets_sha_add(&m->inner, key, n);
        secrets_sha_end(&m->inner, k);
        secrets_sha_start(&m->inner);
    } else {
        memcpy(k, key, n);
    }
    for (int i = 0; i < 64; i++) pad[i] = k[i] ^ 0x36;
    secrets_sha_add(&m->inner, pad, 64);
    for (int i = 0; i < 64; i++) pad[i] = k[i] ^ 0x5c;
    secrets_sha_start(&m->outer);
    secrets_sha_add(&m->outer, pad, 64);
}

static void secrets_mac_end(secrets_mac *m, uint8_t out[32]) {
    secrets_sha_end(&m->inner, out);
    secrets_sha_add(&m->outer, out, 32);
    secrets_sha_end(&m->outer, out);
}

/* PBKDF2 with one round, which is all scrypt asks of it. */
static void secrets_stretch(const uint8_t *password, size_t n, const uint8_t *salt, size_t salt_size,
                            uint8_t *out, size_t size) {
    secrets_mac start;
    secrets_mac_start(&start, password, n);
    for (uint32_t block = 1; size > 0; block++) {
        secrets_mac m = start;
        uint8_t number[4] = {(uint8_t)(block >> 24), (uint8_t)(block >> 16), (uint8_t)(block >> 8), (uint8_t)block};
        uint8_t got[32];
        size_t take = size < 32 ? size : 32;
        secrets_sha_add(&m.inner, salt, salt_size);
        secrets_sha_add(&m.inner, number, 4);
        secrets_mac_end(&m, got);
        memcpy(out, got, take);
        out += take;
        size -= take;
    }
}

/* ---- scrypt ---- */

static uint32_t secrets_left(uint32_t x, int n) { return (x << n) | (x >> (32 - n)); }

static void secrets_salsa(uint32_t b[16]) {
    uint32_t x[16];
    memcpy(x, b, sizeof x);
#define SECRETS_MIX(a, b, c, d)            \
    x[b] ^= secrets_left(x[a] + x[d], 7);  \
    x[c] ^= secrets_left(x[b] + x[a], 9);  \
    x[d] ^= secrets_left(x[c] + x[b], 13); \
    x[a] ^= secrets_left(x[d] + x[c], 18);
    for (int i = 0; i < 4; i++) {
        SECRETS_MIX(0, 4, 8, 12)
        SECRETS_MIX(5, 9, 13, 1)
        SECRETS_MIX(10, 14, 2, 6)
        SECRETS_MIX(15, 3, 7, 11)
        SECRETS_MIX(0, 1, 2, 3)
        SECRETS_MIX(5, 6, 7, 4)
        SECRETS_MIX(10, 11, 8, 9)
        SECRETS_MIX(15, 12, 13, 14)
    }
#undef SECRETS_MIX
    for (int i = 0; i < 16; i++) b[i] += x[i];
}

/* Mix 2r blocks of 16 words from `in` into `out`. */
static void secrets_mix_blocks(const uint32_t *in, uint32_t *out, size_t r) {
    uint32_t x[16];
    memcpy(x, in + (2 * r - 1) * 16, sizeof x);
    for (size_t i = 0; i < 2 * r; i++) {
        for (int j = 0; j < 16; j++) x[j] ^= in[i * 16 + j];
        secrets_salsa(x);
        memcpy(out + (i / 2 + (i % 2) * r) * 16, x, sizeof x);
    }
}

/* False if there isn't enough memory. n is a power of 2. */
static bool secrets_scrypt(const uint8_t *password, size_t password_size, const uint8_t *salt, size_t salt_size,
                           size_t n, size_t r, size_t p, uint8_t *out, size_t size) {
    size_t words = 32 * r;
    uint8_t *b = malloc(p * words * 4);
    uint32_t *v = malloc(n * words * 4);
    uint32_t *x = malloc(words * 4);
    uint32_t *y = malloc(words * 4);
    bool enough = b && v && x && y;
    if (enough) {
        secrets_stretch(password, password_size, salt, salt_size, b, p * words * 4);
        for (size_t part = 0; part < p; part++) {
            uint8_t *own = b + part * words * 4;
            for (size_t i = 0; i < words; i++)
                x[i] = (uint32_t)own[i * 4] | (uint32_t)own[i * 4 + 1] << 8 | (uint32_t)own[i * 4 + 2] << 16 |
                       (uint32_t)own[i * 4 + 3] << 24;
            for (size_t i = 0; i < n; i++) {
                memcpy(v + i * words, x, words * 4);
                secrets_mix_blocks(x, y, r);
                uint32_t *swap = x;
                x = y;
                y = swap;
            }
            for (size_t i = 0; i < n; i++) {
                const uint32_t *back = v + (x[(2 * r - 1) * 16] & (n - 1)) * words;
                for (size_t j = 0; j < words; j++) x[j] ^= back[j];
                secrets_mix_blocks(x, y, r);
                uint32_t *swap = x;
                x = y;
                y = swap;
            }
            for (size_t i = 0; i < words; i++)
                for (int j = 0; j < 4; j++) own[i * 4 + j] = (uint8_t)(x[i] >> (8 * j));
        }
        secrets_stretch(password, password_size, b, p * words * 4, out, size);
    }
    free(b);
    free(v);
    free(x);
    free(y);
    return enough;
}

/* ---- What secrets.rv calls ---- */

static char secrets_text[129];

static const char *secrets_hex(const uint8_t *bytes, size_t n) {
    for (size_t i = 0; i < n; i++) snprintf(secrets_text + i * 2, 3, "%02x", bytes[i]);
    return secrets_text;
}

static const char *secrets_sha256(const char *text) {
    secrets_sha s;
    uint8_t out[32];
    secrets_sha_start(&s);
    secrets_sha_add(&s, (const uint8_t *)text, strlen(text));
    secrets_sha_end(&s, out);
    return secrets_hex(out, 32);
}

static const char *secrets_hmac(const char *text, const char *key) {
    secrets_mac m;
    uint8_t out[32];
    secrets_mac_start(&m, (const uint8_t *)key, strlen(key));
    secrets_sha_add(&m.inner, (const uint8_t *)text, strlen(text));
    secrets_mac_end(&m, out);
    return secrets_hex(out, 32);
}

/* The salt goes in as the text it is. NULL if there isn't enough memory. */
static const char *secrets_slow_hash(const char *password, const char *salt, int n, int r, int p) {
    uint8_t out[64];
    if (!secrets_scrypt((const uint8_t *)password, strlen(password), (const uint8_t *)salt, strlen(salt), (size_t)n,
                        (size_t)r, (size_t)p, out, sizeof out))
        return NULL;
    return secrets_hex(out, sizeof out);
}

/* Compare every character, so the time taken doesn't tell how many match. */
static bool secrets_same(const char *a, const char *b) {
    size_t n = strlen(a);
    unsigned char different = 0;
    if (n != strlen(b)) return false;
    for (size_t i = 0; i < n; i++) different |= (unsigned char)(a[i] ^ b[i]);
    return different == 0;
}

/* Is a `test` block running right now? Rove's runtime keeps rv_in_test, and
 * only sets it between the start and the end of one under `rove test`. */
static bool secrets_in_test(void) { return rv_in_test; }
