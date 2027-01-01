/* The computer's half of the game package: a window, OpenGL 3.3, keys and
 * sound. game.js is the same for a browser. Both only do what game.rv asks.
 *
 * Nothing is needed to build it: SDL2 is looked for when a game opens its
 * window (libSDL2 on Linux, brew install sdl2 on a Mac), and OpenGL comes
 * through SDL. */
#ifndef ROVE_GAME_H
#define ROVE_GAME_H
#include <dlfcn.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "letters.h"
#include "blocks.h"
#include "models.h"
#include "pictures.h"

/* ---- The parts of SDL2 and OpenGL that are used ---- */
typedef unsigned int GLuint, GLenum;
typedef int GLint, GLsizei;
typedef float GLfloat;
typedef unsigned char GLubyte, GLboolean;
typedef intptr_t GLintptr, GLsizeiptr;

typedef union { uint32_t type; uint8_t b[128]; int32_t i[32]; float f[32]; int16_t s[64]; } RgEvent;
typedef struct { int freq; uint16_t format; uint8_t channels, silence; uint16_t samples, pad; uint32_t size; void (*fill)(void *, uint8_t *, int); void *data; } RgAudio;

#define RG_SDL(X) \
    X(int, SDL_Init, (uint32_t)) X(void, SDL_Quit, (void)) X(const char *, SDL_GetError, (void)) \
    X(void *, SDL_CreateWindow, (const char *, int, int, int, int, uint32_t)) X(void, SDL_DestroyWindow, (void *)) \
    X(int, SDL_GL_SetAttribute, (int, int)) X(void *, SDL_GL_CreateContext, (void *)) X(void *, SDL_GL_GetProcAddress, (const char *)) \
    X(void, SDL_GL_SwapWindow, (void *)) X(int, SDL_GL_SetSwapInterval, (int)) X(void, SDL_GL_GetDrawableSize, (void *, int *, int *)) \
    X(void, SDL_GetWindowSize, (void *, int *, int *)) X(int, SDL_PollEvent, (RgEvent *)) X(uint64_t, SDL_GetPerformanceCounter, (void)) \
    X(uint64_t, SDL_GetPerformanceFrequency, (void)) X(const char *, SDL_GetKeyName, (int32_t)) X(int, SDL_SetRelativeMouseMode, (int)) \
    X(int, SDL_NumJoysticks, (void)) X(void *, SDL_GameControllerOpen, (int)) X(int16_t, SDL_GameControllerGetAxis, (void *, int)) \
    X(uint8_t, SDL_GameControllerGetButton, (void *, int)) X(uint32_t, SDL_OpenAudioDevice, (const char *, int, const RgAudio *, RgAudio *, int)) \
    X(void, SDL_PauseAudioDevice, (uint32_t, int)) X(void, SDL_LockAudioDevice, (uint32_t)) X(void, SDL_UnlockAudioDevice, (uint32_t)) \
    X(char *, SDL_GetPrefPath, (const char *, const char *)) X(int, SDL_SetWindowFullscreen, (void *, uint32_t)) X(int, SDL_SetHint, (const char *, const char *))
#define X(back, name, takes) static back(*rg_##name) takes;
RG_SDL(X)
#undef X

#define RG_GL(X) \
    X(void, Scissor, (GLint, GLint, GLsizei, GLsizei)) X(void, Enable, (GLenum)) X(void, Disable, (GLenum)) X(void, DepthFunc, (GLenum)) X(void, DepthMask, (GLboolean)) X(void, BlendFunc, (GLenum, GLenum)) \
    X(void, CullFace, (GLenum)) X(void, PolygonOffset, (GLfloat, GLfloat)) X(void, Viewport, (GLint, GLint, GLsizei, GLsizei)) \
    X(void, ClearColor, (GLfloat, GLfloat, GLfloat, GLfloat)) X(void, Clear, (GLuint)) X(void, DrawArrays, (GLenum, GLint, GLsizei)) \
    X(void, DrawElements, (GLenum, GLsizei, GLenum, const void *)) X(void, DrawElementsInstanced, (GLenum, GLsizei, GLenum, const void *, GLsizei)) \
    X(void, ReadPixels, (GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *)) X(void, PixelStorei, (GLenum, GLint)) X(void, GetIntegerv, (GLenum, GLint *)) \
    X(void, DrawBuffer, (GLenum)) X(void, ReadBuffer, (GLenum)) \
    X(GLuint, CreateShader, (GLenum)) X(void, ShaderSource, (GLuint, GLsizei, const char *const *, const GLint *)) X(void, CompileShader, (GLuint)) \
    X(void, GetShaderInfoLog, (GLuint, GLsizei, GLsizei *, char *)) X(GLuint, CreateProgram, (void)) X(void, AttachShader, (GLuint, GLuint)) \
    X(void, LinkProgram, (GLuint)) X(void, GetProgramiv, (GLuint, GLenum, GLint *)) X(void, GetProgramInfoLog, (GLuint, GLsizei, GLsizei *, char *)) \
    X(void, UseProgram, (GLuint)) X(void, GetActiveUniform, (GLuint, GLuint, GLsizei, GLsizei *, GLint *, GLenum *, char *)) \
    X(GLint, GetUniformLocation, (GLuint, const char *)) X(void, Uniform1i, (GLint, GLint)) X(void, Uniform4fv, (GLint, GLsizei, const GLfloat *)) \
    X(void, UniformMatrix4fv, (GLint, GLsizei, GLboolean, const GLfloat *)) X(void, GenTextures, (GLsizei, GLuint *)) X(void, DeleteTextures, (GLsizei, const GLuint *)) \
    X(void, BindTexture, (GLenum, GLuint)) X(void, ActiveTexture, (GLenum)) X(void, TexParameteri, (GLenum, GLenum, GLint)) \
    X(void, TexImage2D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *)) \
    X(void, GenFramebuffers, (GLsizei, GLuint *)) X(void, DeleteFramebuffers, (GLsizei, const GLuint *)) X(void, BindFramebuffer, (GLenum, GLuint)) \
    X(void, FramebufferTexture2D, (GLenum, GLenum, GLenum, GLuint, GLint)) X(void, FramebufferRenderbuffer, (GLenum, GLenum, GLenum, GLuint)) \
    X(GLenum, CheckFramebufferStatus, (GLenum)) X(void, BlitFramebuffer, (GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLuint, GLenum)) \
    X(void, GenRenderbuffers, (GLsizei, GLuint *)) X(void, DeleteRenderbuffers, (GLsizei, const GLuint *)) X(void, BindRenderbuffer, (GLenum, GLuint)) \
    X(void, RenderbufferStorageMultisample, (GLenum, GLsizei, GLenum, GLsizei, GLsizei)) X(void, GenVertexArrays, (GLsizei, GLuint *)) \
    X(void, BindVertexArray, (GLuint)) X(void, GenBuffers, (GLsizei, GLuint *)) X(void, BindBuffer, (GLenum, GLuint)) \
    X(void, BufferData, (GLenum, GLsizeiptr, const void *, GLenum)) X(void, BufferSubData, (GLenum, GLintptr, GLsizeiptr, const void *)) \
    X(void, EnableVertexAttribArray, (GLuint)) X(void, VertexAttribPointer, (GLuint, GLint, GLenum, GLboolean, GLsizei, const void *)) \
    X(void, VertexAttribDivisor, (GLuint, GLuint)) \
    X(void, TexImage3D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *)) \
    X(void, TexSubImage3D, (GLenum, GLint, GLint, GLint, GLint, GLsizei, GLsizei, GLsizei, GLenum, GLenum, const void *)) \
    X(void, TexSubImage2D, (GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, const void *)) X(void, GenerateMipmap, (GLenum))
#define X(back, name, takes) static back(*gl##name) takes;
RG_GL(X)
#undef X

enum { RG_FLOAT = 0x1406, RG_UINT = 0x1405, RG_TEX = 0x0DE1, RG_PILE = 0x8C1A, RG_ARRAY = 0x8892, RG_ELEMENTS = 0x8893, RG_FRAME = 0x8D40, RG_BUFFER = 0x8D41, RG_COLOR_AT = 0x8CE0, RG_DEPTH_AT = 0x8D00, RG_TRIANGLES = 4 };

/* A list that grows. */
#define RG_LIST(type) struct { type *at; int n, room; }
#define RG_ADD(list, value) do { if ((list).n == (list).room) { (list).room = (list).room ? (list).room * 2 : 64; (list).at = realloc((list).at, sizeof *(list).at * (size_t)(list).room); if (!(list).at) { fputs("the computer ran out of memory for the game\n", stderr); exit(1); } } (list).at[(list).n++] = (value); } while (0)

