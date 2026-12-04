/* A pretend Arduino core, so rove build --board sketches can be built and
 * run without a board: in QEMU, on an emulated ARM Cortex-M3. It has only
 * what the sketch Rove writes uses, and prints what the pins do. */
#pragma once
#include <stdint.h>
#include <stddef.h>
#define HIGH 1
#define LOW 0
#define INPUT 0
#define OUTPUT 1
#define INPUT_PULLUP 2
#define INPUT_PULLDOWN 3
#define LED_BUILTIN 25
#define ARDUINO_ARCH_RP2040 1
unsigned long millis(void);
unsigned long micros(void);
void delay(unsigned long ms);
void pinMode(int pin, int mode);
void digitalWrite(int pin, int v);
int digitalRead(int pin);
int analogRead(int pin);
void analogWrite(int pin, int v);
struct Rp2040 { uint32_t hwrand32(); };
extern Rp2040 rp2040;
struct FakeSerial {
    void begin(unsigned long) {}
    size_t write(const uint8_t *b, size_t n);
    int available();
    int read();
    void flush() {}
    explicit operator bool() const { return true; }
};
extern FakeSerial Serial;
