#!/bin/bash
# Runs the app against a fake daemon answering as another board, on a private
# bus standing in for the system bus, so nothing of this machine is read or
# written. The arguments are the fake daemon's; run it with none to list
# them.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
# shellcheck source=dev/fake-lib.sh
. dev/fake-lib.sh

# The app is single-instance over the session bus, which this leaves alone:
# a resident one would take the launch and show the real machine.
if pgrep -x frameguin >/dev/null; then
    echo "quit the running frameguin first" >&2
    exit 1
fi

build_fake
private_dir
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$dir/bus"
start_bus "$dir/bus"
start_fake "$@"

target/debug/frameguin
