#!/usr/bin/env bash
# Packages an unpacked release directory as a .deb. Run on Debian or Ubuntu:
#   deploy/build-deb.sh <release-dir> <version>
# The package puts the release under /usr/lib/tatu and runs its install.sh from
# postinst, so the .deb and the tarball install through the same code. Caddy and
# git are dependencies because install.sh cannot apt-get while apt holds its lock.
# Removing the package stops Tatu and keeps /srv/tatu (apps, database, keys).
set -euo pipefail
release=$1 version=$2
arch=$(dpkg --print-architecture)
pkg=$(mktemp -d)
mkdir -p "$pkg/DEBIAN" "$pkg/usr/lib"
cp -R "$release" "$pkg/usr/lib/tatu"

cat > "$pkg/DEBIAN/control" <<EOF
Package: tatu
Version: $version
Architecture: $arch
Maintainer: candidosales <candidosales@users.noreply.github.com>
Depends: git, caddy, openssl, openssh-client
Homepage: https://github.com/candidosales/tatu
Description: Push to git, your Docker Compose app is live
EOF

cat > "$pkg/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
[ "$1" = configure ] || exit 0
/usr/lib/tatu/deploy/install.sh
EOF

cat > "$pkg/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
[ "$1" = remove ] || exit 0
systemctl disable --now tatu.service tatu-root.socket || true
rm -f /etc/systemd/system/tatu.service /etc/systemd/system/tatu-root.socket \
  /etc/systemd/system/tatu-root@.service /etc/systemd/system/caddy.service.d/tatu.conf \
  /usr/local/bin/tatu
systemctl daemon-reload
EOF

chmod 0755 "$pkg/DEBIAN/postinst" "$pkg/DEBIAN/prerm"
# xz, not zstd, so older dpkg versions can read it.
dpkg-deb -Zxz --root-owner-group --build "$pkg" "tatu_${version}_${arch}.deb" >/dev/null
rm -rf "$pkg"
echo "tatu_${version}_${arch}.deb"