typedef struct { int kind, unit, shared; GLint at; } RgPlace;
typedef struct { GLuint p, shaders[2]; RG_LIST(RgPlace) places; } RgProgram;
typedef struct { int w, h, color, depth; GLuint f, buffers[2]; } RgTarget;
typedef struct { GLuint vao; int n; float r; GLuint at[2]; } RgMesh;
typedef struct { RG_LIST(float) data; RG_LIST(float) shown; GLuint buffer; GLsizeiptr size; bool dirty; } RgBatch;
typedef struct { char name[40]; float v[4]; int m, t; } RgShared;
typedef struct { double freq, slide, at; double seconds, wait; float loud, low; int shape; bool on; } RgNote;
typedef struct { float *at; int n; double rate; } RgClip;
typedef struct { int clip; double at, pitch; float loud, want; bool loop, on; } RgVoice;
typedef struct { double freq, want, at; float loud, want_loud, low, low2; int shape; bool on; } RgHum;

static struct {
    void *sdl, *window, *context, *pad; bool open, quit; char problem[4000];
    RG_LIST(RgProgram) programs; RG_LIST(RgTarget) targets; RG_LIST(GLuint) textures; RG_LIST(RgMesh) meshes; RG_LIST(RgBatch) batches; RG_LIST(RgShared) shared;
    float mats[16][16]; GLuint empty; int w, h, ww, wh; double triangles;
    RG_LIST(float) corners; RG_LIST(unsigned) order; double place[12], size[3], paint[5]; float r; double base[12];
    RG_LIST(float) flat; GLuint flat_program, flat_vao, flat_buffer, letters;
    char down[64][16], fresh[64][16], pressed[64][16]; int downs, freshes, presses; double mouse[5], moved[3];
    uint32_t audio; RgNote notes[48]; RgHum hums[16]; RgVoice voices[32]; RG_LIST(RgClip) clips; float loud, level; uint32_t seed; bool grabbed, wants;
} rg = {.loud = 1, .level = 1, .seed = 12345};

static const char *rg_problem(void) { return rg.problem; }
static bool rg_fail(const char *why) { snprintf(rg.problem, sizeof rg.problem, "%s", why); return false; }

/* ---- Sound: notes and hums, added up 44,100 times a second ---- */
static float rg_wave(int shape, double at, double freq, float *low) {
    double f = at - floor(at);
    switch (shape) {
    case 0: return (float)sin(f * 6.283185307);
    case 1: return (float)(f < .5 ? f * 4 - 1 : 3 - f * 4);
    case 2: return (float)(f * 2 - 1) * .7f;
    case 3: return f < .5 ? .6f : -.6f;
    default: {
        rg.seed = rg.seed * 1664525u + 1013904223u;
        float white = (float)(rg.seed >> 8) / 8388608.f - 1.f, k = (float)(1 - exp(-6.283 * freq / 44100));
        return *low += (white - *low) * k;
    }
    }
}
static void rg_fill(void *data, uint8_t *out, int bytes) {
    (void)data;
    float *o = (float *)(void *)out;
    const double each = 1. / 44100;
    for (int i = 0; i < bytes / 4; i++) {
        float sum = 0;
        for (int k = 0; k < 48; k++) {
            RgNote *n = &rg.notes[k];
            if (!n->on) continue;
            if (n->wait > 0) { n->wait -= each; continue; }
            double t = n->at / n->seconds;
            if (t >= 1) { n->on = false; continue; }
            double freq = n->slide > 0 ? n->freq * pow(n->slide / n->freq, t) : n->freq, rise = fmin(.012, n->seconds / 4);
            double env = n->at < rise ? n->at / rise : exp(-6.5 * (n->at - rise) / n->seconds);
            static double turn[48];
            if (n->at == 0) turn[k] = 0;
            turn[k] += freq * each;
            sum += rg_wave(n->shape, turn[k], freq, &n->low) * n->loud * (float)env;
            n->at += each;
        }
        for (int k = 0; k < 16; k++) {
            RgHum *h = &rg.hums[k];
            if (!h->on) continue;
            h->freq += (h->want - h->freq) * .0005; h->loud += (h->want_loud - h->loud) * .0004f; h->at += h->freq * each;
            float v = rg_wave(h->shape, h->at, h->freq, &h->low);
            if (h->shape < 4) v = h->low2 += (v - h->low2) * .12f;
            sum += v * h->loud;
        }
        for (int k = 0; k < 32; k++) {
            RgVoice *v = &rg.voices[k];
            if (!v->on) continue;
            RgClip *c = &rg.clips.at[v->clip];
            v->loud += (v->want - v->loud) * .0008f;
            int a = (int)v->at, b = a + 1;
            if (a >= c->n) { if (!v->loop) { v->on = false; continue; } v->at = fmod(v->at, c->n); a = (int)v->at; b = a + 1; }
            if (b >= c->n) b = v->loop ? 0 : a;
            sum += (c->at[a] + (c->at[b] - c->at[a]) * (float)(v->at - a)) * v->loud;
            v->at += v->pitch * c->rate * each;
        }
        sum *= rg.loud;
        float over = fabsf(sum); /* quieter for a moment when it's all too loud */
        rg.level = over > rg.level ? over : fmaxf(1.f, rg.level * .99995f);
        o[i] = sum / rg.level * .8f;
    }
}
static void rg_tone(double pitch, double slide, double seconds, double loud, int shape, double wait) {
    if (!rg.audio) return;
    rg_SDL_LockAudioDevice(rg.audio);
    int spot = 0;
    for (int k = 0; k < 48; k++) { if (!rg.notes[k].on) { spot = k; break; } if (rg.notes[k].at > rg.notes[spot].at) spot = k; }
    rg.notes[spot] = (RgNote){.freq = fmax(pitch, 1), .slide = slide, .seconds = fmax(seconds, .01), .wait = wait, .loud = (float)loud, .shape = shape, .on = true};
    rg_SDL_UnlockAudioDevice(rg.audio);
}
static void rg_hum(int id, double pitch, double loud, int shape) {
    if (!rg.audio || id < 0 || id > 15) return;
    rg_SDL_LockAudioDevice(rg.audio);
    RgHum *h = &rg.hums[id];
    if (!h->on) { h->on = true; h->freq = pitch; }
    h->want = pitch; h->want_loud = (float)loud; h->shape = shape;
    rg_SDL_UnlockAudioDevice(rg.audio);
}
/* Reads a .wav. Gives back its number, -1 when it isn't there, -2 when it isn't a plain .wav. */
static int rg_clip(const char *path) {
    int file = rm_open(path);
    if (file < 0) return -1;
    unsigned char *d = rm_files[file].at;
    size_t size = (size_t)rm_files[file].n, at = 12;
    int ways = 0, deep = 0, how = 0;
    RgClip c = {0};
    if (size > 44 && !memcmp(d, "RIFF", 4) && !memcmp(d + 8, "WAVE", 4)) while (at + 8 <= size) {
        uint32_t n, rate; uint16_t s;
        memcpy(&n, d + at + 4, 4);
        unsigned char *p = d + at + 8;
        if (n > size - at - 8) n = (uint32_t)(size - at - 8);
        if (!memcmp(d + at, "fmt ", 4) && n >= 16) {
            memcpy(&s, p, 2); how = s; memcpy(&s, p + 2, 2); ways = s; memcpy(&rate, p + 4, 4); c.rate = rate; memcpy(&s, p + 14, 2); deep = s;
            if (how == 0xFFFE && n >= 26) { memcpy(&s, p + 24, 2); how = s; }
        } else if (!memcmp(d + at, "data", 4) && ways > 0 && c.rate > 0 && ((how == 1 && (deep == 8 || deep == 16 || deep == 24 || deep == 32)) || (how == 3 && deep == 32))) {
            int each = deep / 8;
            c.n = (int)(n / (uint32_t)(each * ways));
            if (c.n < 1 || !(c.at = malloc(sizeof(float) * (size_t)c.n))) break;
            for (int i = 0; i < c.n; i++) {
                float sum = 0;
                for (int k = 0; k < ways; k++) {
                    unsigned char *q = p + (size_t)(i * ways + k) * (size_t)each;
                    float v; int32_t w;
                    if (how == 3) { memcpy(&v, q, 4); if (!isfinite(v)) v = 0; }
                    else if (deep == 8) v = (float)(q[0] - 128) / 128.f;
                    else { w = 0; memcpy((unsigned char *)&w + (4 - each), q, (size_t)each); v = (float)w / 2147483648.f; }
                    sum += v;
                }
                c.at[i] = sum / (float)ways;
            }
            break;
        }
        at += 8 + (size_t)n + (n & 1);
    }
    rm_close(file);
    if (!c.at) return -2;
    if (rg.audio) rg_SDL_LockAudioDevice(rg.audio);
    RG_ADD(rg.clips, c);
    if (rg.audio) rg_SDL_UnlockAudioDevice(rg.audio);
    return rg.clips.n - 1;
}
static int rg_play(int clip, double loud, double pitch, bool loop) {
    if (!rg.audio) return 0;
    rg_SDL_LockAudioDevice(rg.audio);
    int spot = 0;
    for (int k = 0; k < 32; k++) { if (!rg.voices[k].on) { spot = k; break; } if (!rg.voices[k].loop && (rg.voices[spot].loop || rg.voices[k].at > rg.voices[spot].at)) spot = k; }
    rg.voices[spot] = (RgVoice){.clip = clip, .pitch = fmax(pitch, .01), .loud = loop ? 0 : (float)loud, .want = (float)loud, .loop = loop, .on = true};
    rg_SDL_UnlockAudioDevice(rg.audio);
    return spot;
}
static void rg_stop(int voice) { if (rg.audio) { rg_SDL_LockAudioDevice(rg.audio); rg.voices[voice].on = false; rg_SDL_UnlockAudioDevice(rg.audio); } }
static void rg_loud(double v) { rg.loud = (float)v; }

