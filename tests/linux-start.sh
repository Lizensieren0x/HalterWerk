#!/usr/bin/env bash
# Startet die App und prüft, dass sie ein Fenster öffnet und nicht abstürzt.
# Aufruf: xvfb-run -a dbus-run-session -- bash tests/linux-start.sh PROGRAMM
set -euo pipefail
programm=$1
daten=$(mktemp -d)
export HALTERWERK_DATENORDNER="$daten"
# Virtuelle Bildschirme haben keine Grafikkarte.
export WEBKIT_DISABLE_DMABUF_RENDERER=1 LIBGL_ALWAYS_SOFTWARE=1

command -v xwininfo >/dev/null || sudo apt-get install -y x11-utils
"$programm" 2>"$daten/fehler.txt" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT

for _ in $(seq 60); do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "Die App hat sich beendet:"
    cat "$daten/fehler.txt"
    exit 1
  fi
  fenster=$(xwininfo -root -tree)
  if [[ $fenster == *'"Halterwerk"'* ]]; then
    sleep 5
    kill -0 "$pid" || { cat "$daten/fehler.txt"; exit 1; }
    echo "ok: Fenster ist offen, App läuft"
    exit 0
  fi
  sleep 1
done
echo "Kein Fenster nach 60 Sekunden:"
cat "$daten/fehler.txt"
exit 1
