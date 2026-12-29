set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$(uname -s)" != Darwin ]; then
    echo "请在安装了 Xcode 命令行工具的 macOS 上运行" >&2
    exit 1
fi
cargo build --release --locked --target-dir target
app=target/release/MOHP.app
icons=target/release/mohp.iconset
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
for side in 16 32 128 256 512; do
    sips -z "$side" "$side" mohp.png --out "$icons/icon_${side}x${side}.png" >/dev/null
    sips -z "$((side * 2))" "$((side * 2))" mohp.png --out "$icons/icon_${side}x${side}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/mohp.icns"
install -m 755 target/release/mohp "$app/Contents/MacOS/mohp"
install -m 644 packaging/macos/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '应用已生成于 %s\n' "$app"
