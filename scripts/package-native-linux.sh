#!/usr/bin/env bash
# 构建 Linux 的 pacman 包（pkg.tar.zst）。
#
#   scripts/package-native-linux.sh            # 产出到 dist-package/
#   scripts/package-native-linux.sh /tmp/pkgs  # 产出到指定目录
#
# 需要：cargo（Rust 工具链）、makepkg（pacman-utils）、bsdtar、zstd。
# 产物：huanshu-native-<version>-<rel>-x86_64.pkg.tar.zst
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/dist-package}"

for tool in cargo makepkg bsdtar zstd; do
  command -v "$tool" >/dev/null || { echo "缺少 $tool" >&2; exit 1; }
done

# 版本号只有一个来源：apps/huanshu-native/Cargo.toml。
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/apps/huanshu-native/Cargo.toml" | head -1)"
pkgver="$(sed -n "s/^pkgver=\(.*\)$/\1/p" "$root/packaging/arch/PKGBUILD" | head -1)"
if [ "$version" != "$pkgver" ]; then
  echo "版本对不上：Cargo.toml 是 $version，PKGBUILD 是 $pkgver" >&2
  exit 1
fi

echo "==> 编译 release（$version）"
cd "$root"
cargo build --release -p huanshu-native

mkdir -p "$out"
echo "==> makepkg"
cd "$root/packaging/arch"
PKGDEST="$out" makepkg --nodeps --noconfirm --cleanbuild --clean

pkg="$(ls -t "$out"/huanshu-native-[0-9]*-x86_64.pkg.tar.zst | head -1)"
echo "==> 产物：$pkg"
echo "==> 安装：sudo pacman -U \"$pkg\""
pacman -Qip "$pkg" | head -20
