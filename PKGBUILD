# Maintainer: scubba
#
# Part of ewe. Built the same way as komble-arch, and for the same
# hard-won reasons — see the two notes below before changing anything here.

pkgname=ewe-settings
# The git TAG and the pacman pkgver are different strings and always
# will be: a tag may carry -beta, an Arch pkgver may not contain a
# hyphen. Of the legal spellings only 0.12.1beta sorts BELOW the
# eventual 0.12.1 under vercmp. The archive is addressed by the TAG and
# extracts to <repo>-<tag without the leading v>, so the source URL and
# the directory below follow _tag, never pkgver. The release workflow
# rewrites both.
_tag=v0.29.0-beta
pkgver=0.29.0beta
pkgrel=1
pkgdesc="ewe Settings, the settings app for the ewe desktop"
arch=('x86_64' 'aarch64')
url="https://github.com/prj786/ewe-settings"
license=('MIT')

# A native app on libewe (ewe's toolkit on iced) since 0.28.0-beta: no web view.
# winit opens Wayland and xkbcommon with dlopen, so they are listed here; the
# ICU data for dates and numbers is compiled in. quickshell: `qs ipc` to the
# shell. Everything it runs (ewe-conf, hyprctl, nmcli, ewe-bt, timedatectl …)
# comes with ewe.
depends=('wayland' 'libxkbcommon' 'quickshell')
# git: libewe is a git dependency, pinned by rev in Cargo.lock.
makedepends=('rust' 'cargo' 'git')

# The app was called hypr-shell-settings before the DE became ewe; these three
# make pacman treat this package as its direct successor (installing it removes
# the old one instead of file-conflicting with it).
provides=('hypr-shell-settings')
conflicts=('hypr-shell-settings')
replaces=('hypr-shell-settings')

source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/$_tag.tar.gz")
sha256sums=('SKIP')

# Arch enables LTO in makepkg.conf, which injects -flto into CFLAGS/LDFLAGS.
# Any crate shipping hand-written assembly (ring, via rustls) fails to link with
# a wall of "undefined symbol: ring_core_*". Rust-level LTO stays on via
# [profile.release], so the binary is unaffected.
options=(!lto !debug)

build() {
  cd "$srcdir/$pkgname-${_tag#v}"
  cargo build --release --locked -p ewe-settings
}

package() {
  cd "$srcdir/$pkgname-${_tag#v}"
  install -Dm755 target/release/ewe-settings "$pkgdir/usr/bin/ewe-settings"
  # A shell that predates the rename still launches `hypr-settings`.
  ln -s ewe-settings "$pkgdir/usr/bin/hypr-settings"
  install -Dm644 packaging/ewe-settings.desktop \
    "$pkgdir/usr/share/applications/ewe-settings.desktop"
  for s in 32 64 128 256; do
    install -Dm644 "packaging/icons/${s}x${s}.png" \
      "$pkgdir/usr/share/icons/hicolor/${s}x${s}/apps/ewe-settings.png"
  done
  install -Dm644 packaging/ewe-settings.svg \
    "$pkgdir/usr/share/icons/hicolor/scalable/apps/ewe-settings.svg"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
