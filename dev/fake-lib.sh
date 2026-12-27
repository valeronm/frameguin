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

# await <what fails> <pid> <command>: fails where the program ends first or the
# command does not succeed in time.
await() {
    local failure="$1" pid="$2" limit=15
    local deadline=$((SECONDS + limit))
    shift 2
    until "$@" >/dev/null 2>&1; do
        kill -0 "$pid" 2>/dev/null || return 1
        if [ "$SECONDS" -ge "$deadline" ]; then
            echo "$failure within $limit seconds" >&2
            return 1
        fi
        sleep 0.1
    done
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
    await "the bus did not open $socket" "$bus" test -S "$socket"
}

# await_name <bus address> <name> <pid>
await_name() {
    await "$2 did not answer" "$3" busctl --address="$1" status "$2"
}

# start_fake <arguments>: the fake daemon on DBUS_SYSTEM_BUS_ADDRESS. Nothing
# on a private bus activates the daemon, so it has to own its name before the
# app dials.
start_fake() {
    target/debug/frameguin-fake-daemon "$@" &
    started+=($!)
    await_name "$DBUS_SYSTEM_BUS_ADDRESS" io.github.valeronm.Frameguin $!
}
