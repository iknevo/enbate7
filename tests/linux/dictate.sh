#!/bin/bash
# Dictates with an installed Oolha on an X11 desktop that exists only for this
# test: a virtual microphone, a text field, and a stand-in for Claude Code.
# Prints what happened at each step. Run by .github/workflows/try-linux.yml.
set -u
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$PWD/try-linux}
mkdir -p "$out" ~/.local/bin
oolha=~/.local/bin/oolha
export DISPLAY=:99 XDG_SESSION_TYPE=x11
unset WAYLAND_DISPLAY
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
pulseaudio --start --exit-idle-time=-1
pactl load-module module-null-sink sink_name=voice >/dev/null
pactl set-default-sink voice
pactl set-default-source voice.monitor

cat > ~/.local/bin/claude <<E
#!/bin/sh
printf '%s\n' "\$@" > "$out/claude-arguments.txt"
cat > "$out/claude-heard.txt"
echo "ENGLISH FROM CLAUDE"
