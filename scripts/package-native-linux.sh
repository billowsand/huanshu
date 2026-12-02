#!/usr/bin/env bash
# 构建 Linux 的 pacman 包（pkg.tar.zst）。
#
#   scripts/package-native-linux.sh             # 编辑器，产出到 dist-package/
#   scripts/package-native-linux.sh --player    # 独立播放器，产出到 dist-package/
#   scripts/package-native-linux.sh /tmp/pkgs   # 指定输出目录
#   scripts/package-native-linux.sh --player /tmp/pkgs
#
# 需要：cargo（Rust 工具链）、makepkg（pacman-utils）、bsdtar、zstd。
# 产物：
#   huanshu-native-<version>-<rel>-x86_64.pkg.tar.zst
#   huanshu-player-<version>-<rel>-x86_64.pkg.tar.zst
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mode="native"
out=""
for arg in "$@"; do
  case "$arg" in
    --player) mode="player" ;;
    -h|--help)
      sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*)
      echo "不认识的参数：$arg" >&2
      exit 2
      ;;
    *)
      if [ -n "$out" ]; then
        echo "只能指定一个输出目录" >&2
        exit 2
      fi
      out="$arg"
      ;;
  esac
done
out="${out:-$root/dist-package}"

for tool in cargo makepkg bsdtar zstd; do
  command -v "$tool" >/dev/null || { echo "缺少 $tool" >&2; exit 1; }
done

if [ "$mode" = "player" ]; then
  pkgbase="huanshu-player"
  pkgbuild_dir="$root/packaging/arch/player"
  cargo_args=(--bin huanshu-player)
else
  pkgbase="huanshu-native"
  pkgbuild_dir="$root/packaging/arch"
  cargo_args=()
fi

# 版本号只有一个来源：apps/huanshu-native/Cargo.toml。
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/apps/huanshu-native/Cargo.toml" | head -1)"
pkgver="$(sed -n "s/^pkgver=\(.*\)$/\1/p" "$pkgbuild_dir/PKGBUILD" | head -1)"
if [ "$version" != "$pkgver" ]; then
  echo "版本对不上：Cargo.toml 是 $version，PKGBUILD 是 $pkgver" >&2
  exit 1
fi

echo "==> 编译 release（$pkgbase $version）"
cd "$root"
cargo build --release -p huanshu-native "${cargo_args[@]}"

mkdir -p "$out"
echo "==> makepkg"
cd "$pkgbuild_dir"
PKGDEST="$out" makepkg --nodeps --noconfirm --force --cleanbuild --clean

pkg="$(ls -t "$out"/"$pkgbase"-[0-9]*-x86_64.pkg.tar.zst | head -1)"
echo "==> 产物：$pkg"
echo "==> 安装：sudo pacman -U \"$pkg\""
pacman -Qip "$pkg" | head -20