/* ---- The window ---- */
static void rg_fit(void) {
    rg_SDL_GL_GetDrawableSize(rg.window, &rg.w, &rg.h);
    rg_SDL_GetWindowSize(rg.window, &rg.ww, &rg.wh);
    if (rg.w < 1) rg.w = 1;
    if (rg.h < 1) rg.h = 1;
}
static bool rg_flat_start(void);
static bool rg_open(const char *title, int wide, int high) {
    const char *names[] = {"libSDL2-2.0.so.0", "libSDL2.so", "libSDL2-2.0.0.dylib", "/opt/homebrew/lib/libSDL2-2.0.0.dylib", "/usr/local/lib/libSDL2-2.0.0.dylib", "/Library/Frameworks/SDL2.framework/SDL2"};
    for (size_t i = 0; i < sizeof names / sizeof *names && !rg.sdl; i++) rg.sdl = dlopen(names[i], RTLD_NOW);
    if (!rg.sdl) return rg_fail("SDL2 isn't on this computer. Install it with: sudo apt install libsdl2-2.0-0 (Linux) or brew install sdl2 (Mac)");
#define X(back, name, takes) *(void **)(&rg_##name) = dlsym(rg.sdl, #name); if (!rg_##name) return rg_fail("this SDL2 is too old for games: it has no " #name);
    RG_SDL(X)
#undef X
    rg_SDL_SetHint("SDL_VIDEO_HIGHDPI_DISABLED", "0");
    if (rg_SDL_Init(0x20) != 0) return rg_fail(rg_SDL_GetError());
    rg_SDL_Init(0x10 | 0x2000); /* sound and gamepads: a game goes on without them */
    int want[][2] = {{17, 3}, {18, 3}, {21, 1}, {20, 2}, {6, 0}, {5, 1}}; /* OpenGL 3.3 core */
    for (size_t i = 0; i < sizeof want / sizeof *want; i++) rg_SDL_GL_SetAttribute(want[i][0], want[i][1]);
    const char *size = getenv("SIZE");
    if (size) sscanf(size, "%dx%d", &wide, &high);
    rg.window = rg_SDL_CreateWindow(title, 0x2FFF0000, 0x2FFF0000, wide, high, 0x2 | 0x20 | 0x2000);
    if (!rg.window) return rg_fail(rg_SDL_GetError());
    rg.context = rg_SDL_GL_CreateContext(rg.window);
    if (!rg.context) return rg_fail("this computer has no OpenGL 3.3, which the game's graphics need");
#define X(back, name, takes) *(void **)(&gl##name) = rg_SDL_GL_GetProcAddress("gl" #name); if (!gl##name) return rg_fail("this computer's OpenGL has no gl" #name);
    RG_GL(X)
#undef X
    rg_SDL_GL_SetSwapInterval(1);
    rg_fit();
    glGenVertexArrays(1, &rg.empty);
    RG_ADD(rg.programs, (RgProgram){0}); RG_ADD(rg.targets, (RgTarget){0}); RG_ADD(rg.textures, 0); RG_ADD(rg.meshes, (RgMesh){0}); RG_ADD(rg.batches, (RgBatch){0});
    if (rg_SDL_NumJoysticks() > 0) rg.pad = rg_SDL_GameControllerOpen(0);
    RgAudio ask = {.freq = 44100, .format = 0x8120, .channels = 1, .samples = 1024, .fill = rg_fill}, got;
    rg.audio = rg_SDL_OpenAudioDevice(NULL, 0, &ask, &got, 0);
    if (rg.audio) rg_SDL_PauseAudioDevice(rg.audio, 0);
    rg.open = rg_flat_start();
    return rg.open;
}
static void rg_close(void) {
    if (!rg.window) return;
    rg_SDL_DestroyWindow(rg.window); rg_SDL_Quit(); rg.window = NULL;
}
static int rg_width(void) { return rg.w; }
static int rg_height(void) { return rg.h; }
static double rg_wide(void) { return rg.ww; }
static double rg_high(void) { return rg.wh; }
static double rg_time(void) { return (double)rg_SDL_GetPerformanceCounter() / (double)rg_SDL_GetPerformanceFrequency(); }

/* ---- Keys, mouse and gamepad ---- */
static bool rg_has(char list[64][16], int n, const char *name) { for (int i = 0; i < n; i++) if (!strcmp(list[i], name)) return true; return false; }
static void rg_key(const char *name, bool down) {
    if (down) {
        if (rg_has(rg.down, rg.downs, name)) return;
        if (rg.downs < 64) snprintf(rg.down[rg.downs++], 16, "%s", name);
        if (rg.freshes < 64) snprintf(rg.fresh[rg.freshes++], 16, "%s", name);
    } else for (int i = 0; i < rg.downs; i++) if (!strcmp(rg.down[i], name)) { rg.downs--; if (i < rg.downs) memcpy(rg.down[i], rg.down[rg.downs], 16); break; }
}
static void rg_key_of(int32_t code, char *out) {
    static const struct { int32_t code; const char *name; } known[] = {{1073741904, "left"}, {1073741903, "right"}, {1073741906, "up"}, {1073741905, "down"}, {32, "space"}, {13, "enter"}, {27, "escape"}, {9, "tab"}, {8, "backspace"}, {1073742049, "shift"}, {1073742053, "shift"}, {1073742048, "ctrl"}, {1073742052, "ctrl"}};
    for (size_t i = 0; i < sizeof known / sizeof *known; i++) if (known[i].code == code) { strcpy(out, known[i].name); return; }
    snprintf(out, 16, "%s", rg_SDL_GetKeyName(code));
    for (char *c = out; *c; c++) if (*c >= 'A' && *c <= 'Z') *c = (char)(*c + 32);
}
static double rg_pad_axis(int i) { if (!rg.pad) return 0; double v = rg_SDL_GameControllerGetAxis(rg.pad, i) / 32767.; return fabs(v) < .16 ? 0 : v; }
static bool rg_next(void) {
    RgEvent e;
    char name[16];
    static const char *const buttons[] = {"mouse", "mouse", "middle", "mouse2"};
    while (rg_SDL_PollEvent(&e)) switch (e.type) {
        case 0x100: rg.quit = true; break;
        case 0x200: if (e.b[12] == 6) rg_fit(); if (e.b[12] == 13) rg.downs = 0; break;
        case 0x300: case 0x301:
            rg_key_of(e.i[5], name);
            if (e.type == 0x300 && !strcmp(name, "f11") && !e.b[13]) { static bool full; full = !full; rg_SDL_SetWindowFullscreen(rg.window, full ? 0x1001 : 0); }
            if (e.type == 0x300 && !strcmp(name, "escape") && rg.grabbed) { rg_SDL_SetRelativeMouseMode(0); rg.grabbed = false; }
            rg_key(name, e.type == 0x300); break;
        case 0x400: rg.mouse[0] = e.i[5]; rg.mouse[1] = e.i[6]; rg.mouse[2] += e.i[7]; rg.mouse[3] += e.i[8]; break;
        case 0x401: case 0x402:
            rg.mouse[0] = e.i[5]; rg.mouse[1] = e.i[6];
            if (e.b[16] < 4) rg_key(buttons[e.b[16]], e.type == 0x401);
            if (rg.wants && !rg.grabbed && e.type == 0x401) { rg_SDL_SetRelativeMouseMode(1); rg.grabbed = true; }
            break;
        case 0x403: rg.mouse[4] -= e.i[5]; break;
        case 0x653: if (!rg.pad) rg.pad = rg_SDL_GameControllerOpen(e.i[2]); break;
        default: break;
    }
    if (rg.pad) {
        static const char *const names[] = {"space", "e", "f", "r"};
        static bool was[4];
        for (int i = 0; i < 4; i++) { bool on = rg_SDL_GameControllerGetButton(rg.pad, i); if (on != was[i]) rg_key(names[i], on); was[i] = on; }
    }
    memcpy(rg.pressed, rg.fresh, sizeof rg.fresh); rg.presses = rg.freshes; rg.freshes = 0;
    for (int i = 0; i < 3; i++) { rg.moved[i] = rg.mouse[2 + i]; rg.mouse[2 + i] = 0; }
    rg.flat.n = 0;
    return !rg.quit;
}
static bool rg_down(const char *name) { return rg_has(rg.down, rg.downs, name); }
static bool rg_pressed(const char *name) { return rg_has(rg.pressed, rg.presses, name); }
static double rg_axis(int i) {
    if (i < 2) return rg.mouse[i];
    if (i < 5) return rg.moved[i - 2];
    if (i == 5) return rg_pad_axis(0);
    if (i == 6) return -rg_pad_axis(1);
    if (i == 9) return rg_pad_axis(2);
    if (i == 10) return rg_pad_axis(3);
    return 0;
}
static void rg_button(const char *key, const char *label) { (void)key; (void)label; }
static void rg_grab(bool on) { rg.wants = on; if (!on && rg.grabbed) { rg_SDL_SetRelativeMouseMode(0); rg.grabbed = false; } }

