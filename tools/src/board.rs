//! `rove build --board`: a Rove program for a microcontroller board.
//!
//! A board (an ESP32, a Raspberry Pi Pico, a Teensy...) has no
//! operating system to run a program file, so Rove makes an **Arduino
//! sketch** instead: a folder the Arduino tools build and copy onto the
//! board. It holds the program's C (built with RV_BOARD, the runtime's
//! board mode), the C++ bridge for any `cpp fn` lines, the program's own
//! headers, and a small `.ino` file that connects the runtime to the board:
//! the serial port for printing, the clock, and the pins for `use board`.
//!
//! When `arduino-cli` is installed, Rove builds the sketch with it too, and
//! with `--upload PORT` puts it on the board.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::compile::{self, Failure};

pub struct Board {
    pub name: &'static str,
    /// The Arduino tools' name for it: package:architecture:board.
    pub fqbn: &'static str,
    /// The Arduino core to install for it: package:architecture.
    pub core: &'static str,
    pub about: &'static str,
}

/// Boards with room for Rove: 32-bit, with at least 128 KB of memory. A
/// small program needs about 20 KB while it runs, and one that keeps
/// making text and lists about 80 KB (measured on an emulated chip).
pub const BOARDS: &[Board] = &[
    Board { name: "esp32", fqbn: "esp32:esp32:esp32", core: "esp32:esp32", about: "ESP32 boards (520 KB of memory, WiFi)" },
    Board { name: "esp32s3", fqbn: "esp32:esp32:esp32s3", core: "esp32:esp32", about: "ESP32-S3 boards (512 KB, WiFi)" },
    Board { name: "esp32c3", fqbn: "esp32:esp32:esp32c3", core: "esp32:esp32", about: "ESP32-C3 boards (400 KB, WiFi)" },
    Board { name: "nano-esp32", fqbn: "arduino:esp32:nano_nora", core: "arduino:esp32", about: "Arduino Nano ESP32 (512 KB)" },
    Board { name: "pico", fqbn: "rp2040:rp2040:rpipico", core: "rp2040:rp2040", about: "Raspberry Pi Pico (264 KB)" },
    Board { name: "pico-w", fqbn: "rp2040:rp2040:rpipicow", core: "rp2040:rp2040", about: "Raspberry Pi Pico W (264 KB, WiFi)" },
    Board { name: "pico2", fqbn: "rp2040:rp2040:rpipico2", core: "rp2040:rp2040", about: "Raspberry Pi Pico 2 (520 KB)" },
    Board { name: "teensy41", fqbn: "teensy:avr:teensy41", core: "teensy:avr", about: "Teensy 4.1 (1 MB, very fast)" },
];

/// Boards too small for Rove, and why.
const TOO_SMALL: &[&str] =
    &["uno", "nano", "mega", "leonardo", "micro", "mini", "attiny", "uno-r4", "uno-r4-wifi", "nano-every"];

/// The list `rove build --board list` shows.
pub fn list() -> String {
    let mut out = String::from("Boards Rove can build for (rove build FILE.rv --board NAME):\n\n");
    for b in BOARDS {
        out.push_str(&format!("  {:<13} {}\n", b.name, b.about));
    }
    out.push_str(
        "\nAny other board the Arduino tools know works too, by its full name, like --board esp32:esp32:lolin32.\n\
         It needs a 32-bit chip with at least 128 KB of memory: Rove has a garbage collector and text, lists and\n\
         dictionaries that grow, which don't fit in the 2 KB of an Arduino Uno R3 or the 32 KB of an Uno R4.\n",
    );
    out
}

fn find(name: &str) -> Result<(String, Option<&'static Board>), Failure> {
    if let Some(b) = BOARDS.iter().find(|b| b.name == name) {
        return Ok((b.fqbn.to_string(), Some(b)));
    }
    if name.split(':').count() == 3 {
        return Ok((name.to_string(), None));
    }
    if TOO_SMALL.iter().any(|small| name.eq_ignore_ascii_case(small)) {
        return Err(Failure::Other(format!(
            "Error: the {name} has 32 KB of memory or less, which is too little for a Rove program.\n\n  \
             Fix: use a board with at least 128 KB, like an ESP32, a Raspberry Pi Pico or an Arduino Nano ESP32.\n  \
             They cost about the same. rove build --board list shows them all."
        )));
    }
    Err(Failure::Other(format!("Error: I don't know a board called \"{name}\".\n\n{}", list())))
}

