#!/usr/bin/env bash
# Builds the hinge .deb from a prebuilt binary: `cargo build --release` first.
#   ARCH     dpkg arch (default: dpkg --print-architecture)
#   BIN      binary    (default: target/release/hinge)
#   VERSION  (default: <crate version>+git<YYYYMMDD>.<HHMM>.<sha>, UTC commit time)
#   OUTDIR   (default: dist)
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
pkg="$here/packaging"
ARCH="${ARCH:-$(dpkg --print-architecture)}"
BIN="${BIN:-$here/target/release/hinge}"
base="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)"
VERSION="${VERSION:-$base+git$(TZ=UTC git -C "$here" log -1 --date=format-local:%Y%m%d.%H%M --format=%cd).$(git -C "$here" rev-parse --short HEAD)}"
OUTDIR="${OUTDIR:-$here/dist}"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"

install -Dm755 "$BIN" "$stage/usr/bin/hinge"
strip "$stage/usr/bin/hinge"
install -Dm644 "$pkg/hinge.service" "$stage/usr/lib/systemd/system/hinge.service"
install -Dm644 "$pkg/60-hinge.rules" "$stage/usr/lib/udev/rules.d/60-hinge.rules"
install -Dm755 "$pkg/hinge.sleep" "$stage/usr/lib/systemd/system-sleep/hinge"
install -Dm644 "$here/doc/hinge.8" "$stage/usr/share/man/man8/hinge.8"
gzip -9n "$stage/usr/share/man/man8/hinge.8"
doc="$stage/usr/share/doc/hinge"
install -Dm644 "$pkg/deb/copyright" "$doc/copyright"
cat > "$doc/changelog" <<CL
hinge ($VERSION) unstable; urgency=medium

  * Binary package of a prebuilt hinge.

 -- Brian Villemarette <BVMiko@gmail.com>  $(date -R)
CL
gzip -9n "$doc/changelog"
chmod 644 "$doc/changelog.gz"

# dpkg-shlibdeps needs a debian/control to exist; it reads the library deps from the ELF.
shl="$(mktemp -d)"
mkdir "$shl/debian"
printf 'Source: hinge\n\nPackage: hinge\nArchitecture: any\n' > "$shl/debian/control"
shlibs="$(cd "$shl" && DEB_HOST_ARCH="$ARCH" dpkg-shlibdeps -O -e"$stage/usr/bin/hinge" | sed -n 's/^shlibs:Depends=//p')"
rm -rf "$shl"

size="$(du -sk "$stage" | cut -f1)"
mkdir "$stage/DEBIAN"
sed -e "s/@VERSION@/$VERSION/" -e "s/@ARCH@/$ARCH/" -e "s/@SIZE@/$size/" -e "s/@SHLIBS@/$shlibs/" \
  "$pkg/deb/control.in" > "$stage/DEBIAN/control"
for s in postinst prerm postrm; do
  install -m755 "$pkg/deb/$s" "$stage/DEBIAN/$s"
done

mkdir -p "$OUTDIR"
deb="$OUTDIR/hinge_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb"
echo "built: $deb"