/* ---- Shaders ---- */
static int rg_program(const char *vs, const char *fs) {
    RgProgram q = {0};
    q.p = glCreateProgram();
    const char *texts[] = {vs, fs};
    for (int i = 0; i < 2; i++) {
        const char *both[] = {"#version 330 core\n", texts[i]};
        q.shaders[i] = glCreateShader(i ? 0x8B30 : 0x8B31);
        glShaderSource(q.shaders[i], 2, both, NULL); glCompileShader(q.shaders[i]); glAttachShader(q.p, q.shaders[i]);
    }
    glLinkProgram(q.p);
    RG_ADD(rg.programs, q);
    return rg.programs.n - 1;
}
static int rg_find(const char *name) {
    for (int i = 0; i < rg.shared.n; i++) if (!strcmp(rg.shared.at[i].name, name)) return i;
    RgShared s = {.m = -1};
    snprintf(s.name, sizeof s.name, "%s", name);
    RG_ADD(rg.shared, s);
    return rg.shared.n - 1;
}
static bool rg_built(int i) {
    RgProgram *q = &rg.programs.at[i];
    GLint fine = 0, n = 0;
    glGetProgramiv(q->p, 0x8B82, &fine);
    if (!fine) {
        rg.problem[0] = 0;
        glGetShaderInfoLog(q->shaders[0], 1200, NULL, rg.problem); glGetShaderInfoLog(q->shaders[1], 1200, NULL, rg.problem + strlen(rg.problem)); glGetProgramInfoLog(q->p, 1200, NULL, rg.problem + strlen(rg.problem));
        return false;
    }
    glUseProgram(q->p);
    glGetProgramiv(q->p, 0x8B86, &n);
    int unit = 0;
    for (int k = 0; k < n; k++) {
        char name[40], one[52]; GLint size; GLenum type;
        glGetActiveUniform(q->p, (GLuint)k, sizeof name, NULL, &size, &type, name);
        char *bracket = strchr(name, '[');
        if (bracket) *bracket = 0;
        if (type == 0x8B5E || type == 0x8B62 || type == 0x8DC1) { glUniform1i(glGetUniformLocation(q->p, name), unit); RG_ADD(q->places, ((RgPlace){.kind = type == 0x8DC1 ? 3 : 2, .unit = unit++, .shared = rg_find(name)})); }
        else if (type == 0x8B5C) RG_ADD(q->places, ((RgPlace){.kind = 1, .at = glGetUniformLocation(q->p, name), .shared = rg_find(name)}));
        else for (int j = 0; j < size; j++) { if (size > 1) snprintf(one, sizeof one, "%s[%d]", name, j); else snprintf(one, sizeof one, "%s", name); RG_ADD(q->places, ((RgPlace){.at = glGetUniformLocation(q->p, one), .shared = rg_find(one)})); }
    }
    return true;
}
static void rg_use(int i) {
    RgProgram *q = &rg.programs.at[i];
    glUseProgram(q->p);
    for (int k = 0; k < q->places.n; k++) {
        RgPlace *u = &q->places.at[k]; RgShared *s = &rg.shared.at[u->shared];
        if (u->kind == 0) glUniform4fv(u->at, 1, s->v);
        else if (u->kind == 1) { if (s->m >= 0) glUniformMatrix4fv(u->at, 1, 0, rg.mats[s->m]); }
        else { glActiveTexture(0x84C0 + (GLenum)u->unit); glBindTexture(u->kind == 3 ? RG_PILE : RG_TEX, rg.textures.at[s->t]); }
    }
}
static void rg_share(const char *name, double a, double b, double c, double d) { float *v = rg.shared.at[rg_find(name)].v; v[0] = (float)a; v[1] = (float)b; v[2] = (float)c; v[3] = (float)d; }
static void rg_share_list(const char *name, int i, double a, double b, double c, double d) { char one[52]; snprintf(one, sizeof one, "%.36s[%d]", name, i); rg_share(one, a, b, c, d); }
static void rg_share_matrix(const char *name, int m) { rg.shared.at[rg_find(name)].m = m; }
static void rg_share_texture(const char *name, int t) { rg.shared.at[rg_find(name)].t = t; }

/* ---- Matrices, kept by number ---- */
static void rg_eye(int i, double fov, double wide, double near, double far, double ox, double oy) { float *m = rg.mats[i]; double f = 1 / tan(fov / 2); memset(m, 0, 64); m[0] = (float)(f / wide); m[5] = (float)f; m[8] = (float)ox; m[9] = (float)oy; m[10] = (float)((far + near) / (near - far)); m[11] = -1; m[14] = (float)(2 * far * near / (near - far)); }
static void rg_flat(int i, double w, double h, double near, double far) { float *m = rg.mats[i]; memset(m, 0, 64); m[0] = (float)(1 / w); m[5] = (float)(1 / h); m[10] = (float)(-2 / (far - near)); m[14] = (float)(-(far + near) / (far - near)); m[15] = 1; }
static void rg_look(int i, double ex, double ey, double ez, double fx, double fy, double fz, double ux, double uy, double uz) {
    double sx = fy * uz - fz * uy, sy = fz * ux - fx * uz, sz = fx * uy - fy * ux, n = sqrt(sx * sx + sy * sy + sz * sz);
    if (n == 0) n = 1;
    sx /= n; sy /= n; sz /= n;
    double vx = sy * fz - sz * fy, vy = sz * fx - sx * fz, vz = sx * fy - sy * fx;
    double all[] = {sx, vx, -fx, 0, sy, vy, -fy, 0, sz, vz, -fz, 0, -(sx * ex + sy * ey + sz * ez), -(vx * ex + vy * ey + vz * ez), fx * ex + fy * ey + fz * ez, 1};
    for (int k = 0; k < 16; k++) rg.mats[i][k] = (float)all[k];
}
static void rg_times(int i, int a, int b) { float o[16], *A = rg.mats[a], *B = rg.mats[b]; for (int c = 0; c < 4; c++) for (int r = 0; r < 4; r++) o[c * 4 + r] = A[r] * B[c * 4] + A[4 + r] * B[c * 4 + 1] + A[8 + r] * B[c * 4 + 2] + A[12 + r] * B[c * 4 + 3]; memcpy(rg.mats[i], o, 64); }
static void rg_undo(int i, int a) {
    double m[16], o[16] = {0};
    for (int k = 0; k < 16; k++) m[k] = rg.mats[a][k];
    for (int k = 0; k < 4; k++) o[k * 5] = 1;
    for (int c = 0; c < 4; c++) {
        int p = c;
        for (int r = c + 1; r < 4; r++) if (fabs(m[r * 4 + c]) > fabs(m[p * 4 + c])) p = r;
        if (p != c) for (int k = 0; k < 4; k++) { double t = m[c * 4 + k]; m[c * 4 + k] = m[p * 4 + k]; m[p * 4 + k] = t; t = o[c * 4 + k]; o[c * 4 + k] = o[p * 4 + k]; o[p * 4 + k] = t; }
        double d = 1 / m[c * 5];
        for (int k = 0; k < 4; k++) { m[c * 4 + k] *= d; o[c * 4 + k] *= d; }
        for (int r = 0; r < 4; r++) if (r != c) { double f = m[r * 4 + c]; for (int k = 0; k < 4; k++) { m[r * 4 + k] -= f * m[c * 4 + k]; o[r * 4 + k] -= f * o[c * 4 + k]; } }
    }
    for (int k = 0; k < 16; k++) rg.mats[i][k] = (float)o[k];
}
static double rg_matrix(int i, int k) { return rg.mats[i][k]; }

