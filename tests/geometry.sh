#!/bin/bash
# Run only on the disposable Wayland socket created below.
set -eu
bin=$(realpath "$1")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -m700 "$tmp/runtime"
xml=/usr/share/wayland-protocols/stable/xdg-shell/xdg-shell.xml
wayland-scanner client-header "$xml" "$tmp/xdg-shell.h"
wayland-scanner private-code "$xml" "$tmp/xdg-shell.c"
cc -I"$tmp" "$(dirname "$0")/geometry.c" "$tmp/xdg-shell.c" -o "$tmp/probe" -lwayland-client
if [[ ${TEST_XWAYLAND:-0} == 1 ]]; then
    cc "$(dirname "$0")/xwayland-resize.c" -lX11 -o "$tmp/xprobe"
fi
env -i NO_AT_BRIDGE=1 HOME="$tmp" XDG_RUNTIME_DIR="$tmp/runtime" PATH=/usr/bin:/bin COSMIC_BACKEND=winit LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=wayland XDG_DATA_DIRS=/usr/share xvfb-run -a dbus-run-session -- /bin/bash -euc '
    args=(--no-xwayland)
    if [[ -x "$HOME/xprobe" ]]; then args=(); fi
    "$1" "${args[@]}" >"$HOME/log" 2>&1 &
    c=$!
    trap "kill $c 2>/dev/null || true" EXIT
    for i in {1..60}; do
        for socket in "$XDG_RUNTIME_DIR"/wayland-*; do
            [[ -S "$socket" ]] || continue
            export WAYLAND_DISPLAY="${socket##*/}"
            break 2
        done
        sleep .1
    done
    test -n "$WAYLAND_DISPLAY"
    sleep 1
    if [[ -x "$HOME/xprobe" ]]; then
        xp=$(pgrep -P "$c" -x Xwayland)
        DISPLAY=$(tr "\0" "\n" < "/proc/$xp/cmdline" | grep -E "^:[0-9]+$")
        export DISPLAY
        "$HOME/xprobe"
    fi
    mkfifo "$HOME/control"
    exec 3<>"$HOME/control"
    "$HOME/probe" <&3 > "$HOME/sizes" &
    p=$!
    trap "kill $p $c 2>/dev/null || true" EXIT
    expect_size() {
        for n in {1..30}; do
            if [[ $(tail -1 "$HOME/sizes") == "$1" ]]; then echo "observed $1"; return; fi
            sleep .1
        done
        cat "$HOME/sizes"; tail -15 "$HOME/log"; exit 1
    }
    scale() {
        cosmic-randr mode WINIT-0 1280 800 --scale "$1"
        sleep 1.2
    }
    expect_size 560x390
    scale 1
    profile="$HOME/.local/state/cosmic-comp/outputs.ron"
    cp "$profile" "$HOME/baseline"
    exec 4>"$XDG_RUNTIME_DIR/krdp-display.lock"
    exec 5>"$XDG_RUNTIME_DIR/cosmic-hermes.lock"
    flock -x 4
    flock -x 5
    scale 1.25
    cmp "$profile" "$HOME/baseline"
    flock -u 4
    printf x >&3
    expect_size 710x440
    sleep .5
    scale 1
    expect_size 560x390
    cmp "$profile" "$HOME/baseline"
    flock -u 5
    scale 1.25
    if cmp -s "$profile" "$HOME/baseline"; then
        echo "Profile writes did not resume after disconnect"
        exit 1
    fi
    expect_size 710x440
    scale 2
    read -r w h < <(tail -1 "$HOME/sizes" | tr x " ")
    echo "200% scale observed ${w}x${h}"
    ((w > 0 && w <= 640 && h > 0 && h <= 400))
    scale 1.25
    expect_size 710x440
' test "$bin"