/// What `rove build --board` was asked for.
pub struct Request {
    pub file: PathBuf,
    pub board: String,
    /// Where to put the sketch folder: by default next to the program.
    pub output: Option<PathBuf>,
    /// The serial port to upload to, like /dev/ttyUSB0 or COM3.
    pub upload: Option<String>,
}

pub fn build(request: &Request) -> Result<std::process::ExitCode, Failure> {
    let (fqbn, known) = find(&request.board)?;
    let source = compile::load(&request.file)?;
    let code = compile::to_c(&source)?;
    let stem = compile::stem(&request.file).replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "_");
    let folder = match &request.output {
        Some(out) => out.clone(),
        None => request.file.with_file_name(format!("{stem}_board")),
    };
    // The Arduino tools want the .ino named after its folder.
    let sketch_name = folder.file_name().map_or_else(|| stem.clone(), |n| n.to_string_lossy().into_owned());
    write_sketch(&code, &folder, &sketch_name, &request.board, &source.filename)?;
    println!("Made the sketch {} for {fqbn}.", folder.display());

    let Some(cli) = arduino_cli() else {
        let core = known.map_or_else(|| fqbn.rsplit_once(':').map_or(fqbn.as_str(), |p| p.0).to_string(), |b| b.core.to_string());
        println!(
            "\nTo put it on the board, open the folder in the Arduino IDE and press Upload, or install\n\
             arduino-cli (https://arduino.github.io/arduino-cli) and run this again. The first time,\n\
             the Arduino tools need the board's core:\n\n    arduino-cli core install {core}\n{}",
            core_url(&core)
        );
        return Ok(std::process::ExitCode::SUCCESS);
    };
    let compiled = Command::new(&cli)
        .args(["compile", "--fqbn", &fqbn])
        .arg(&folder)
        .status()
        .map_err(|e| Failure::Other(format!("Error: couldn't start {cli}: {e}")))?;
    if !compiled.success() {
        return Err(Failure::Other(format!(
            "Error: the Arduino tools couldn't build the sketch (above is what they said).\n\n  \
             Fix: if they don't know the board, install its core first, like: arduino-cli core install {}",
            fqbn.rsplit_once(':').map_or(fqbn.as_str(), |p| p.0)
        )));
    }
    if let Some(port) = &request.upload {
        let uploaded = Command::new(&cli)
            .args(["upload", "-p", port, "--fqbn", &fqbn])
            .arg(&folder)
            .status()
            .map_err(|e| Failure::Other(format!("Error: couldn't start {cli}: {e}")))?;
        if !uploaded.success() {
            return Err(Failure::Other(format!(
                "Error: the upload to {port} didn't work.\n\n  Fix: check the board is plugged in, and the port: arduino-cli board list"
            )));
        }
        println!("Uploaded to {port}. To see what it prints: arduino-cli monitor -p {port} -c baudrate=115200");
    }
    Ok(std::process::ExitCode::SUCCESS)
}

/// Where the Arduino tools find a core that isn't Arduino's own.
fn core_url(core: &str) -> &'static str {
    match core.split(':').next() {
        Some("esp32") => {
            "\n  with --additional-urls https://espressif.github.io/arduino-esp32/package_esp32_index.json\n"
        }
        Some("rp2040") => {
            "\n  with --additional-urls https://github.com/earlephilhower/arduino-pico/releases/download/global/package_rp2040_index.json\n"
        }
        Some("teensy") => "\n  with --additional-urls https://www.pjrc.com/teensy/package_teensy_index.json\n",
        _ => "",
    }
}

/// arduino-cli: $ROVE_ARDUINO_CLI, or on the PATH.
fn arduino_cli() -> Option<String> {
    let cli = std::env::var("ROVE_ARDUINO_CLI").unwrap_or_else(|_| "arduino-cli".into());
    Command::new(&cli).arg("version").output().ok().filter(|o| o.status.success()).map(|_| cli)
}