/* ---- Pictures to draw into ---- */
static int rg_texture(int format, int w, int h, GLenum layout, GLenum type, const void *data, bool soft, bool compare) {
    GLuint x;
    glGenTextures(1, &x); glActiveTexture(0x84C0); glBindTexture(RG_TEX, x);
    glTexImage2D(RG_TEX, 0, format, w, h, 0, layout, type, data);
    glTexParameteri(RG_TEX, 0x2801, soft ? 0x2601 : 0x2600); glTexParameteri(RG_TEX, 0x2800, soft ? 0x2601 : 0x2600);
    glTexParameteri(RG_TEX, 0x2802, 0x812F); glTexParameteri(RG_TEX, 0x2803, 0x812F);
    if (compare) { glTexParameteri(RG_TEX, 0x884C, 0x884E); glTexParameteri(RG_TEX, 0x884D, 0x0203); }
    RG_ADD(rg.textures, x);
    return rg.textures.n - 1;
}
static int rg_target(int w, int h, int kind, int samples) {
    RgTarget t = {.w = w, .h = h};
    glGenFramebuffers(1, &t.f); glBindFramebuffer(RG_FRAME, t.f);
    int light = 0x881A;
    if (samples > 1) {
        GLint most = 1;
        glGetIntegerv(0x8D57, &most);
        if (samples > most) samples = most;
        glGenRenderbuffers(2, t.buffers);
        glBindRenderbuffer(RG_BUFFER, t.buffers[0]); glRenderbufferStorageMultisample(RG_BUFFER, samples, (GLenum)light, w, h); glFramebufferRenderbuffer(RG_FRAME, RG_COLOR_AT, RG_BUFFER, t.buffers[0]);
        glBindRenderbuffer(RG_BUFFER, t.buffers[1]); glRenderbufferStorageMultisample(RG_BUFFER, samples, 0x81A6, w, h); glFramebufferRenderbuffer(RG_FRAME, RG_DEPTH_AT, RG_BUFFER, t.buffers[1]);
    } else {
        if (kind != 2) { t.color = kind == 3 ? rg_texture(0x8229, w, h, 0x1903, 0x1401, NULL, true, false) : rg_texture(light, w, h, 0x1908, RG_FLOAT, NULL, true, false); glFramebufferTexture2D(RG_FRAME, RG_COLOR_AT, RG_TEX, rg.textures.at[t.color], 0); }
        if (kind == 1 || kind == 2) { t.depth = rg_texture(0x81A6, w, h, 0x1902, RG_UINT, NULL, kind == 2, kind == 2); glFramebufferTexture2D(RG_FRAME, RG_DEPTH_AT, RG_TEX, rg.textures.at[t.depth], 0); }
        if (kind == 2) { glDrawBuffer(0); glReadBuffer(0); }
    }
    if (glCheckFramebufferStatus(RG_FRAME) != 0x8CD5) snprintf(rg.problem, sizeof rg.problem, "this computer can't draw into a %d by %d picture of kind %d", w, h, kind);
    RG_ADD(rg.targets, t);
    return rg.targets.n - 1;
}
static void rg_drop_target(int i) {
    RgTarget *t = &rg.targets.at[i];
    if (!t->f) return;
    glDeleteFramebuffers(1, &t->f);
    if (t->buffers[0]) glDeleteRenderbuffers(2, t->buffers);
    int both[] = {t->color, t->depth};
    for (int k = 0; k < 2; k++) if (both[k]) { glDeleteTextures(1, &rg.textures.at[both[k]]); rg.textures.at[both[k]] = 0; }
    *t = (RgTarget){0};
}
static int rg_color_of(int i) { return rg.targets.at[i].color; }
static int rg_depth_of(int i) { return rg.targets.at[i].depth; }
static void rg_into(int i) { RgTarget *t = &rg.targets.at[i]; glBindFramebuffer(RG_FRAME, t->f); glViewport(0, 0, i ? t->w : rg.w, i ? t->h : rg.h); }
/* Only the rows from `from` to `to` (shares of the height) are drawn, until rg_strip(i, 0, 1). */
static void rg_strip(int i, double from, double to) { RgTarget *t = &rg.targets.at[i]; if (from <= 0 && to >= 1) { glDisable(0x0C11); return; } glEnable(0x0C11); int y = (int)(from * t->h); glScissor(0, y, t->w, (int)(to * t->h + 0.999) - y); }
static void rg_copy(int a, int b, bool color, bool depth) {
    RgTarget *s = &rg.targets.at[a], *d = &rg.targets.at[b];
    glBindFramebuffer(0x8CA8, s->f); glBindFramebuffer(0x8CA9, d->f);
    if (color) glBlitFramebuffer(0, 0, s->w, s->h, 0, 0, d->w, d->h, 0x4000, 0x2600);
    if (depth) glBlitFramebuffer(0, 0, s->w, s->h, 0, 0, d->w, d->h, 0x100, 0x2600);
}
static void rg_clear(double r, double g, double b) { glDepthMask(1); glClearColor((float)r, (float)g, (float)b, 1); glClear(0x4100); }
static void rg_rules(bool test, bool write, int blend, int side) {
    if (test) glEnable(0x0B71); else glDisable(0x0B71);
    glDepthFunc(0x0203); glDepthMask(write);
    if (blend) { glEnable(0x0BE2); glBlendFunc(1, 0x0303); } else glDisable(0x0BE2);
    if (side) { glEnable(0x0B44); glCullFace(side == 1 ? 0x0405 : 0x0404); } else glDisable(0x0B44);
}
static void rg_push_back(bool on) { if (on) { glEnable(0x8037); glPolygonOffset(1.6f, 3); } else glDisable(0x8037); }
static void rg_screen(void) { glBindVertexArray(rg.empty); glDrawArrays(RG_TRIANGLES, 0, 3); }

