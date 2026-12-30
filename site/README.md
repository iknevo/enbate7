# Oolha's site

One page with no build step: open `index.html` in a browser. `output.png` is the
top of `docs/images/output.png`.

`install.sh` (macOS and Linux) and `install.ps1` (Windows) are the install
commands the page shows. They download the latest release, check it against its
`SHA256SUMS`, and install it for one person. `OOLHA_DOWNLOADS` points them at
another folder or address for a test.

Nothing here is published yet. The page and scripts expect a public repository
named `iknevo/oolha-downloads`, with the site on its GitHub Pages and these
files on its latest release: `Oolha-macos-arm64.zip`, `Oolha-windows-x64.zip`,
`oolha-linux-x64.tar.gz` and `SHA256SUMS`.
