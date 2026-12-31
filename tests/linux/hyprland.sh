#!/bin/bash
# Dictates with Enbate7 on Hyprland and changes the shortcut while it runs.
# Started by arch.sh inside its container; prints what happened at each step.
set -u
if [ "${GITHUB_ACTIONS:-}" != true ] || [ ! -e /.dockerenv ] || [ -e ~/.local/bin/claude ]; then
  echo "This only runs in a GitHub Actions container." >&2
  exit 1
fi
here=$(cd "$(dirname "$0")" && pwd) || exit 1
out=$1
# Mesa's device picker crashes on the pretend screens.
export NODEVICE_SELECT=1
export OUT="$out" LIBSEAT_BACKEND=seatd XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Hyprland
[ -n "${ENBATE7_DOWNLOADS:-}" ] || unset ENBATE7_DOWNLOADS

if command -v start-hyprland > /dev/null; then start-hyprland > "$out/hyprland.log" 2>&1 & else Hyprland > "$out/hyprland.log" 2>&1 & fi
for _ in $(seq 20); do
  WAYLAND_DISPLAY=$(ls "$XDG_RUNTIME_DIR" | grep -E '^wayland-[0-9]+$' | head -1)
  [ -n "$WAYLAND_DISPLAY" ] && break
  sleep 1
done
if [ -z "$WAYLAND_DISPLAY" ]; then
  echo "Hyprland did not start"
  grep -iE "err|crit|fail" "$out/hyprland.log" | tail -30
  exit 1
fi
HYPRLAND_INSTANCE_SIGNATURE=$(ls "$XDG_RUNTIME_DIR/hypr" | head -1)
export WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE
dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE XDG_SESSION_TYPE
sleep 3
if ! hyprctl version | grep -i "^hyprland"; then
  echo "Hyprland stopped"
  cat "$XDG_RUNTIME_DIR"/hypr/*/hyprland.log "$out/hyprland.log" 2> /dev/null | grep -iE "err|crit|fail|warn|drm|render" | tail -50
  find ~/.cache/hyprland -type f -exec head -60 {} + 2> /dev/null
  exit 1
fi
hyprctl monitors | head -2

pulseaudio --start --exit-idle-time=-1
pactl load-module module-null-sink sink_name=voice > /dev/null
pactl set-default-sink voice
pactl set-default-source voice.monitor
sh /repo/site/install.sh
install -m755 "$here/claude-stand-in.sh" ~/.local/bin/claude
enbate7=~/.local/bin/enbate7
"$enbate7" --version
gdb -q -batch -ex "handle SIGPIPE nostop noprint pass" -ex run -ex "bt 40" -ex "info sharedlibrary" \
  --args "$(readlink -f "$enbate7")" app --hidden > "$out/app.log" 2>&1 &
app=$!
for _ in $(seq 150); do
  if ! kill -0 $app 2> /dev/null; then
    echo "Enbate7 stopped"
    sed 's/\x1b\[[0-9;]*m//g' "$out/app.log" | grep -v "New Thread\|Thread .* exited" | cut -c1-220 | tail -90
    cp ~/.local/share/oolha/logs/*.log "$out/"
    exit 1
  fi
  grep -qs "prewarmed local transcription" ~/.local/share/oolha/logs/*.log && break
  sleep 2
done
# Its start and done sounds would play into the made-up microphone.
"$enbate7" settings set sound_effects false
"$enbate7" status

# speak <name> <modifier> <key>: holds the keys while the sentence plays
speak() {
  rm -f "$out/claude-heard.txt"
  wtype -M "$2" -P "$3" -s 8000 -p "$3" -m "$2" &
  local keys=$!
  sleep 1
  "$enbate7" status | grep -i capture | sed 's/^/    while held: /'
  paplay "$here/arabic.wav"
  grim "$out/speaking-$1.png" 2> /dev/null
  wait $keys
  for _ in $(seq 40); do [ -s "$out/claude-heard.txt" ] && break; sleep 1; done
  echo "    Claude was given: [$(tr '\n' ' ' < "$out/claude-heard.txt" 2> /dev/null | tail -c 200)]"
}
echo "== start"
echo "== 1. Alt+D"
"$enbate7" settings set dictation_hotkey "Alt+D"
sleep 3
speak 1 alt d
echo "== 2. Ctrl+F9, changed while it runs"
"$enbate7" settings set dictation_hotkey "Ctrl+F9"
sleep 3
speak 2 ctrl F9
echo "== 3. the old Alt+D must do nothing"
wtype -M alt -P d -s 2500 -p d -m alt &
sleep 1.5
"$enbate7" status | grep -i capture | sed 's/^/    while held: /'
wait $!
echo "== 4. press once, press again"
"$enbate7" settings set shortcut_mode toggle
sleep 3
rm -f "$out/claude-heard.txt"
wtype -M ctrl -k F9 -m ctrl
sleep 1
paplay "$here/arabic.wav"
"$enbate7" status | grep -i capture | sed 's/^/    keys up, still speaking: /'
wtype -M ctrl -k F9 -m ctrl
for _ in $(seq 40); do [ -s "$out/claude-heard.txt" ] && break; sleep 1; done
echo "    Claude was given: [$(tr '\n' ' ' < "$out/claude-heard.txt" 2> /dev/null | tail -c 200)]"
echo "== 5. hyprctl"
hyprctl globalshortcuts
echo "== log"
sed 's/\x1b\[[0-9;]*m//g' ~/.local/share/oolha/logs/*.log | grep -iE "compositor|desktop assigns|shortcut|refus|WARN|ERROR" | cut -c1-220 | tail -25
cp ~/.local/share/oolha/logs/*.log "$out/"
"$enbate7" quit --force
echo "== done"