/* ---- Shapes ---- */
static void rg_rows(double *m, double x, double y, double z, double turn, double tilt, double roll, double sx, double sy, double sz) {
    double ct = cos(turn), st = sin(turn), cx = 1, snx = 0, cz = 1, snz = 0;
    if (tilt != 0) { cx = cos(tilt); snx = sin(tilt); }
    if (roll != 0) { cz = cos(roll); snz = sin(roll); }
    m[0] = (ct * cz + st * snx * snz) * sx; m[1] = (-ct * snz + st * snx * cz) * sy; m[2] = st * cx * sz; m[3] = x;
    m[4] = cx * snz * sx; m[5] = cx * cz * sy; m[6] = -snx * sz; m[7] = y;
    m[8] = (-st * cz + ct * snx * snz) * sx; m[9] = (st * snz + ct * snx * cz) * sy; m[10] = ct * cx * sz; m[11] = z;
}
static void rg_shape(void) { rg.corners.n = rg.order.n = 0; rg.r = 0; }
static void rg_place(double x, double y, double z, double turn, double tilt, double roll, double sx, double sy, double sz) { rg_rows(rg.place, x, y, z, turn, tilt, roll, sx, sy, sz); rg.size[0] = sx; rg.size[1] = sy; rg.size[2] = sz; }
static void rg_paint(double r, double g, double b, double glow, double look) { double c[] = {r, g, b, glow, look}; memcpy(rg.paint, c, sizeof c); }
static int rg_corner(double x, double y, double z, double nx, double ny, double nz) {
    const double *m = rg.place, *s = rg.size;
    nx /= s[0] * s[0]; ny /= s[1] * s[1]; nz /= s[2] * s[2];
    double at[3], n[3];
    for (int i = 0; i < 3; i++) { at[i] = m[i * 4] * x + m[i * 4 + 1] * y + m[i * 4 + 2] * z + m[i * 4 + 3]; n[i] = m[i * 4] * nx + m[i * 4 + 1] * ny + m[i * 4 + 2] * nz; }
    double long_ = sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
    if (long_ == 0) long_ = 1;
    for (int i = 0; i < 3; i++) RG_ADD(rg.corners, (float)at[i]);
    for (int i = 0; i < 3; i++) RG_ADD(rg.corners, (float)(n[i] / long_));
    for (int i = 0; i < 5; i++) RG_ADD(rg.corners, (float)rg.paint[i]);
    float r = (float)sqrt(at[0] * at[0] + at[1] * at[1] + at[2] * at[2]);
    if (r > rg.r) rg.r = r;
    return rg.corners.n / 11 - 1;
}
static void rg_three(int a, int b, int c) { RG_ADD(rg.order, (unsigned)a); RG_ADD(rg.order, (unsigned)b); RG_ADD(rg.order, (unsigned)c); }
static int rg_mesh(void) {
    RgMesh s = {.n = rg.order.n, .r = rg.r};
    GLuint b[2];
    glGenVertexArrays(1, &s.vao); glBindVertexArray(s.vao); glGenBuffers(2, b);
    glBindBuffer(RG_ARRAY, b[0]); glBufferData(RG_ARRAY, rg.corners.n * 4, rg.corners.at, 0x88E4);
    int parts[4][2] = {{3, 0}, {3, 12}, {4, 24}, {1, 40}};
    for (GLuint i = 0; i < 4; i++) { glEnableVertexAttribArray(i); glVertexAttribPointer(i, parts[i][0], RG_FLOAT, 0, 44, (void *)(intptr_t)parts[i][1]); }
    glBindBuffer(RG_ELEMENTS, b[1]); glBufferData(RG_ELEMENTS, rg.order.n * 4, rg.order.at, 0x88E4);
    s.at[0] = b[0]; s.at[1] = b[1];
    RG_ADD(rg.meshes, s);
    return rg.meshes.n - 1;
}
/* ---- Models from files ---- */
/* A model's corners, with what they wear and the bones they follow in a list of their own. */
static int rg_mesh_model(int model, double reach) {
    int first = rm_start(model, 3), n = rm_end(model, 3) - first, from = rm_start(model, 4), m = rm_end(model, 4) - from;
    rg_shape();
    for (int i = 0; i < n; i++) for (int k = 0; k < 11; k++) RG_ADD(rg.corners, MV[(first + i) * CORNER + k]);
    for (int i = 0; i < m; i++) RG_ADD(rg.order, (unsigned)MI[from + i]);
    rg.r = (float)reach;
    int mesh = rg_mesh();
    GLuint b;
    glGenBuffers(1, &b); glBindBuffer(RG_ARRAY, b);
    rg_shape();
    for (int i = 0; i < n; i++) for (int k = 11; k < CORNER; k++) RG_ADD(rg.corners, MV[(first + i) * CORNER + k]);
    glBufferData(RG_ARRAY, rg.corners.n * 4, rg.corners.at, 0x88E4);
    for (GLuint i = 0; i < 4; i++) { glEnableVertexAttribArray(8 + i); glVertexAttribPointer(8 + i, 4, RG_FLOAT, 0, 64, (void *)(intptr_t)(i * 16)); }
    return mesh;
}
/* A pile of pictures, all `size` by `size`. */
static int rg_pile(int size, int many) {
    GLuint x;
    glGenTextures(1, &x); glActiveTexture(0x84C0); glBindTexture(RG_PILE, x);
    int levels = 0;
    for (int at = size; at; at /= 2) glTexImage3D(RG_PILE, levels++, 0x8058, at, at, many, 0, 0x1908, 0x1401, NULL);
    glTexParameteri(RG_PILE, 0x2801, 0x2703); glTexParameteri(RG_PILE, 0x2800, 0x2601); glTexParameteri(RG_PILE, 0x813D, levels - 1);
    GLint most = 0;
    glGetIntegerv(0x84FF, &most);
    if (most > 1) glTexParameteri(RG_PILE, 0x84FE, most < 8 ? most : 8);
    RG_ADD(rg.textures, x);
    return rg.textures.n - 1;
}
static void rg_pile_add(int pile, int size, int spot, const unsigned char *dots) { glActiveTexture(0x84C0); glBindTexture(RG_PILE, rg.textures.at[pile]); glPixelStorei(0x0CF5, 1); glTexSubImage3D(RG_PILE, 0, 0, 0, spot, size, size, 1, 0x1908, 0x1401, dots); }
static bool rg_pile_picture(int pile, int size, int spot, int file, int at, int n) {
    int w = 0, h = 0;
    unsigned char *dots = pc_read(rm_files[file].at + at, (size_t)n, &w, &h);
    if (!dots) return false;
    unsigned char *sized = w == size && h == size ? dots : pc_sized(dots, w, h, size);
    if (sized) rg_pile_add(pile, size, spot, sized);
    if (sized != dots) free(sized);
    free(dots);
    return sized != NULL;
}
static void rg_pile_done(int pile) { glActiveTexture(0x84C0); glBindTexture(RG_PILE, rg.textures.at[pile]); glGenerateMipmap(RG_PILE); }
/* Another pile for the shader that's in use. */
static void rg_wear(int i, int pile) {
    RgProgram *q = &rg.programs.at[i];
    for (int k = 0; k < q->places.n; k++) if (q->places.at[k].kind == 3) { glActiveTexture(0x84C0 + (GLenum)q->places.at[k].unit); glBindTexture(RG_PILE, rg.textures.at[pile]); }
}
/* How everybody stands now: `bones` of them, three dots each, 1023 dots a row. */
static int rg_poses(int t, int bones) {
    static int rows = 0;
    int need = bones / 341 + 1;
    if (!t) {
        t = rg_texture(0x8814, 1023, 1, 0x1908, RG_FLOAT, NULL, false, false);
        rows = 1;
    }
    if (!bones) return t;
    glActiveTexture(0x84C0); glBindTexture(RG_TEX, rg.textures.at[t]);
    if (need > rows) { rows = need * 2; glTexImage2D(RG_TEX, 0, 0x8814, 1023, rows, 0, 0x1908, RG_FLOAT, NULL); }
    if (need > 1) glTexSubImage2D(RG_TEX, 0, 0, 0, 1023, need - 1, 0x1908, RG_FLOAT, MP);
    if (bones % 341) glTexSubImage2D(RG_TEX, 0, 0, need - 1, bones % 341 * 3, 1, 0x1908, RG_FLOAT, MP + (need - 1) * 341 * 12);
    return t;
}
/* Puts the corners rb_mesh just made into mesh `i`, instead of what it was; 0 makes a new one. */
static int rg_mesh_blocks(int i, double reach) {
    if (i == 0) { rg_shape(); i = rg_mesh(); }
    RgMesh *s = &rg.meshes.at[i];
    rg.corners.n = rg.order.n = 0;
    for (int k = 0; k < nv * 11; k++) RG_ADD(rg.corners, (float)BV[k]);
    for (int k = 0; k < ni; k++) RG_ADD(rg.order, (unsigned)BI[k]);
    s->n = ni; s->r = (float)reach;
    glBindVertexArray(s->vao);
    glBindBuffer(RG_ARRAY, s->at[0]); glBufferData(RG_ARRAY, rg.corners.n * 4, rg.corners.at, 0x88E4);
    glBindBuffer(RG_ELEMENTS, s->at[1]); glBufferData(RG_ELEMENTS, rg.order.n * 4, rg.order.at, 0x88E4);
    return i;
}
static int rg_batch(void) { RgBatch q = {.dirty = true}; glGenBuffers(1, &q.buffer); RG_ADD(rg.batches, q); return rg.batches.n - 1; }
static void rg_batch_clear(int i) { rg.batches.at[i].data.n = 0; rg.batches.at[i].dirty = true; }
static void rg_put_rows(int i, const double *m, double r, double g, double b, double glow) {
    RgBatch *q = &rg.batches.at[i];
    for (int k = 0; k < 12; k++) RG_ADD(q->data, (float)m[k]);
    RG_ADD(q->data, (float)r); RG_ADD(q->data, (float)g); RG_ADD(q->data, (float)b); RG_ADD(q->data, (float)glow);
    q->dirty = true;
}
static void rg_put(int i, double x, double y, double z, double turn, double tilt, double roll, double sx, double sy, double sz, double r, double g, double b, double glow) { double m[12]; rg_rows(m, x, y, z, turn, tilt, roll, sx, sy, sz); rg_put_rows(i, m, r, g, b, glow); }
static void rg_base(double x, double y, double z, double turn, double tilt, double roll, double size) { rg_rows(rg.base, x, y, z, turn, tilt, roll, size, size, size); }
static void rg_put_on(int i, double x, double y, double z, double turn, double tilt, double roll, double r, double g, double b, double glow) {
    double m[12], o[12]; const double *B = rg.base;
    rg_rows(m, x, y, z, turn, tilt, roll, 1, 1, 1);
    for (int row = 0; row < 3; row++) for (int c = 0; c < 4; c++) o[row * 4 + c] = B[row * 4] * m[c] + B[row * 4 + 1] * m[4 + c] + B[row * 4 + 2] * m[8 + c] + (c == 3 ? B[row * 4 + 3] : 0);
    rg_put_rows(i, o, r, g, b, glow);
}
static void rg_put_puff(int i, double x, double y, double z, double size, double kind, double turn, double r, double g, double b, double a) { double m[12] = {x, y, z, size, kind, turn}; rg_put_rows(i, m, r, g, b, a); }
static int rg_draw(int mesh, int batch, int m, double ex, double ez, double least, double most) {
    RgMesh *s = &rg.meshes.at[mesh]; RgBatch *q = &rg.batches.at[batch];
    int all = q->data.n / 16, n = all;
    float *data = q->data.at;
    if (!all || !s->n) return 0;
    if (m >= 0) {
        const float *v = rg.mats[m];
        float P[6][4];
        for (int k = 0; k < 6; k++) {
            float f = k % 2 ? -1.f : 1.f, l = 0;
            for (int c = 0; c < 4; c++) P[k][c] = v[c * 4 + 3] + f * v[c * 4 + k / 2];
            l = sqrtf(P[k][0] * P[k][0] + P[k][1] * P[k][1] + P[k][2] * P[k][2]);
            for (int c = 0; c < 4 && l > 0; c++) P[k][c] /= l;
        }
        if (q->shown.room < q->data.room) { q->shown.room = q->data.room; free(q->shown.at); q->shown.at = malloc(sizeof(float) * (size_t)q->shown.room); if (!q->shown.at) exit(1); }
        n = 0;
        for (int i = 0; i < all; i++) {
            const float *d = data + i * 16; float x = d[3], y = d[7], z = d[11], dx = x - (float)ex, dz = z - (float)ez, far = dx * dx + dz * dz;
            if (far >= most * most || far < least * least) continue;
            float a = d[0] * d[0] + d[4] * d[4] + d[8] * d[8], b = d[1] * d[1] + d[5] * d[5] + d[9] * d[9], c = d[2] * d[2] + d[6] * d[6] + d[10] * d[10];
            float r = s->r * sqrtf(fmaxf(a, fmaxf(b, c)));
            bool seen = true;
            for (int k = 0; k < 6 && seen; k++) seen = P[k][0] * x + P[k][1] * y + P[k][2] * z + P[k][3] >= -r;
            if (seen) memcpy(q->shown.at + 16 * n++, d, 64);
        }
        data = q->shown.at;
        if (!n) return 0;
    }
    glBindVertexArray(s->vao); glBindBuffer(RG_ARRAY, q->buffer);
    GLsizeiptr bytes = (GLsizeiptr)n * 64;
    if (q->size < bytes) q->size = bytes > q->size * 2 ? bytes : q->size * 2;
    if (m >= 0 || q->dirty) { glBufferData(RG_ARRAY, q->size, NULL, 0x88E8); glBufferSubData(RG_ARRAY, 0, bytes, data); q->dirty = m >= 0; }
    for (GLuint k = 0; k < 4; k++) { glEnableVertexAttribArray(4 + k); glVertexAttribPointer(4 + k, 4, RG_FLOAT, 0, 64, (void *)(intptr_t)(k * 16)); glVertexAttribDivisor(4 + k, 1); }
    glDrawElementsInstanced(RG_TRIANGLES, s->n, RG_UINT, NULL, n);
    rg.triangles += s->n / 3. * n;
    return n;
}
static void rg_draw_one(int mesh) { glBindVertexArray(rg.meshes.at[mesh].vao); glDrawElements(RG_TRIANGLES, rg.meshes.at[mesh].n, RG_UINT, NULL); }
static int rg_triangles(void) { double n = rg.triangles; rg.triangles = 0; return (int)n; }

