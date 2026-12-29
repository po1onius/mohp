set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml)
if [[ ${1:-} != "v$version" ]]; then
    echo "发布标签应与 Cargo.toml 一致，预期 v$version" >&2
    exit 1
fi

host=$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')
arch=${host%%-*}
case "$host" in
    *-unknown-linux-gnu) platform=linux ;;
    *-pc-windows-msvc) platform=windows ;;
    aarch64-apple-darwin) platform=macos ;;
    *) echo "暂不支持在 $host 上打包" >&2; exit 1 ;;
esac

name="mohp-$version-$platform-$arch"
out="dist/v$version"
mkdir -p "$out"
echo "正在构建 $name"
if [[ $platform == macos ]]; then
    bash packaging/macos/build.sh "$name"
    app="target/release/$name.app"
    ditto -c -k --keepParent "$app" "$out/$name.zip"
else
    cargo build --release --locked --target-dir target
    if [[ $platform == linux ]]; then
        install -m 755 target/release/mohp "target/release/$name"
        "target/release/$name" --help
        tar -czf "$out/$name.tar.gz" -C target/release "$name"
    else
        cp target/release/mohp.exe "target/release/$name.exe"
        python -m zipfile -c "$out/$name.zip" "target/release/$name.exe"
    fi
fi
