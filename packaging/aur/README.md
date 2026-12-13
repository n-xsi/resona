# AUR package

`PKGBUILD` is the recipe for [resona-bin](https://aur.archlinux.org/packages/resona-bin), which
installs the release's Linux build to `/usr/bin`. The release workflow fills in the version and
checksum, builds the package in an Arch Linux container to check it, and pushes it to the AUR
when the `AUR_SSH_KEY` secret is set (the private key of the AUR account that maintains it).

Installed this way, Resona leaves updating to the package manager (`yay -Syu`, `paru`).
