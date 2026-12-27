# shellcheck shell=bash
# Setup for running the app against the fake daemon: a private directory,
# private buses and the fake, all gone when the script ends.

started=()
dir=

cleanup() {
    # Any of them may have exited already, or never started.
    kill "${started[@]}" 2>/dev/null || true
    wait "${started[@]}" 2>/dev/null || true
    if [ -n "$dir" ]; then rm -rf "$dir"; fi
}

private_dir() {
    trap cleanup EXIT
    # A socket path is capped at 108 bytes.
    dir="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/frameguin-fake.XXXXXX")"
}

build_fake() {
    # Building the daemon's package with the feature would put the stubs in
    # target/debug/frameguin-daemon as well.
    cargo build -p frameguin -p frameguin-daemon --features frameguin-daemon/fake \
        --bin frameguin --bin frameguin-fake-daemon
}

start_bus() {
    local socket="$1" bus
    if command -v dbus-daemon >/dev/null; then
        dbus-daemon --config-file=dev/bus.conf --nofork --address="unix:path=$socket" &
    else
        # dbus-broker opens no socket of its own, and needs XDG_RUNTIME_DIR to
        # reach the user's systemd.
        systemd-socket-activate -E XDG_RUNTIME_DIR -l "$socket" \
            dbus-broker-launch --config-file dev/bus.conf --scope user &
    fi
    bus=$!
    started+=("$bus")
    until [ -S "$socket" ]; do
        kill -0 "$bus" 2>/dev/null || return 1
        sleep 0.1
    done
}

# await_name <bus address> <name> <pid>: fails where the program ends first or
# does not own the name in time.
await_name() {
    local deadline=$((SECONDS + 15))
    until busctl --address="$1" status "$2" >/dev/null 2>&1; do
        kill -0 "$3" 2>/dev/null || return 1
        if [ "$SECONDS" -ge "$deadline" ]; then
            echo "$2 did not answer within 15 seconds" >&2
            return 1
        fi
        sleep 0.1
    done
}

# start_fake <arguments>: the fake daemon on DBUS_SYSTEM_BUS_ADDRESS. Nothing
# on a private bus activates the daemon, so it has to own its name before the
# app dials.
start_fake() {
    target/debug/frameguin-fake-daemon "$@" &
    started+=($!)
    await_name "$DBUS_SYSTEM_BUS_ADDRESS" io.github.valeronm.Frameguin $!
}
