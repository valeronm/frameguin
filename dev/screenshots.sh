#!/bin/bash
# Takes the README's screenshots, all but hardware.png, into docs/screenshots
# or the directory given: the app against the fake daemon's `screenshots`
# machine, in a headless GNOME Shell with buses and directories of its own, so
# the desktop and a frameguin running on it are left alone.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$(realpath -m "${1:-$root/docs/screenshots}")"
cd "$root"
# shellcheck source=dev/fake-lib.sh
. dev/fake-lib.sh

fail() {
    echo "$1" >&2
    exit 1
}

command -v gnome-shell >/dev/null || fail "GNOME Shell is not installed: the screenshots are taken in one"
tray=
for uuid in ubuntu-appindicators@ubuntu.com appindicatorsupport@rgcjonas.gmail.com; do
    for share in "${XDG_DATA_HOME:-$HOME/.local/share}" /usr/local/share /usr/share; do
        if [ -z "$tray" ] && [ -d "$share/gnome-shell/extensions/$uuid" ]; then
            tray="$share/gnome-shell/extensions/$uuid"
        fi
    done
done
[ -n "$tray" ] || fail "the AppIndicator extension is not installed: GNOME Shell draws no tray icon without it"

# GTK replaces a font or icon theme it does not find, without an error. The
# user's own data directory is not searched, the session having one of its own.
font="Ubuntu Sans" icons=Yaru-blue-dark
missing=
[ -n "$(XDG_DATA_HOME=/nonexistent fc-list ":family=$font" family)" ] || missing+=", the $font font"
theme=
IFS=: read -ra shares <<<"${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
for share in "${shares[@]}"; do
    if [ -f "$share/icons/$icons/index.theme" ]; then theme="$share"; fi
done
[ -n "$theme" ] || missing+=", the $icons icon theme"
[ -z "$missing" ] || fail "not installed for all users: ${missing#, }"

build_fake
mkdir -p "$out"
private_dir

app_id=io.github.valeronm.Frameguin
extensions="$dir/data/gnome-shell/extensions"
mkdir -p "$dir"/{run,state,cache,config/{gtk-4.0,glib-2.0/settings}} \
    "$extensions" "$dir"/data/icons/hicolor/{scalable,symbolic}/apps
chmod 700 "$dir/run"
cp -rL "$tray" "$extensions/"
cp -r dev/screenshots "$extensions/screenshots@frameguin"
cp "data/icons/$app_id.svg" "$dir/data/icons/hicolor/scalable/apps/"
cp "data/icons/$app_id-symbolic.svg" "$dir/data/icons/hicolor/symbolic/apps/"

cat >"$dir/config/glib-2.0/settings/keyfile" <<KEYFILE
[org/gnome/shell]
enabled-extensions=['screenshots@frameguin', '${tray##*/}']
disable-extension-version-validation=true
welcome-dialog-last-shown-version='999'

[org/gnome/desktop/interface]
color-scheme='prefer-dark'
accent-color='blue'
enable-animations=false

[org/gnome/desktop/background]
picture-options='none'
primary-color='#1c3f66'
color-shading-type='solid'
KEYFILE
# With no settings portal on the bus, GTK reads its font, icons and title-bar
# buttons from here alone.
cat >"$dir/config/gtk-4.0/settings.ini" <<SETTINGS
[Settings]
gtk-font-name=$font 11
gtk-icon-theme-name=$icons
gtk-decoration-layout=:close
SETTINGS

start_bus "$dir/system"
start_bus "$dir/session"
# The shell crashes on the answer the fake daemon gives for polkit, so its own
# system bus is an empty one.
start_bus "$dir/shell-system"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$dir/system"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$dir/session"
start_fake screenshots

export XDG_RUNTIME_DIR="$dir/run" XDG_CONFIG_HOME="$dir/config" XDG_DATA_HOME="$dir/data"
export XDG_STATE_HOME="$dir/state" XDG_CACHE_HOME="$dir/cache"
export GSETTINGS_BACKEND=keyfile ADW_DISABLE_PORTAL=1 GTK_A11Y=none LC_ALL=C.UTF-8
unset DISPLAY WAYLAND_DISPLAY

# answering <name> <pid> <log>
answering() {
    await_name "$DBUS_SESSION_BUS_ADDRESS" "$1" "$2" && return
    cat "$3" >&2
    fail "$1 did not start"
}

DBUS_SYSTEM_BUS_ADDRESS="unix:path=$dir/shell-system" gnome-shell --headless --no-x11 --mode=user --wayland-display=screenshots \
    --virtual-monitor 3200x2400 >"$dir/shell.log" 2>&1 &
started+=($!)
answering "$app_id.Screenshots" $! "$dir/shell.log"

call() {
    gdbus call --session --timeout 60 "$@" >/dev/null
}
shoot() {
    call --dest "$app_id.Screenshots" --object-path / --method "$app_id.Screenshots.$1" "${@:2}"
}

# The one monitor at twice the scale, in the mode it came up in.
serial="$(gdbus call --session --dest org.gnome.Mutter.DisplayConfig \
    --object-path /org/gnome/Mutter/DisplayConfig \
    --method org.gnome.Mutter.DisplayConfig.GetCurrentState)"
[[ "$serial" =~ ^\(uint32\ ([0-9]+),\ \[\(\(\'([^\']+)\',[^\)]*\),\ \[\(\'([^\']+)\' ]] || fail "no monitor in: $serial"
call --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig \
    --method org.gnome.Mutter.DisplayConfig.ApplyMonitorsConfig \
    "${BASH_REMATCH[1]}" 1 \
    "[(0, 0, 2.0, 0, true, [('${BASH_REMATCH[2]}', '${BASH_REMATCH[3]}', {})])]" '{}'

WAYLAND_DISPLAY=screenshots target/debug/frameguin >"$dir/app.log" 2>&1 &
started+=($!)
answering "$app_id" $! "$dir/app.log"

# Where each tab sits along the bar at the bottom of a window at its default
# width.
power=62 fans=157 input=252 lights=347
tab() {
    shoot Click Frameguin "$1" 30
}

tab $power
shoot Window Frameguin "$out/power.png"
tab $input
shoot Window Frameguin "$out/input.png"
tab $lights
shoot Window Frameguin "$out/lights.png"
# Tall enough for the whole curve editor.
shoot Resize Frameguin 820
tab $fans
shoot Window Frameguin "$out/fans.png"
call --dest "$app_id" --object-path "/${app_id//.//}" \
    --method org.gtk.Actions.Activate status "[<('charger', false, '')>]" '{}'
shoot Window Readings "$out/port.png"
shoot TrayMenu "$out/tray.png"

echo "took power, input, lights, fans, port and tray into $out"
