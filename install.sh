#!/bin/bash
# Installs (default) or removes (--uninstall) the frameguin daemon and app,
# system-wide. Idempotent: re-run after editing any file to update the
# install. Run with sudo.
set -euo pipefail

src="$(cd "$(dirname "$0")" && pwd)"

# Installed as $prefix/libexec/frameguin-uninstall.sh, where removing is all
# this can do. Its own location is the only record of the prefix it was
# installed under, so an uninstall undoes that install rather than the default.
default_prefix=/usr/local
case "${0##*/}" in
    *uninstall*)
        set -- --uninstall "$@"
        default_prefix="${src%/libexec}"
        ;;
esac

if [ "$(id -u)" -ne 0 ]; then
    echo "run with sudo" >&2
    exit 1
fi

app_id="io.github.valeronm.Frameguin"
# /usr/local is the FHS directory for software installed outside the package
# manager. polkit, D-Bus and the icon theme read from fixed system
# directories, so PREFIX does not move their files.
prefix="${PREFIX:-$default_prefix}"

# An image-based system such as Fedora Atomic mounts /usr read-only and keeps
# /usr/local writable. polkit reads actions from /usr/local/share only since
# version 126. The bus reads a copy in /usr/local/share first, and what is
# written to an unlocked /usr can be lost at the next boot.
share=/usr/share
if [ ! -w "$share" ] || [ -e "/usr/local/share/dbus-1/system-services/$app_id.service" ]; then
    share=/usr/local/share
fi

# A checkout has the binaries in cargo's build tree; a release tarball ships
# them beside this script.
built="$src/target/release"
[ -x "$built/frameguin" ] || built="$src"

data="$src/data"
# Rendered outside the build tree so a sudo run leaves no root-owned files in it.
rendered="$(mktemp -d)"
trap 'rm -rf "$rendered"' EXIT

# mode, source, destination triples — the single list both modes use. Kept as
# separate elements rather than delimited strings so a path is never parsed.
files=(
    # This script, so --uninstall stays available: get.sh unpacks into a
    # temporary directory it deletes, taking the only other copy with it.
    # First, so an install stopped partway can still be removed.
    755 "$src/install.sh"                      "$prefix/libexec/frameguin-uninstall.sh"
    755 "$built/frameguin-daemon"              "$prefix/libexec/frameguin-daemon"
    755 "$built/frameguin"                     "$prefix/bin/frameguin"
    644 "$data/$app_id.conf"                   "/etc/dbus-1/system.d/$app_id.conf"
    644 "$rendered/$app_id.service"            "$share/dbus-1/system-services/$app_id.service"
    # /etc, not /usr/lib: /usr/lib/systemd/system belongs to the package
    # manager.
    644 "$rendered/frameguin-daemon.service"   "/etc/systemd/system/frameguin-daemon.service"
    644 "$data/frameguin-restore.service"      "/etc/systemd/system/frameguin-restore.service"
    644 "$data/frameguin-sleep.service"        "/etc/systemd/system/frameguin-sleep.service"
    644 "$data/$app_id.policy"                 "$share/polkit-1/actions/$app_id.policy"
    644 "$data/$app_id.desktop"                "$share/applications/$app_id.desktop"
    644 "$data/icons/$app_id.svg"              "$share/icons/hicolor/scalable/apps/$app_id.svg"
    644 "$data/icons/$app_id-symbolic.svg"     "$share/icons/hicolor/symbolic/apps/$app_id-symbolic.svg"
    # The app icon again for the tray, under a name with no -symbolic sibling
    # for Plasma to swap it for.
    644 "$data/icons/$app_id.svg"              "$share/icons/hicolor/scalable/apps/$app_id-color.svg"
)

if [ "${1:-}" = "--uninstall" ]; then
    # Stop running instances first: the resident tray app would otherwise
    # linger as a broken ghost after its binary and daemon are removed.
    pkill -x frameguin 2>/dev/null || true
    state=/var/lib/frameguin
    keep_state=
    if [ "${2:-}" = "--keep-state" ]; then
        keep_state=asked
    # The next install would save a moved fan start still in the embedded
    # controller as the factory's.
    elif grep -qs '^fan_factory=' "$state/state" &&
        ! busctl call "$app_id" /io/github/valeronm/Frameguin \
            "${app_id}1.Thermal" SetFanShift n 0; then
        keep_state=fan
    fi
    systemctl stop frameguin-daemon.service 2>/dev/null || true
    systemctl disable frameguin-restore.service 2>/dev/null || true
    systemctl disable frameguin-sleep.service 2>/dev/null || true
    # Removing this script while it runs is safe: bash reads through an open
    # descriptor, which unlink does not invalidate.
    for ((i = 0; i < ${#files[@]}; i += 3)); do
        # An install made while /usr was unlocked may have left a second copy.
        rm -f "${files[i + 2]}" "${files[i + 2]/#"$share"//usr/local/share}"
        [ ! -w /usr/share ] || rm -f "${files[i + 2]/#"$share"//usr/share}"
    done
    if [ -z "$keep_state" ]; then
        rm -rf "$state"
    fi
    systemctl daemon-reload
    gtk-update-icon-cache -f "$share/icons/hicolor" 2>/dev/null || true
    if [ "$keep_state" = fan ]; then
        echo "The fan could not be set back to Factory, so its original temperatures stay in $state."
        echo "Once the embedded controller has restarted, that directory can be deleted."
    fi
    if [ -n "$keep_state" ]; then
        echo "A fan setting other than Factory stays until the embedded controller restarts, which a power-off on battery makes it do."
    fi
    echo "uninstalled. Per-user autostart entries remain; remove yours with:"
    echo "  rm -f ~/.config/autostart/$app_id.desktop"
    exit 0
fi

if [ ! -x "$built/frameguin-daemon" ] || [ ! -x "$built/frameguin" ]; then
    echo "binaries missing from $built" >&2
    echo "in a checkout, build them first (as your user, not root):" >&2
    echo "  dev/build.sh" >&2
    exit 1
fi

# The tarball carries no dependency metadata, so a missing or outdated library
# surfaces here rather than at launch. libadwaita keeps one soname across its
# 1.x releases, so only resolving every symbol (-r) tells a too-old one apart.
linked="$(ldd -r "$built/frameguin" "$built/frameguin-daemon" 2>&1)"
missing="$(awk '/=> not found/ {print "  " $1}' <<<"$linked" | sort -u)"
if [ -n "$missing" ]; then
    # ID_LIKE carries the parent distribution, so derivatives match without
    # being listed. The names below are a best effort for distributions this
    # is not built on; the sonames above are the part that is always true.
    # shellcheck source=/dev/null
    . /etc/os-release 2>/dev/null || true
    {
        echo "these shared libraries are missing:"
        echo "$missing"
        echo "install the runtime libraries first:"
        case " ${ID:-} ${ID_LIKE:-} " in
            *" debian "*|*" ubuntu "*)
                echo "  sudo apt install libgtk-4-1 libadwaita-1-0 polkitd" ;;
            *" fedora "*) echo "  sudo dnf install gtk4 libadwaita polkit" ;;
            *" arch "*)   echo "  sudo pacman -S gtk4 libadwaita polkit" ;;
            *" suse "*)   echo "  sudo zypper install libgtk-4-1 libadwaita-1-0 polkit" ;;
            *) echo "  GTK 4, libadwaita and polkit — your package manager can"
               echo "  name the package for a soname above" ;;
        esac
    } >&2
    exit 1
