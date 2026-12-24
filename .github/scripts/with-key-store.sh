#!/usr/bin/env bash
# Runs a command on Linux with a session bus and an unlocked, empty key store of its own.
# Needs the packages dbus and gnome-keyring. Usage: with-key-store.sh <command> [<argument> ...]
set -euo pipefail

KEYRINGS=$(mktemp -d)
trap 'rm -rf "$KEYRINGS"' EXIT
export KEYRINGS
dbus-run-session -- bash -euo pipefail -c '
  # The password of the new keyring is an empty line.
  echo | XDG_DATA_HOME="$KEYRINGS" gnome-keyring-daemon --unlock --components=secrets
  # Whoever asks before the daemon is on the bus would start a second, locked one.
  owned() {
    dbus-send --session --print-reply --dest=org.freedesktop.DBus / \
      org.freedesktop.DBus.NameHasOwner string:org.freedesktop.secrets | grep -q "boolean true"
  }
  for _ in $(seq 100); do owned && break; sleep 0.1; done
  owned
  "$@"
' bash "$@"
