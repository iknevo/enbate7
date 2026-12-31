#!/bin/sh
# Enbate7 was called Oolha up to 3.10. An installed Oolha looks for its update in
# the public repository iknevo/oolha-downloads, under the names it had then, and
# refuses anything else. This gives it one version of Enbate7 there; from that
# version on, it looks in iknevo/enbate7. Needed once, after publish-release.sh,
# and that repository then has to stay as it is, never renamed or deleted.
#
#   scripts/release-former.sh             puts the files in dist/former
#   scripts/release-former.sh --publish   does that and publishes them
set -eu

case "${1:-}" in '' | --publish) ;; *) sed -n '2,10p' "$0" >&2; exit 1 ;; esac
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
repo=iknevo/oolha-downloads
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
files="$root/dist/release"
out="$root/dist/former"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

(cd "$files" && shasum -a 256 -c SHA256SUMS)
mkdir -p "$out"
rm -f "$out"/Oolha-*.zip "$out"/oolha-*.tar.gz "$out"/*.sig "$out/SHA256SUMS"

# The same apps, under their former names. A signature covers what is in a Mac
# app, not the name of its folder.
ditto -x -k "$files/Enbate7-macos-arm64.zip" "$work/mac"
mv "$work/mac/Enbate7.app" "$work/mac/Oolha.app"
codesign --verify --deep --strict "-R=$(cat "$root/app/enbate7-update-requirement.txt")" "$work/mac/Oolha.app"
[ "$(plutil -extract CFBundleShortVersionString raw "$work/mac/Oolha.app/Contents/Info.plist")" = "$version" ] ||
  { echo "dist/release is not version $version." >&2; exit 1; }
ditto -c -k --keepParent "$work/mac/Oolha.app" "$out/Oolha-macos-arm64.zip"

mkdir "$work/windows" "$work/linux"
unzip -q "$files/Enbate7-windows-x64.zip" -d "$work/windows"
mv "$work/windows/Enbate7.exe" "$work/windows/Oolha.exe"
(cd "$work/windows" && zip -qr "$out/Oolha-windows-x64.zip" .)

tar -xzf "$files/enbate7-linux-x64.tar.gz" -C "$work/linux"
mv "$work/linux/enbate7" "$work/linux/oolha"
mv "$work/linux/oolha/enbate7" "$work/linux/oolha/oolha"
# Without the Mac's own file attributes, which other systems' tar warns about.
COPYFILE_DISABLE=1 tar --no-xattrs -czf "$out/oolha-linux-x64.tar.gz" -C "$work/linux" oolha

for file in Oolha-windows-x64.zip oolha-linux-x64.tar.gz; do
  "$root/scripts/release-key.sh" sign "$version" "$out/$file"
  "$root/scripts/release-key.sh" check "$version" "$out/$file"
done
(cd "$out" && shasum -a 256 Oolha-macos-arm64.zip Oolha-windows-x64.zip oolha-linux-x64.tar.gz > SHA256SUMS && cat SHA256SUMS)
[ "${1:-}" = --publish ] || exit 0

# The page and the install commands there lead to Enbate7's. Its own release has
# to be out first.
gh release view "v$version" -R iknevo/enbate7 >/dev/null
if gh release view "v$version" -R "$repo" >/dev/null 2>&1; then
  echo "Version $version is already published." >&2
  exit 1
fi
gh repo clone "$repo" "$work/public" -- --quiet
cp "$root"/site/former/* "$work/public/"
cd "$work/public"
git add -A
if ! git diff --cached --quiet; then
  git -c user.name=iknevo -c "user.email=$(gh api user -q '"\(.id)+\(.login)@users.noreply.github.com"')" \
    commit --quiet --no-verify -m "Oolha is now Enbate7"
  git push --quiet origin HEAD:main
fi
gh release create "v$version" -R "$repo" --target main --title "Enbate7 $version" \
  --notes "Oolha is now [Enbate7](https://iknevo.github.io/enbate7/). An installed Oolha updates to it from here." \
  "$out/Oolha-macos-arm64.zip" "$out/Oolha-windows-x64.zip" "$out/oolha-linux-x64.tar.gz" \
  "$out/SHA256SUMS" "$out/Oolha-windows-x64.zip.sig" "$out/oolha-linux-x64.tar.gz.sig"