/// Write the sketch: the .ino, the program's C, the C++ bridge, and the
/// headers the program's `use c` and `use cpp` lines name.
pub fn write_sketch(code: &str, folder: &Path, name: &str, board: &str, from: &str) -> Result<(), Failure> {
    let failed = |e: std::io::Error| Failure::Other(format!("Error: couldn't write the sketch in {}: {e}", folder.display()));
    fs::create_dir_all(folder).map_err(failed)?;
    // A sketch made before may have files this one doesn't.
    for old in ["rove_program.c", "rove_bridge.cpp"] {
        let _ = fs::remove_file(folder.join(old));
    }
    let (c_code, bridge) = compile::split_cpp(code);
    let header = format!(
        "/* Made by rove build --board {board} from {from}. Rove writes this file again on every build,\n \
         * so change {from} instead. */\n"
    );
    fs::write(folder.join("rove_program.c"), format!("{header}#define RV_BOARD 1\n{c_code}")).map_err(failed)?;
    if let Some(bridge) = bridge {
        fs::write(folder.join("rove_bridge.cpp"), format!("{header}{bridge}")).map_err(failed)?;
    }
    fs::write(folder.join(format!("{name}.ino")), format!("{header}{SKETCH}")).map_err(failed)?;
    // The program's own headers, from the folders its use c lines were in.
    let folders: Vec<&str> =
        code.lines().filter_map(|l| l.strip_prefix("/* rove-include: ")?.strip_suffix(" */")).collect();
    for line in code.lines() {
        let Some(wanted) = line.strip_prefix("#include \"").and_then(|l| l.strip_suffix('"')) else { continue };
        if let Some(found) = folders.iter().map(|f| Path::new(f).join(wanted)).find(|p| p.is_file()) {
            let target = folder.join(wanted);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(failed)?;
            }
            fs::copy(&found, &target).map_err(failed)?;
        }
    }
    Ok(())
}

/// The sketch's own file: Arduino's setup() starts the Rove program, and
/// the rv_hw_ functions give the runtime the board's serial port, clock
/// and pins.
pub const SKETCH: &str = r#"
#include <Arduino.h>

#if defined(ARDUINO_ARCH_ESP32) && defined(SET_LOOP_TASK_STACK_SIZE)
SET_LOOP_TASK_STACK_SIZE(32 * 1024); /* Rove code calls deeper than most sketches */
#endif

extern "C" {

void rove_board_start(void);

void rv_hw_write(const char *bytes, size_t n, int to) {
    (void)to; /* output and errors both go to the serial port */
    Serial.write((const uint8_t *)bytes, n);
}

int rv_hw_read(void) { return Serial.available() > 0 ? Serial.read() : -1; }
uint32_t rv_hw_millis(void) { return millis(); }
uint32_t rv_hw_micros(void) { return micros(); }
void rv_hw_delay(uint32_t ms) { delay(ms); }

int rv_hw_led_pin(void) {
#ifdef LED_BUILTIN
    return LED_BUILTIN;
#else
    return -1;
#endif
}

void rv_hw_pin_mode(int pin, int mode) {
    switch (mode) {
    case 1: pinMode(pin, OUTPUT); break;
    case 2: pinMode(pin, INPUT_PULLUP); break;
#ifdef INPUT_PULLDOWN
    case 3: pinMode(pin, INPUT_PULLDOWN); break;
#endif
    default: pinMode(pin, INPUT); break;
    }
}

void rv_hw_digital_write(int pin, int on) { digitalWrite(pin, on ? HIGH : LOW); }
int rv_hw_digital_read(int pin) { return digitalRead(pin) == HIGH; }
int rv_hw_analog_read(int pin) { return analogRead(pin); }
void rv_hw_analog_write(int pin, int level) { analogWrite(pin, level); }

size_t rv_hw_random(unsigned char *bytes, size_t n) {
#if defined(ARDUINO_ARCH_ESP32)
    esp_fill_random(bytes, n);
    return n;
#elif defined(ARDUINO_ARCH_RP2040)
    for (size_t i = 0; i < n; i++) bytes[i] = (unsigned char)rp2040.hwrand32();
    return n;
#else
    (void)bytes;
    (void)n;
    return 0; /* no secure source that Rove knows of */
#endif
}

/* The program stopped: its report has gone out of the serial port. Blink
 * the board's light quickly, so it's clear without a computer, and wait. */
void rv_hw_stopped(void) {
    Serial.flush();
    int led = rv_hw_led_pin();
    if (led >= 0) pinMode(led, OUTPUT);
    for (;;) {
        if (led >= 0) digitalWrite(led, !digitalRead(led));
        delay(150);
    }
}

} /* extern "C" */

void setup() {
    Serial.begin(115200);
    /* Boards with USB serial need a moment before printing reaches the
     * computer; wait for it, but not for ever. */
    unsigned long start = millis();
    while (!Serial && millis() - start < 2000) delay(10);
    rove_board_start();
}

/* The Rove program has finished: everything it does happens in setup(),
 * in its own loops (like robot.every). */
void loop() { delay(1000); }
"#;
