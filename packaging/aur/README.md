# resona-bin

`PKGBUILD` is the recipe for `resona-bin`, which installs the release's Linux build to
`/usr/bin`. With each release, the release workflow fills in the version and checksum, builds
the package in an Arch Linux container, signs it with Resona's packaging key (the
`ARCH_SIGNING_KEY` secret; the public key is `packaging/arch/resona.asc`), and publishes it with a
signed index to the `arch` release, Resona's pacman repository. It then installs it from there to
check it. When the `AUR_SSH_KEY` secret is set, it also pushes the package to the AUR.

The AUR push has never been set up, so `resona-bin` isn't on the AUR yet: it needs an AUR account,
with the public half of the `AUR_SSH_KEY` key added to it.

Installed this way, Resona leaves updating to the package manager (`sudo pacman -Syu`).
