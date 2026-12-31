#!/bin/sh
# Publishes dist/release (scripts/make-release.sh) and site/ for everyone, in
# the public repository iknevo/oolha-downloads. A published version is never
# replaced: raise the version in Cargo.toml for a new one.
#
#   scripts/publish-release.sh          the apps and the site
#   scripts/publish-release.sh --site   only the site, scripts and texts
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
repo=iknevo/oolha-downloads
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
files="$root/dist/release"

case "${1:-}" in
  '')
    message="Oolha $version"
    (cd "$files" && shasum -a 256 -c SHA256SUMS)
    [ "$(wc -l < "$files/SHA256SUMS")" -eq 3 ] || { echo "SHA256SUMS should list three files." >&2; exit 1; }
    # An installed Oolha refuses an update without these.
    for file in Oolha-windows-x64.zip oolha-linux-x64.tar.gz; do
      "$root/scripts/release-key.sh" check "$version" "$files/$file"
    done
    if gh release view "v$version" -R "$repo" >/dev/null 2>&1; then
      echo "Version $version is already published." >&2
      exit 1
    fi
    ;;
  --site) message="Update the site" ;;
  *) sed -n '2,8p' "$0" >&2; exit 1 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
gh repo clone "$repo" "$work/public" -- --quiet
cp "$root/site/index.html" "$root/site/icon.svg" "$root/site/backdrop.jpg" "$root/site/output.png" \
  "$root/site/inter.woff2" "$root/site/inter-license.txt" \
  "$root/site/install.sh" "$root/site/install.ps1" "$root/LICENSE" \
  "$root/THIRD_PARTY_NOTICES.md" "$root/packaging/downloads/README.md" "$work/public/"
# GitHub Pages serves the files as they are.
: > "$work/public/.nojekyll"
cd "$work/public"
git add -A
if ! git diff --cached --quiet; then
  # The account's private GitHub address, so no email becomes public.
  git -c user.name=iknevo -c "user.email=$(gh api user -q '"\(.id)+\(.login)@users.noreply.github.com"')" \
    commit --quiet --no-verify -m "$message"
  git push --quiet origin HEAD:main
fi
[ "${1:-}" != --site ] || exit 0
gh release create "v$version" -R "$repo" --target main --title "Oolha $version" \
  --notes "Install or update with the command on [Oolha's site](https://iknevo.github.io/oolha-downloads/). Windows and Linux are early." \
  "$files/Oolha-macos-arm64.zip" "$files/Oolha-windows-x64.zip" \
  "$files/oolha-linux-x64.tar.gz" "$files/SHA256SUMS" \
  "$files/Oolha-windows-x64.zip.sig" "$files/oolha-linux-x64.tar.gz.sig"
