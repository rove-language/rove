#!/bin/sh
# Install Rove, or update it:
#
#     curl -fsSL https://raw.githubusercontent.com/rove-language/rove/main/install.sh | sh
#
# It puts one program, `rove`, in ~/.rove/bin, and Rove's packages in
# ~/.rove/packages for `rove add`, and makes sure your shell finds it. Nothing needs sudo. It downloads the newest release for this
# computer, or, when there is none, builds it with Rust's cargo.
#
#   ROVE_HOME          where to put it, instead of ~/.rove
#   ROVE_INSTALL_FROM  where the release files are, for a mirror
#   ROVE_SOURCE        the git repository to build from
#
# To remove it: delete ~/.rove, and the line with .rove/bin in your
# shell's settings file.

set -eu

say() { printf '%s\n' "$*"; }
fail() {
    printf 'Error: %s\n' "$1" >&2
    [ $# -lt 2 ] || printf '\n  Fix: %s\n' "$2" >&2
    exit 1
}
have() { command -v "$1" > /dev/null 2>&1; }

checksum() {
    if have sha256sum; then sha256sum "$1" | cut -d ' ' -f 1; else shasum -a 256 "$1" | cut -d ' ' -f 1; fi
}

# Get the release for this computer into $work/rove. Gives false when
# there isn't one to download.
download() {
    file="rove-$kind.tar.gz"
    curl -fsSL --retry 2 "$from/$file" -o "$work/$file" 2> /dev/null || return 1
    curl -fsSL --retry 2 "$from/$file.sha256" -o "$work/$file.sha256" 2> /dev/null ||
        fail "the download has no checksum next to it, so I can't tell if it's whole." "try again in a few minutes."
    [ "$(checksum "$work/$file")" = "$(cut -d ' ' -f 1 "$work/$file.sha256")" ] ||
        fail "the download is damaged: its checksum doesn't match." "run the installer again."
    tar -xzf "$work/$file" -C "$work" rove
}

build() {
    have cargo && have git || fail "there's no ready-made Rove for this computer yet ($kind), and building it needs git and Rust's cargo." \
        "install Rust from https://rustup.rs, then run this again."
    say "No ready-made Rove for this computer ($kind) yet, so I'll build it. That takes a minute or two."
    git clone --quiet --depth 1 "$source" "$work/source"
    (cd "$work/source" && cargo build --release --quiet -p rove --bin rove)
    cp "$work/source/target/release/rove" "$work/rove"
    cp -R "$work/source/packages" "$work/packages"
}

# Get Rove's packages into $work/packages, for `rove add`.
packages() {
    [ ! -d "$work/packages" ] || return 0
    file="packages.tar.gz"
    curl -fsSL --retry 2 "$from/$file" -o "$work/$file" 2> /dev/null &&
        curl -fsSL --retry 2 "$from/$file.sha256" -o "$work/$file.sha256" 2> /dev/null &&
        [ "$(checksum "$work/$file")" = "$(cut -d ' ' -f 1 "$work/$file.sha256")" ] &&
        tar -xzf "$work/$file" -C "$work" packages
}

# Make sure new terminals find rove. Changes the shell's settings file
# only when they don't already.
add_to_path() {
    case ":$PATH:" in *":$bin:"*) return ;; esac
    case "${SHELL:-}" in
        */zsh) settings="${ZDOTDIR:-$HOME}/.zshrc" ;;
        */bash) if [ "$system" = Darwin ]; then settings="$HOME/.bash_profile"; else settings="$HOME/.bashrc"; fi ;;
        */fish) settings="" ;;
        *) settings="$HOME/.profile" ;;
    esac
    if [ -z "$settings" ]; then
        say "To find it by name, run: fish_add_path $bin"
        return
    fi
    if ! grep -qsF "$bin" "$settings"; then
        printf '\n# Rove\nexport PATH="%s:$PATH"\n' "$bin" >> "$settings"
        say "Added it to your PATH in $settings."
    fi
    say "This terminal doesn't know yet. Open a new one, or run:"
    say "  export PATH=\"$bin:\$PATH\""
}

main() {
    have curl || fail "I need curl to download Rove." "install curl, then run this again."
    from="${ROVE_INSTALL_FROM:-https://github.com/rove-language/rove/releases/latest/download}"
    source="${ROVE_SOURCE:-https://github.com/rove-language/rove}"
    home="${ROVE_HOME:-$HOME/.rove}"
    bin="$home/bin"

    system="$(uname -s)"
    case "$system" in
        Linux) os=linux ;;
        Darwin) os=macos ;;
        *) fail "Rove doesn't run on $system yet." "on Windows, install WSL (https://learn.microsoft.com/windows/wsl/install) and run this inside it." ;;
    esac
    case "$(uname -m)" in
        x86_64 | amd64) chip=x86_64 ;;
        arm64 | aarch64) chip=aarch64 ;;
        *) chip="$(uname -m)" ;;
    esac
    kind="$chip-$os"

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    download || build

    chmod +x "$work/rove"
    version="$("$work/rove" version)" || fail "the rove I got doesn't start on this computer."
    mkdir -p "$bin"
    # Move, not copy: a rove that's running keeps its old file.
    mv -f "$work/rove" "$bin/rove.new"
    mv -f "$bin/rove.new" "$bin/rove"
    say "Installed $version in $bin."
    if packages; then
        # Only Rove's own are replaced, so packages you keep there stay.
        mkdir -p "$home/packages"
        for package in "$work"/packages/*/; do
            name="$(basename "$package")"
            rm -rf "${home:?}/packages/$name"
            mv "$package" "$home/packages/$name"
        done
        say "Rove's packages are in $home/packages: rove add lists them."
    else
        say "I couldn't download Rove's packages, so rove add will look for them on GitHub. Run this again to retry."
    fi
    add_to_path

    if ! have cc && ! have gcc && ! have clang; then
        say ""
        say "One more thing: Rove needs a C compiler to run programs, and I can't find one."
        if [ "$os" = macos ]; then say "  xcode-select --install"; else say "  On Debian or Ubuntu: sudo apt install build-essential"; fi
    fi
    say ""
    say "Start with:  rove new my_app"
}

# Everything is in main, so a download that's cut off runs nothing.
main
