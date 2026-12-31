#!/bin/bash
# Prepares a throwaway Arch container and dictates in it on Hyprland, as a
# person's own user: tests/linux/hyprland.sh. Run by try-linux.yml.
set -eu
if [ "${GITHUB_ACTIONS:-}" != true ] || [ ! -e /.dockerenv ]; then
  echo "This only runs in a GitHub Actions container." >&2
  exit 1
fi
pacman -Syu --noconfirm --needed hyprland xdg-desktop-portal xdg-desktop-portal-hyprland seatd mesa \
  wtype wl-clipboard grim jq pulseaudio pulseaudio-alsa alsa-lib vulkan-icd-loader vulkan-swrast \
  libxkbcommon-x11 openblas openssl-3 dbus gdb > /tmp/pacman.log 2>&1 || { tail -20 /tmp/pacman.log; exit 1; }
pacman -Q hyprland aquamarine
useradd -m -G video,render,input,seat tester 2> /dev/null || useradd -m -G video,render,input tester
mkdir -p /run/user/1000 /results
chown tester /run/user/1000 /results
chmod 700 /run/user/1000
# The container's groups have other numbers than the machine's.
chmod 666 /dev/dri/* || true
ls -l /dev/dri || true
SEATD_VTBOUND=0 seatd -u tester > /results/seatd.log 2>&1 &
sleep 1
status=0
su tester -c "cd ~ && GITHUB_ACTIONS=true ENBATE7_DOWNLOADS='${ENBATE7_DOWNLOADS:-}' XDG_RUNTIME_DIR=/run/user/1000 dbus-run-session bash /repo/tests/linux/hyprland.sh /results" || status=$?
# The machine's own user uploads these.
chmod -R a+rX /results
exit $status
