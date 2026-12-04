// The pretend Arduino core (see Arduino.h). Printing and the clock go
// through QEMU's semihosting; pins print what happens to them; memory
// stops at FAKE_RAM_KB, like a real board's.
#include "Arduino.h"
#ifndef FAKE_RAM_KB
#define FAKE_RAM_KB 200
#endif
#include <unistd.h>
#include <time.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
FakeSerial Serial;
Rp2040 rp2040;
uint32_t Rp2040::hwrand32() { return 12345; }
size_t FakeSerial::write(const uint8_t *b, size_t n) { return ::write(1, b, n); }
int FakeSerial::available() { return 0; }
int FakeSerial::read() { return -1; }
// Time: semihosting's clock() counts hundredths of a second, and delay()
// jumps the clock ahead instead of waiting, so programs run fast.
static unsigned long fake_us = 0;
unsigned long micros(void) { unsigned long c = (unsigned long)clock() * 10000UL; if (c > fake_us) fake_us = c; return fake_us; }
unsigned long millis(void) { return micros() / 1000; }
static int fake_delays = 0;
void delay(unsigned long ms) { fake_us = micros() + ms * 1000UL; if (++fake_delays > 3000) { ::write(1, "[stopped waiting: too many delays]\n", 35); exit(3); } } // time jumps ahead: no real waiting
static int modes[64], levels[64];
void pinMode(int p, int m) { modes[p & 63] = m; char b[64]; int n = snprintf(b, sizeof b, "[pin %d is an %s]\n", p, m == 1 ? "output" : "input"); ::write(1, b, n); }
static int fake_writes = 0;
void digitalWrite(int p, int v) { levels[p & 63] = v; if (++fake_writes > 20) return; char b[64]; int n = snprintf(b, sizeof b, "[pin %d %s]\n", p, v ? "HIGH" : "LOW"); ::write(1, b, n); }
int digitalRead(int p) { return modes[p & 63] == INPUT_PULLUP ? 1 : levels[p & 63]; }
int analogRead(int p) { return 100 * p; }
void analogWrite(int p, int v) { char b[64]; int n = snprintf(b, sizeof b, "[pin %d level %d]\n", p, v); ::write(1, b, n); }
// The board's memory: stop malloc at a limit, like a real board's RAM.
extern "C" char end;
static char *brk_at = &end;
extern "C" void *_sbrk(ptrdiff_t incr) {
    static const size_t limit = (size_t)FAKE_RAM_KB * 1024;
    if ((size_t)(brk_at + incr - &end) > limit) { errno = ENOMEM; return (void *)-1; }
    char *old = brk_at; brk_at += incr; return old;
}
extern "C" size_t fake_heap_used(void) { return (size_t)(brk_at - &end); }
void setup(); void loop();
int main() { setup(); loop(); char b[64]; int n = snprintf(b, sizeof b, "[heap used: %u KB]\n", (unsigned)(fake_heap_used() / 1024)); ::write(1, b, n); return 0; }
