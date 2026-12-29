# MOHP 开发指南 · Development

[中文首页](../README.md) · [English README](../README.en.md)

## 本地构建 · Build from source

准备 Rust 1.100+ 和对应平台的 GPUI 依赖，在仓库根目录运行 Cargo 命令。演示模式可用于调试界面，无需墨墨账号。

Install Rust 1.100+ and the GPUI dependencies for your platform. Run Cargo from the repository root. Demo mode lets you work on the UI without a MaiMemo account.

[Linux](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md) · [Windows](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/windows.md) · [macOS](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/macos.md)

```sh
git clone https://github.com/po1onius/mohp.git
cd mohp
cargo run --locked -- --demo --settings
```

| 命令 · Command | 用途 · Purpose |
| --- | --- |
| `cargo run --locked -- --demo` | 离线演示，每 8 秒提醒一次 · Offline demo with an 8-second interval |
| `cargo run --locked -- --settings` | 打开正式设置页 · Open settings for the live client |
| `cargo build --release --locked` | 构建优化版本 · Build `target/release/mohp` or `target\release\mohp.exe` |

### Linux

Linux 优先使用 Wayland Layer Shell，缺少该协议时回退到 XWayland。请安装提供 `fc-match` 的 Fontconfig、中文字体和图形驱动。niri 用户建议使用原生 Wayland，强制通过 xwayland-satellite 可能导致浮窗被平铺。

MOHP prefers Wayland Layer Shell and falls back to XWayland. Install Fontconfig with `fc-match`, a Chinese font and graphics drivers. On niri, use native Wayland to avoid having xwayland-satellite tile the card.

### Windows

在 Developer PowerShell 中构建。请安装 MSVC C++ 工具和 Windows SDK，确保发布构建可找到着色器编译器 `fxc.exe`。

Build in Developer PowerShell with the MSVC C++ tools and Windows SDK installed. Release builds need the `fxc.exe` shader compiler.

```powershell
cargo build --release --locked
.\target\release\mohp.exe --demo
```

### macOS

macOS 仅支持 Apple 芯片（ARM64）。请在安装了 Xcode 的 Mac 上使用原生 ARM64 终端运行[打包脚本](../packaging/macos/build.sh)，构建菜单栏应用、生成图标并进行本地临时签名。

macOS requires Apple silicon. Use a native ARM64 terminal on a Mac with Xcode installed. The [packaging script](../packaging/macos/build.sh) creates the menu bar app, generates its icon and applies an ad hoc signature.

```sh
bash packaging/macos/build.sh
open target/release/MOHP.app --args --demo
```

## 验证 · Checks

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

[协议测试](../src/maimemo/protocol.rs)使用固定的 Protobuf 样本。[会话测试](../src/maimemo/client/tests.rs)使用本地 HTTP 和 WebSocket 服务，覆盖会话复用、心跳、跨设备进度变更、评分确认及断线恢复。

[Protocol tests](../src/maimemo/protocol.rs) use fixed Protobuf fixtures. [Session tests](../src/maimemo/client/tests.rs) use local HTTP and WebSocket servers to exercise connection reuse, heartbeats, progress changes, submission acknowledgments and reconnection.

### Guix

<details>
<summary>构建并运行 Linux 桌面测试 · Build and run the Linux desktop tests</summary>

[桌面测试](../tests/desktop.py)在独立的 Xvfb、niri 和 D-Bus 会话中运行，使用临时配置和软件渲染。以下命令适用于 x86_64。追加 `--capture target/screenshots` 可导出截图。

The [desktop tests](../tests/desktop.py) run in isolated Xvfb, niri and D-Bus sessions with a temporary configuration and software rendering. These commands target x86_64. Append `--capture target/screenshots` to the Python command to export screenshots.

```sh
guix shell -m manifest.scm -- cargo build --release --locked
guix shell -m tests/desktop.scm -- sh -ec '
  export LD_LIBRARY_PATH="$GUIX_ENVIRONMENT/lib"
  export VK_DRIVER_FILES="$GUIX_ENVIRONMENT/share/vulkan/icd.d/lvp_icd.x86_64.json"
  python3 tests/desktop.py target/release/mohp
'
```

</details>

## 调试 · Debugging

在终端中设置 `RUST_LOG=mohp=debug` 可以查看浮窗计时与会话事件。提交 Issue 前请移除账号信息、SID 和配置文件内容。

Set `RUST_LOG=mohp=debug` to inspect reminder timing and session events. Remove account details, your SID and configuration file contents before posting logs.

```sh
RUST_LOG=mohp=debug cargo run --locked -- --demo
```

```powershell
$env:RUST_LOG = "mohp=debug"
cargo run --locked -- --demo
```