fi

# A missing library also leaves every function it provides undefined, which is
# why this is asked only once none is missing.
outdated="$(awk '/undefined symbol|version .* not found/ {$1 = $1; print "  " $0}' <<<"$linked" | sort -u)"
if [ -n "$outdated" ]; then
    {
        echo "the installed libraries are older than these binaries need:"
        echo "$outdated"
        echo "the minimum versions: https://github.com/valeronm/frameguin#install"
    } >&2
    exit 1
fi

if [ "$share" != /usr/share ]; then
    # "pkaction version 127", and "0.120" before the numbering changed.
    polkit="$(pkaction --version 2>/dev/null)" || true
    polkit="${polkit##* }"
    if ! [ "${polkit%%.*}" -ge 126 ] 2>/dev/null; then
        echo "installing under $share needs polkit 126 or newer; found ${polkit:-none}; nothing was installed" >&2
        exit 1
    fi
fi

# *.in templates carry the daemon's absolute path.
for tmpl in "$data"/*.in; do
    name="${tmpl##*/}"
    sed "s|@LIBEXECDIR@|$prefix/libexec|g" "$tmpl" >"$rendered/${name%.in}"
done

# install runs once per file, so a source found missing mid-loop leaves the
# files before it written.
for ((i = 0; i < ${#files[@]}; i += 3)); do
    if [ ! -e "${files[i + 1]}" ]; then
        echo "${files[i + 1]##*/} is missing; nothing was installed" >&2
        exit 1
    fi
done

# Everything that can refuse has run; what follows is advisory.

# Warn (but don't refuse — containers, CI, and pre-swap installs are all
# legitimate) when this doesn't look like Framework hardware.
if [ "$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null)" != "Framework" ]; then
    echo "warning: this does not look like a Framework laptop; installing anyway" >&2
    echo "         (the app will show no controls on unsupported hardware)" >&2
fi

# Stop running app instances so the update takes effect immediately, and
# remember whether the invoking user had one — only that user's instance can
# be restarted (a GUI is launched inside its owner's session).
# Matched by process name: the desktop entries launch by name, so the command
# line carries whichever path the launcher resolved, if any.
app_was_running=""
if [ -n "${SUDO_USER:-}" ] && pgrep -x -u "$SUDO_USER" frameguin >/dev/null 2>&1; then
    app_was_running=1
fi
pkill -x frameguin 2>/dev/null || true

# Installed by 0.3.1 and earlier releases.
rm -f "/usr/share/metainfo/$app_id.metainfo.xml" "$prefix/share/man/man1/frameguin.1"
for ((i = 0; i < ${#files[@]}; i += 3)); do
    install -Dm"${files[i]}" "${files[i + 1]}" "${files[i + 2]}"
done
gtk-update-icon-cache -f "$share/icons/hicolor" 2>/dev/null || true

systemctl daemon-reload
systemctl enable frameguin-restore.service
systemctl enable frameguin-sleep.service
# Pick up the new bus policy without restarting the bus.
systemctl reload dbus 2>/dev/null || busctl call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig || true
# polkit misses an action whose directory did not exist when it started.
[ "$share" = /usr/share ] || systemctl try-reload-or-restart polkit.service || true
# A daemon left running would go on serving the old build. The fingerprint
# blink's switch needs one up even where none ran, and no client may be there
# to bring it.
systemctl restart frameguin-daemon.service 2>/dev/null || true

if [ -n "$app_was_running" ] && [ -n "${SUDO_USER:-}" ]; then
    if systemd-run --machine="$SUDO_USER@.host" --user --collect \
        "$prefix/bin/frameguin" --gapplication-service >/dev/null 2>&1; then
        echo "installed and restarted (tray)."
        exit 0
    fi
    echo "note: could not restart the app; launch it from the app grid" >&2
fi

echo "installed. Launch with: frameguin (or from the app grid)"
