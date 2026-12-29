set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ $(uname -s) != Darwin || $(uname -m) != arm64 ]]; then
    echo "请在使用 Apple 芯片的 Mac 上通过原生 ARM64 终端运行，并安装 Xcode" >&2
    exit 1
fi
cargo build --release --locked --target-dir target
if [[ $(lipo -archs target/release/mohp) != arm64 ]]; then
    echo "macOS 应用只打包 ARM64 可执行文件" >&2
    exit 1
fi
app="target/release/${1:-MOHP}.app"
executable="${1:-mohp}"
version=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml)
icons=target/release/mohp.iconset
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
for side in 16 32 128 256 512; do
    sips -z "$side" "$side" mohp.png --out "$icons/icon_${side}x${side}.png" >/dev/null
    sips -z "$((side * 2))" "$((side * 2))" mohp.png --out "$icons/icon_${side}x${side}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/mohp.icns"
install -m 755 target/release/mohp "$app/Contents/MacOS/$executable"
install -m 644 packaging/macos/Info.plist "$app/Contents/Info.plist"
plutil -replace CFBundleExecutable -string "$executable" "$app/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '应用已生成于 %s\n' "$app"
