# Oolha's site

One page with no build step: open `index.html` in a browser. `output.png` is the
top of `docs/images/output.png`. `inter.woff2` is the app's typeface, Inter, with
only the characters the page uses; its licence is `inter-license.txt`.

`install.sh` (macOS and Linux) and `install.ps1` (Windows) are the install
commands the page shows. They download the latest release, check it against its
`SHA256SUMS`, and install it for one person. `OOLHA_DOWNLOADS` points them at
another folder or address for a test.

The public repository `iknevo/oolha-downloads` serves this folder with GitHub
Pages at https://iknevo.github.io/oolha-downloads/, and its latest release holds
`Oolha-macos-arm64.zip`, `Oolha-windows-x64.zip`, `oolha-linux-x64.tar.gz` and
`SHA256SUMS`. To publish a new version:

1. Raise `version` in `Cargo.toml`, commit and push.
2. Run the **Build Oolha** action for Windows and for Linux, then **Check the
   installers** with those two runs.
3. `scripts/make-release.sh <windows run> <linux run>` on the Mac that holds the
   signing certificate.
4. `scripts/publish-release.sh`

`scripts/publish-release.sh --site` publishes a change to the site alone.
