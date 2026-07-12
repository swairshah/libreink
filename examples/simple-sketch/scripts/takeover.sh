#!/bin/bash
# Launch the sketch in full-takeover mode: stop xochitl, host the e-ink
# engine with an rm2fb server (timower/rM2-stuff), run the app against it
# (instant ink), ALWAYS restore xochitl on exit.
#
# Exit the sketch with FIVE fingers on the glass at once, or SIGTERM.
# Escape hatch if anything wedges: ssh root@<tablet> 'systemctl start xochitl'.

SERVER_PID=

restore() {
    if [ -n "$SERVER_PID" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
        kill -INT "$SERVER_PID" 2>/dev/null   # SIGINT = its clean shutdown
        for _ in 1 2 3 4 5 6 7 8 9 10; do
            kill -0 "$SERVER_PID" 2>/dev/null || break
            sleep 0.3
        done
        kill -9 "$SERVER_PID" 2>/dev/null
    fi
    systemctl start xochitl
}
trap restore EXIT INT TERM

HERE=$(cd "$(dirname "$0")" && pwd)

# The rm2fb server dlopens the vendor libqsgepaper.so and hosts the panel.
# Use a copy shipped next to this script if present; otherwise borrow the
# one another libreink app installed (Paper's, here).
SERVER="$HERE/rm2fb_server"
[ -x "$SERVER" ] || SERVER=/home/root/xovi/exthome/appload/alt-ui/rm2fb_server
if [ ! -x "$SERVER" ]; then
    echo "no rm2fb_server found; install one next to takeover.sh" >&2
    exit 1
fi

systemctl stop xochitl
sleep 0.5

LD_LIBRARY_PATH="$(dirname "$SERVER")" "$SERVER" >/tmp/rm2fb.log 2>&1 &
SERVER_PID=$!

# Wait for its control socket (init takes a moment: waveform table load).
for _ in $(seq 1 100); do
    [ -S /var/run/rm2fb.sock ] && break
    kill -0 "$SERVER_PID" 2>/dev/null || { echo "rm2fb server died, see /tmp/rm2fb.log"; exit 1; }
    sleep 0.1
done
sleep 0.5

HOME=/home/root "$HERE/libreink-simple-sketch" >>/tmp/libreink-sketch.log 2>&1
echo "sketch-takeover: closed ($?), restoring xochitl"
