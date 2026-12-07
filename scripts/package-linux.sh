#!/usr/bin/env bash
# ==============================================================================
# Package FerriVault Linux release artifacts:
#   - Standalone binary  (ferrivault-linux-x86_64)
#   - AppImage           (ferrivault-<version>-x86_64.AppImage)
#   - Debian package     (ferrivault_<version>_amd64.deb)
#   - RPM package        (ferrivault-<version>-1.x86_64.rpm)
#   - Arch Linux package (ferrivault-<version>-1-x86_64.pkg.tar.zst)
#
# Usage:
#   ./scripts/package-linux.sh <binary_path> <version> <output_dir>
# ==============================================================================
set -euo pipefail

BINARY_PATH="${1:?Usage: $0 <binary_path> <version> <output_dir>}"
RAW_VERSION="${2:?Usage: $0 <binary_path> <version> <output_dir>}"
OUT_DIR="${3:?Usage: $0 <binary_path> <version> <output_dir>}"

VERSION="${RAW_VERSION#v}"
# Sanitize version for Debian/RPM/Arch packaging (replace '-' with '~' for pre-releases if any)
PKG_VERSION="$(echo "$VERSION" | tr '-' '~')"

if [[ ! -f "$BINARY_PATH" ]]; then
  echo "Error: binary not found at $BINARY_PATH" >&2
  exit 1
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESKTOP_FILE="$REPO_ROOT/assets/ferrivault.desktop"
LICENSE_FILE="$REPO_ROOT/LICENSE"
ICONS_DIR="$REPO_ROOT/assets/icons"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

install_common_tree() {
  local root="$1"
  local license_dir="$2"

  install -Dm755 "$BINARY_PATH" "$root/usr/bin/ferrivault"
  install -Dm644 "$DESKTOP_FILE" "$root/usr/share/applications/ferrivault.desktop"
  install -Dm644 "$ICONS_DIR/32x32.png" "$root/usr/share/icons/hicolor/32x32/apps/ferrivault.png"
  install -Dm644 "$ICONS_DIR/64x64.png" "$root/usr/share/icons/hicolor/64x64/apps/ferrivault.png"
  install -Dm644 "$ICONS_DIR/128x128.png" "$root/usr/share/icons/hicolor/128x128/apps/ferrivault.png"
  install -Dm644 "$ICONS_DIR/128x128@2x.png" "$root/usr/share/icons/hicolor/256x256/apps/ferrivault.png"
  install -Dm644 "$ICONS_DIR/icon.png" "$root/usr/share/icons/hicolor/512x512/apps/ferrivault.png"
  install -Dm644 "$LICENSE_FILE" "$root/$license_dir/LICENSE"
}

echo "==> Copying standalone Linux binary"
install -Dm755 "$BINARY_PATH" "$OUT_DIR/ferrivault-linux-x86_64"

# ------------------------------------------------------------------------------
# 1. Debian package (.deb)
# ------------------------------------------------------------------------------
if command -v dpkg-deb >/dev/null 2>&1; then
  echo "==> Building Debian package (.deb)"
  DEB_ROOT="$WORK_DIR/deb-root"
  install_common_tree "$DEB_ROOT" "usr/share/doc/ferrivault"

  INSTALLED_KB="$(du -sk "$DEB_ROOT" | awk '{print $1}')"
  mkdir -p "$DEB_ROOT/DEBIAN"
  cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: ferrivault
Version: ${PKG_VERSION}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Depends: libc6, libgcc-s1, libgl1, libxkbcommon0, libx11-6
Maintainer: Victor Guardiola <victor.guardiola@gmail.com>
Homepage: https://github.com/ferrivault/ferrivault
Description: Fast, secure pure-Rust client for Bitwarden, Vaultwarden, and KeePass
 FerriVault is a 100% pure-Rust native desktop and CLI password manager for
 Bitwarden, self-hosted Vaultwarden, and local KeePass (.kdbx) databases.
EOF

  dpkg-deb --build --root-owner-group "$DEB_ROOT" "$OUT_DIR/ferrivault_${PKG_VERSION}_amd64.deb"
else
  echo "Warning: dpkg-deb not found, skipping .deb package" >&2
fi

# ------------------------------------------------------------------------------
# 2. RPM package (.rpm)
# ------------------------------------------------------------------------------
if command -v rpmbuild >/dev/null 2>&1; then
  echo "==> Building RPM package (.rpm)"
  RPM_TOP="$WORK_DIR/rpmbuild"
  RPM_STAGE="$WORK_DIR/rpm-stage"
  mkdir -p "$RPM_TOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
  install_common_tree "$RPM_STAGE" "usr/share/licenses/ferrivault"

  cat > "$RPM_TOP/SPECS/ferrivault.spec" <<EOF
%global debug_package %{nil}
%define _build_id_links none

