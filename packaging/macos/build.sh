set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$(uname -s)" != Darwin ]; then
    echo "请在安装了 Xcode 命令行工具的 macOS 上运行" >&2
    exit 1
fi
cargo build --release --locked --target-dir target
app=target/release/MOHP.app
mkdir -p "$app/Contents/MacOS"
install -m 755 target/release/mohp "$app/Contents/MacOS/mohp"
install -m 644 packaging/macos/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '应用已生成于 %s\n' "$app"