/* ---- Words and flat shapes on top ---- */
/* Each corner: place, where in its shape, colour, and what kind of shape. */
static bool rg_flat_start(void) {
    int tall = RG_LETTERS_H, n = 0, bits = 0, have = 0;
    unsigned char *page = calloc(1, (size_t)(RG_LETTERS_W * tall) + 8);
    if (!page) return rg_fail("the computer ran out of memory");
    for (int i = 0; rg_letters_data[i]; i++) for (const char *c = rg_letters_data[i]; *c && *c != '='; c++) {
        int v = *c >= 'a' ? *c - 'a' + 26 : *c >= 'A' ? *c - 'A' : *c >= '0' ? *c - '0' + 52 : *c == '+' ? 62 : 63;
        bits = bits << 6 | v; have += 6;
        if (have >= 8) { have -= 8; int b = bits >> have & 255; if (n < RG_LETTERS_W * tall) { page[n++] = (unsigned char)((b >> 4) * 17); page[n++] = (unsigned char)((b & 15) * 17); } }
    }
    glPixelStorei(0x0CF5, 1);
    rg.letters = rg.textures.at[rg_texture(0x8229, RG_LETTERS_W, tall, 0x1903, 0x1401, page, true, false)];
    free(page);
    int p = rg_program(
        "layout(location=0) in vec4 a; layout(location=1) in vec4 b; layout(location=2) in vec4 c; uniform vec4 u_wide; out vec2 v_uv; out vec4 v_c; flat out vec2 v_k;\n"
        "void main() { v_uv = a.zw; v_c = c; v_k = b.xy; gl_Position = vec4(a.x * u_wide.x * 2. - 1., 1. - a.y * u_wide.y * 2., 0., 1.); }",
        "in vec2 v_uv; in vec4 v_c; flat in vec2 v_k; uniform sampler2D u_letters; layout(location=0) out vec4 o;\n"
        "void main() { float a = 1.; if (v_k.x > .5) { float d = texture(u_letters, v_uv).r - v_k.y; a = clamp(d / max(fwidth(d), .001) + .5, 0., 1.); if (v_k.x > 1.5) a = smoothstep(-.32, .12, d) * .6; } o = vec4(v_c.rgb, 1.) * v_c.a * a; }");
    if (!rg_built(p)) return false;
    rg.flat_program = (GLuint)p;
    rg_share_texture("u_letters", rg.textures.n - 1);
    glGenVertexArrays(1, &rg.flat_vao); glGenBuffers(1, &rg.flat_buffer);
    glBindVertexArray(rg.flat_vao); glBindBuffer(RG_ARRAY, rg.flat_buffer);
    for (GLuint i = 0; i < 3; i++) { glEnableVertexAttribArray(i); glVertexAttribPointer(i, 4, RG_FLOAT, 0, 48, (void *)(intptr_t)(i * 16)); }
    return true;
}
static void rg_point(double x, double y, double u, double v, double kind, double edge, const double *c) { float all[] = {(float)x, (float)y, (float)u, (float)v, (float)kind, (float)edge, 0, 0, (float)c[0], (float)c[1], (float)c[2], (float)c[3]}; for (int i = 0; i < 12; i++) RG_ADD(rg.flat, all[i]); }
static void rg_tri(double x, double y, double X, double Y, double q, double w, const double *c) { rg_point(x, y, 0, 0, 0, 0, c); rg_point(X, Y, 0, 0, 0, 0, c); rg_point(q, w, 0, 0, 0, 0, c); }
/* One strip with soft edges, half a dot wide, between two rows of points. */
static void rg_soft(double x, double y, double X, double Y, double nx, double ny, const double *c) {
    double none[] = {c[0], c[1], c[2], 0};
    double ox = nx * .7, oy = ny * .7;
    rg_point(x, y, 0, 0, 0, 0, c); rg_point(X, Y, 0, 0, 0, 0, c); rg_point(x + ox, y + oy, 0, 0, 0, 0, none);
    rg_point(X, Y, 0, 0, 0, 0, c); rg_point(X + ox, Y + oy, 0, 0, 0, 0, none); rg_point(x + ox, y + oy, 0, 0, 0, 0, none);
}
static unsigned rg_letter(const char **at) { /* one letter of UTF-8 */
    const unsigned char *p = (const unsigned char *)*at;
    int more = *p < 0x80 ? 0 : *p < 0xE0 ? 1 : *p < 0xF0 ? 2 : 3;
    unsigned v = more == 0 ? *p : more == 1 ? *p & 31u : more == 2 ? *p & 15u : *p & 7u;
    p++;
    while (more-- && (*p & 0xC0) == 0x80) v = v << 6 | (*p++ & 63u);
    *at = (const char *)p;
    return v;
}
static const float *rg_letter_of(unsigned code) { if (code == 10084 || code == 9829) code = 9829; if (code == 11088) code = 9733; for (int i = 0; i < RG_LETTERS_N; i++) if ((unsigned)rg_letters[i][0] == code) return rg_letters[i]; return rg_letters['?' - 32]; }
static double rg_words_width(const char *text, double size, bool bold) { double w = 0; (void)bold; while (*text) w += rg_letter_of(rg_letter(&text))[7]; return w * size / RG_LETTERS_SIZE; }
static void rg_words(const char *text, double x, double y, double size, int align, bool bold, double r, double g, double b, double a) {
    double k = size / RG_LETTERS_SIZE, wide = align ? rg_words_width(text, size, bold) : 0;
    if (align == 1) x -= wide / 2;
    if (align == 2) x -= wide;
    for (int pass = 0; pass < 2; pass++) {
        double c[] = {pass ? r : 0, pass ? g : 0, pass ? b : 0, a}, at = x, drop = pass ? 0 : size * .05, edge = bold ? .5 : .56;
        for (const char *p = text; *p;) {
            const float *l = rg_letter_of(rg_letter(&p));
            double X = at + l[5] * k, Y = y + l[6] * k + drop, W = l[3] * k, H = l[4] * k, u = l[1] / RG_LETTERS_W, v = l[2] / RG_LETTERS_H, U = (l[1] + l[3]) / RG_LETTERS_W, V = (l[2] + l[4]) / RG_LETTERS_H, kind = pass ? 1 : 2;
            rg_point(X, Y, u, v, kind, edge, c); rg_point(X + W, Y, U, v, kind, edge, c); rg_point(X + W, Y + H, U, V, kind, edge, c);
            rg_point(X, Y, u, v, kind, edge, c); rg_point(X + W, Y + H, U, V, kind, edge, c); rg_point(X, Y + H, u, V, kind, edge, c);
            at += l[7] * k;
        }
    }
}
static void rg_disc(double x, double y, double size, double from, double to, double wide, double r, double g, double b, double a) {
    double c[] = {r, g, b, a};
    int steps = (int)fmin(96, 12 + size * .8);
    if (wide <= 0) { from = 0; to = 6.283185307; }
    double in = wide > 0 ? size - wide / 2 : 0, out = wide > 0 ? size + wide / 2 : size;
    for (int i = 0; i < steps; i++) {
        double p = from + (to - from) * i / steps, q = from + (to - from) * (i + 1) / steps, cp = cos(p), sp = sin(p), cq = cos(q), sq = sin(q);
        rg_tri(x + cp * in, y + sp * in, x + cp * out, y + sp * out, x + cq * out, y + sq * out, c);
        if (in > 0) { rg_tri(x + cp * in, y + sp * in, x + cq * out, y + sq * out, x + cq * in, y + sq * in, c); rg_soft(x + cp * in, y + sp * in, x + cq * in, y + sq * in, -cp, -sp, c); }
        rg_soft(x + cp * out, y + sp * out, x + cq * out, y + sq * out, cp, sp, c);
    }
}
static void rg_rect(double x, double y, double w, double h, double round, double r, double g, double b, double a) {
    if (w <= 0 || h <= 0) return;
    double c[] = {r, g, b, a}, px = 0, py = 0, fx = 0, fy = 0, R = fmin(round, fmin(w, h) / 2), mx = x + w / 2, my = y + h / 2;
    double at[4][2] = {{x + w - R, y + h - R}, {x + R, y + h - R}, {x + R, y + R}, {x + w - R, y + R}};
    for (int k = 0; k < 4; k++) for (int i = 0; i <= 8; i++) {
        double t = (k + i / 8.) * 1.570796327, X = at[k][0] + cos(t) * R, Y = at[k][1] + sin(t) * R;
        if (k + i) { rg_tri(mx, my, px, py, X, Y, c); rg_soft(px, py, X, Y, cos(t), sin(t), c); } else { fx = X; fy = Y; }
        px = X; py = Y;
    }
    rg_tri(mx, my, px, py, fx, fy, c);
}
static void rg_line(double x, double y, double X, double Y, double wide, double r, double g, double b, double a) {
    double c[] = {r, g, b, a}, dx = X - x, dy = Y - y, n = sqrt(dx * dx + dy * dy);
    if (n == 0) return;
    double ox = -dy / n * wide / 2, oy = dx / n * wide / 2, ex = dx / n * wide * .25, ey = dy / n * wide * .25;
    x -= ex; y -= ey; X += ex; Y += ey;
    rg_tri(x + ox, y + oy, X + ox, Y + oy, X - ox, Y - oy, c); rg_tri(x + ox, y + oy, X - ox, Y - oy, x - ox, y - oy, c);
    rg_soft(x + ox, y + oy, X + ox, Y + oy, -dy / n, dx / n, c); rg_soft(x - ox, y - oy, X - ox, Y - oy, dy / n, -dx / n, c);
}
static void rg_wedge(double x, double y, double X, double Y, double q, double w, double r, double g, double b, double a) { double c[] = {r, g, b, a}; rg_tri(x, y, X, Y, q, w, c); }
static void rg_flat_draw(void) {
    if (!rg.flat.n) return;
    rg_into(0); rg_rules(false, false, 1, 0);
    rg_share("u_wide", 1. / rg.ww, 1. / rg.wh, 0, 0);
    rg_use((int)rg.flat_program);
    glBindVertexArray(rg.flat_vao); glBindBuffer(RG_ARRAY, rg.flat_buffer);
    glBufferData(RG_ARRAY, rg.flat.n * 4, rg.flat.at, 0x88E0);
    glDrawArrays(RG_TRIANGLES, 0, rg.flat.n / 12);
}
static void rg_swap(void) { rg_flat_draw(); rg_SDL_GL_SwapWindow(rg.window); }

