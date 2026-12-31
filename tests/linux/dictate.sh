#!/bin/bash
# Dictates with an installed Enbate7 on an X11 desktop that exists only for this
# test: a virtual microphone, a text field, and a stand-in for Claude Code.
# Prints what happened at each step. Run by .github/workflows/try-linux.yml.
set -u
# It installs a stand-in as ~/.local/bin/claude and quits Enbate7: never on
# someone's computer, and never over a real Claude Code.
if [ "${GITHUB_ACTIONS:-}" != true ] || [ "$(uname -s)" != Linux ]; then
  echo "This only runs on a GitHub Actions Linux machine." >&2
  exit 1
fi
if [ -e ~/.local/bin/claude ] || [ -L ~/.local/bin/claude ]; then
  echo "Claude Code is already here; not replacing it." >&2
  exit 1
fi
here=$(cd "$(dirname "$0")" && pwd) || exit 1
out=${1:?the folder for results}
mkdir -p "$out" ~/.local/bin || exit 1
enbate7=~/.local/bin/enbate7
export DISPLAY=:99 XDG_SESSION_TYPE=x11
unset WAYLAND_DISPLAY
Xvfb :99 -screen 0 1280x800x24 > /dev/null 2>&1 &
pulseaudio --start --exit-idle-time=-1
pactl load-module module-null-sink sink_name=voice > /dev/null
pactl set-default-sink voice
pactl set-default-source voice.monitor
export OUT="$out"
install -m755 "$here/claude-stand-in.sh" ~/.local/bin/claude
python3 "$here/field.py" "$out/field.txt" &

start() { "$enbate7" app --hidden > "$out/app.log" 2>&1 & }
ready() {
  for _ in $(seq 150); do
    if "$enbate7" status 2> /dev/null | grep -q "running" &&
      "$enbate7" status 2> /dev/null | grep -qi "capture  *idle" &&
      grep -qs "prewarmed local transcription" ~/.local/share/oolha/logs/*.log; then
      return 0
    fi
    sleep 2
  done
  echo "    never ready"
}
field() { cat "$out/field.txt" 2> /dev/null; }
wait_for_text() {
  for _ in $(seq 60); do
    [ "$(field)" != "$before" ] && break
    sleep 1
  done
  after=$(field)
  echo "    typed: [${after#"$before"}]"
  echo "    Claude was given: [$(tr '\n' ' ' < "$out/claude-heard.txt" 2> /dev/null | tail -c 240)]"
}
# speak <number> <hold|tap> <keys>: says the sentence with the shortcut
speak() {
  local number=$1 way=$2
  shift 2
  before=$(field)
  rm -f "$out/claude-heard.txt"
  local chord
  chord=$(IFS=+; echo "$*")
  if [ "$way" = hold ]; then xdotool keydown "$@"; else xdotool key "$chord"; fi
  sleep 1
  paplay "$here/arabic.wav"
  "$enbate7" status | grep -i capture | sed 's/^/    while speaking: /'
  import -window root "$out/speaking-$number.png"
  ps -eo comm= | grep -ix hex | sed 's/^/    HEX PROCESS: /'
  sleep .5
  if [ "$way" = hold ]; then xdotool keyup "$@"; else xdotool key "$chord"; fi
  wait_for_text
}
# The shortcut that was replaced must do nothing.
old() {
  before=$(field)
  xdotool keydown "$@"
  sleep 1.5
  "$enbate7" status | grep -i capture | sed 's/^/    old shortcut held: /'
  xdotool keyup "$@"
  sleep 6
  if [ "$(field)" = "$before" ]; then echo "    old shortcut typed nothing"; else after=$(field); echo "    OLD SHORTCUT TYPED: before [$before] after [$after]"; fi
}

echo "== start"
start
ready
# Its start and done sounds would play into the made-up microphone.
"$enbate7" settings set sound_effects false
"$enbate7" status
echo "== 1. the first shortcut, held"
"$enbate7" settings get dictation_hotkey
speak 1 hold alt space
echo "== 2. Ctrl+Shift+D, changed while it runs"
"$enbate7" settings set dictation_hotkey "Ctrl+Shift+D"
sleep 3
speak 2 hold ctrl shift d
old alt space
echo "== 3. press once, press again"
"$enbate7" settings set shortcut_mode toggle
sleep 3
speak 3 tap ctrl shift d
echo "== 4. back to hold"
"$enbate7" settings set shortcut_mode hold
sleep 3
speak 4 hold ctrl shift d
echo "== 5. after a restart"
"$enbate7" quit
sleep 6
rm -f ~/.local/share/oolha/logs/*.log
start
ready
"$enbate7" settings get dictation_hotkey
speak 5 hold ctrl shift d
echo "== anything of Hex's"
ps -eo pid=,comm=,args= | grep -iw hex | grep -v grep
ls -d ~/.config/hex ~/.local/share/hex 2> /dev/null
cp ~/.local/share/oolha/logs/*.log "$out/"
"$enbate7" quit --force
echo "== done"