Name:           ferrivault
Version:        ${PKG_VERSION}
Release:        1
Summary:        Fast, secure pure-Rust client for Bitwarden, Vaultwarden, and KeePass
License:        GPL-3.0-only
URL:            https://github.com/ferrivault/ferrivault
Requires:       glibc, libgcc, libxkbcommon, libX11, libglvnd-glx

%description
FerriVault is a 100% pure-Rust native desktop and CLI password manager for
Bitwarden, self-hosted Vaultwarden, and local KeePass (.kdbx) databases.

%install
cp -a "${RPM_STAGE}/." %{buildroot}/

%files
%attr(0755, root, root) /usr/bin/ferrivault
/usr/share/applications/ferrivault.desktop
/usr/share/icons/hicolor/32x32/apps/ferrivault.png
/usr/share/icons/hicolor/64x64/apps/ferrivault.png
/usr/share/icons/hicolor/128x128/apps/ferrivault.png
/usr/share/icons/hicolor/256x256/apps/ferrivault.png
/usr/share/icons/hicolor/512x512/apps/ferrivault.png
%license /usr/share/licenses/ferrivault/LICENSE
EOF

  rpmbuild --define "_topdir $RPM_TOP" --target x86_64 -bb "$RPM_TOP/SPECS/ferrivault.spec"
  cp "$RPM_TOP"/RPMS/x86_64/ferrivault-*.rpm "$OUT_DIR/ferrivault-${PKG_VERSION}-1.x86_64.rpm"
else
  echo "Warning: rpmbuild not found, skipping .rpm package" >&2
fi

# ------------------------------------------------------------------------------
# 3. Arch Linux package (.pkg.tar.zst)
# ------------------------------------------------------------------------------
if command -v bsdtar >/dev/null 2>&1 && command -v zstd >/dev/null 2>&1; then
  echo "==> Building Arch Linux package (.pkg.tar.zst)"
  ARCH_ROOT="$WORK_DIR/arch-root"
  install_common_tree "$ARCH_ROOT" "usr/share/licenses/ferrivault"

  UNCOMPRESSED_BYTES="$(du -sb "$ARCH_ROOT" | awk '{print $1}')"
  BUILD_DATE="$(date -u +%s)"

  cat > "$ARCH_ROOT/.PKGINFO" <<EOF
# Generated by FerriVault release packager
pkgname = ferrivault
pkgbase = ferrivault
pkgver = ${PKG_VERSION}-1
pkgdesc = Fast, secure pure-Rust desktop & CLI client for Bitwarden, Vaultwarden, and KeePass
url = https://github.com/ferrivault/ferrivault
builddate = ${BUILD_DATE}
packager = FerriVault CI <victor.guardiola@gmail.com>
size = ${UNCOMPRESSED_BYTES}
arch = x86_64
license = GPL-3.0-only
depend = glibc
depend = gcc-libs
depend = libxkbcommon
depend = libx11
depend = libglvnd
EOF

  (
    cd "$ARCH_ROOT"
    LANG=C bsdtar -czf .MTREE --format=mtree \
      --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' \
      --uid 0 --gid 0 --uname root --gname root \
      .PKGINFO usr
    LANG=C bsdtar --uid 0 --gid 0 --uname root --gname root -cf - \
      .PKGINFO .MTREE usr \
      | zstd -T0 -9 -o "$OUT_DIR/ferrivault-${PKG_VERSION}-1-x86_64.pkg.tar.zst"
  )
else
  echo "Warning: bsdtar or zstd not found, skipping Arch .pkg.tar.zst package" >&2
fi

# ------------------------------------------------------------------------------
# 4. AppImage (.AppImage)
# ------------------------------------------------------------------------------
APPIMAGETOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
if [[ -n "$APPIMAGETOOL" && -x "$APPIMAGETOOL" ]]; then
  echo "==> Building AppImage (.AppImage)"
  APPDIR="$WORK_DIR/FerriVault.AppDir"
  install_common_tree "$APPDIR" "usr/share/licenses/ferrivault"

  # AppImage root metadata & icon (embedded into the AppImage so file managers show the icon)
  install -Dm644 "$DESKTOP_FILE" "$APPDIR/ferrivault.desktop"
  install -Dm644 "$ICONS_DIR/128x128@2x.png" "$APPDIR/ferrivault.png"
  cp "$APPDIR/ferrivault.png" "$APPDIR/.DirIcon"

  cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/ferrivault" "$@"
EOF
  chmod 0755 "$APPDIR/AppRun"

  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 \
    "$APPIMAGETOOL" --no-appstream "$APPDIR" "$OUT_DIR/ferrivault-${VERSION}-x86_64.AppImage"
  chmod 0755 "$OUT_DIR/ferrivault-${VERSION}-x86_64.AppImage"
else
  echo "Warning: appimagetool not found (set APPIMAGETOOL=/path/to/appimagetool), skipping .AppImage" >&2
fi

echo "==> Generated Linux release artifacts in $OUT_DIR:"
ls -lh "$OUT_DIR"