/* ---- A picture of the screen, as a PNG file ---- */
static uint32_t rg_check(uint32_t c, const unsigned char *p, size_t n) { for (size_t i = 0; i < n; i++) { c ^= p[i]; for (int k = 0; k < 8; k++) c = c >> 1 ^ (c & 1 ? 0xEDB88320u : 0); } return c; }
static void rg_piece(FILE *f, const char *name, const unsigned char *data, size_t n) {
    unsigned char h[8] = {(unsigned char)(n >> 24), (unsigned char)(n >> 16), (unsigned char)(n >> 8), (unsigned char)n, (unsigned char)name[0], (unsigned char)name[1], (unsigned char)name[2], (unsigned char)name[3]};
    uint32_t c = ~rg_check(rg_check(~0u, h + 4, 4), data, n);
    unsigned char e[4] = {(unsigned char)(c >> 24), (unsigned char)(c >> 16), (unsigned char)(c >> 8), (unsigned char)c};
    fwrite(h, 1, 8, f); if (n) fwrite(data, 1, n, f); fwrite(e, 1, 4, f);
}
static bool rg_picture(const char *path) {
    rg_flat_draw();
    size_t row = (size_t)rg.w * 3 + 1, whole = row * (size_t)rg.h, blocks = whole / 65535 + 1, n = 0;
    unsigned char *dots = malloc(whole), *out = malloc(whole + blocks * 5 + 6), *line = malloc((size_t)rg.w * 4);
    FILE *f = fopen(path, "wb");
    bool fine = dots && out && line && f;
    if (fine) {
        glBindFramebuffer(RG_FRAME, 0);
        for (int y = 0; y < rg.h; y++) { glReadPixels(0, rg.h - 1 - y, rg.w, 1, 0x1908, 0x1401, line); unsigned char *d = dots + row * (size_t)y; *d++ = 0; for (int x = 0; x < rg.w; x++) { *d++ = line[x * 4]; *d++ = line[x * 4 + 1]; *d++ = line[x * 4 + 2]; } }
        uint32_t a = 1, b = 0;
        out[n++] = 0x78; out[n++] = 1;
        for (size_t at = 0; at < whole;) {
            size_t part = whole - at > 65535 ? 65535 : whole - at;
            out[n++] = at + part == whole; out[n++] = (unsigned char)part; out[n++] = (unsigned char)(part >> 8); out[n++] = (unsigned char)~part; out[n++] = (unsigned char)(~part >> 8);
            memcpy(out + n, dots + at, part); n += part;
            for (size_t i = 0; i < part; i++) { a = (a + dots[at + i]) % 65521; b = (b + a) % 65521; }
            at += part;
        }
        out[n++] = (unsigned char)(b >> 8); out[n++] = (unsigned char)b; out[n++] = (unsigned char)(a >> 8); out[n++] = (unsigned char)a;
        unsigned char head[13] = {(unsigned char)(rg.w >> 24), (unsigned char)(rg.w >> 16), (unsigned char)(rg.w >> 8), (unsigned char)rg.w, (unsigned char)(rg.h >> 24), (unsigned char)(rg.h >> 16), (unsigned char)(rg.h >> 8), (unsigned char)rg.h, 8, 2, 0, 0, 0};
        fwrite("\x89PNG\r\n\x1a\n", 1, 8, f);
        rg_piece(f, "IHDR", head, 13); rg_piece(f, "IDAT", out, n); rg_piece(f, "IEND", NULL, 0);
    }
    if (f) fclose(f);
    free(dots); free(out); free(line);
    return fine;
}

/* ---- Kept between plays, in the player's own folder ---- */
static char *rg_kept_at(const char *name) {
    static char path[1200];
    char *folder = rg_SDL_GetPrefPath ? rg_SDL_GetPrefPath("rove", "games") : NULL;
    if (!folder) return NULL;
    snprintf(path, sizeof path, "%s%.100s.txt", folder, name);
    for (char *c = path + strlen(folder); *c; c++) if (*c == '/' || *c == '\\') *c = '_';
    return path;
}
static void rg_keep(const char *name, const char *words) { char *at = rg_kept_at(name); FILE *f = at ? fopen(at, "wb") : NULL; if (f) { fputs(words, f); fclose(f); } }
static const char *rg_kept(const char *name) {
    static char *words;
    char *at = rg_kept_at(name);
    FILE *f = at ? fopen(at, "rb") : NULL;
    if (!f) return NULL;
    free(words); words = calloc(1, 1 << 20);
    if (words) { size_t n = fread(words, 1, (1 << 20) - 1, f); words[n] = 0; }
    fclose(f);
    return words;
}
static const char *rg_setting(const char *name) { return getenv(name); }
#endif
