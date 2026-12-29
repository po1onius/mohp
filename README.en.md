<p align="center">
  <img src="mohp.png" width="88" height="88" alt="MOHP">
</p>

<h1 align="center">MOHP</h1>

<p align="center">
  <strong>Review your daily MaiMemo words in a corner of your desktop.</strong><br>
  An unofficial MaiMemo client that lives in your system tray or menu bar
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust 1.100+" src="https://img.shields.io/badge/Rust-1.100%2B-B7472A?style=flat-square&amp;logo=rust&amp;logoColor=white"></a>
  <a href="https://github.com/zed-industries/gpui"><img alt="GPUI 0.3.0" src="https://img.shields.io/badge/GPUI-0.3.0-0B7769?style=flat-square"></a>
  <img alt="macOS, Windows, Linux" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-416278?style=flat-square">
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="https://github.com/po1onius/mohp/releases">Download</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#settings">Settings</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="https://github.com/po1onius/mohp/issues">Report an issue</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/word-dark.png">
    <img src="docs/word.png" width="288" alt="A card showing serendipity, its pronunciation and daily progress">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/answer-dark.png">
    <img src="docs/answer.png" width="288" alt="The Chinese definition with the left third highlighted in green">
  </picture>
</p>

MOHP periodically shows an English word and its pronunciation in the lower-right corner without taking keyboard focus. **Click once to reveal the Chinese definition, then click again to rate your recall.** The card closes immediately and MOHP submits your rating in the background. MaiMemo chooses the next word and schedules future reviews.

| Left third | Middle third | Right third |
| :---: | :---: | :---: |
| 🟢 Knew it · 认识 | 🟡 Unsure · 模糊 | 🔴 Forgot · 忘记 |

Once the definition is visible, the area under your pointer lights up. Click **×** or let the card disappear to skip rating it. If your progress hasn't changed, the same word returns with its definition hidden.

## Quick start

### 1. Download and launch

Choose a package from [GitHub Releases](https://github.com/po1onius/mohp/releases). The macOS build requires Apple silicon. Pick `x86_64` for 64-bit Intel or AMD processors on Windows or Linux, or `aarch64` for ARM64.

| Platform | Filename suffix | How to start |
| --- | --- | --- |
| macOS (Apple silicon) | `macos-aarch64.zip` | Unzip and open the `.app`. The bundle has an ad hoc signature and has not been notarized by Apple. |
| Windows | `windows-x86_64.zip` | Unzip and run the `.exe`. |
| Linux | `linux-x86_64.tar.gz` or `linux-aarch64.tar.gz` | Extract and run the executable. Install a Chinese font and use Wayland Layer Shell or XWayland. |

On first launch, click **预览浮窗** (Preview) in Settings to try the app offline without an account. Each release includes a `SHA256SUMS` file for verifying downloads.

<details>
<summary>Build and install with Cargo</summary>

Install Git, [Rust 1.100 or later](https://rustup.rs/) and the build tools for your platform. Cargo builds MOHP directly from GitHub. You can run it without installing the MaiMemo CLI.

| Platform | Requirements |
| --- | --- |
| [macOS](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/macos.md) | Install Xcode. To build a standalone `.app`, see [macOS packaging](docs/development.md#macos). |
| [Windows](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/windows.md) | Install the MSVC C++ build tools and Windows SDK. Run the commands in Developer PowerShell. |
| [Linux](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md) | Install GPUI's system dependencies and a Chinese font. Your desktop needs Wayland Layer Shell or XWayland. |

```sh
cargo install --locked --git https://github.com/po1onius/mohp.git mohp
mohp --demo
```

The demo uses a sample word, runs without an account and leaves your settings and learning history untouched. Choose **退出** (Quit) from the tray or menu bar to end the demo.

</details>

### 2. Connect your MaiMemo account

Open **设置** (Settings) from the tray or menu bar. If you installed with Cargo, you can also run `mohp --settings`. The interface is in Simplified Chinese.

1. In the MaiMemo mobile app, enable automatic sync under **我的 → 学习数据同步 → 学习数据自动同步**. Wait for the sync to finish.
2. Click **浏览器登录** (Sign in via browser). Copy the Session ID (SID) from MaiMemo's sign-in page, then click **粘贴** (Paste) in MOHP.
3. Click **测试连接** (Test connection). Once MOHP can read today's plan, click **保存设置** (Save settings).

> [!IMPORTANT]
> Rating a live card updates your MaiMemo learning history. Use **预览浮窗** (Preview) in Settings to practice without submitting ratings.

Use the tray menu to check progress, show a card immediately, or pause and resume reminders. Reminders pause while Settings is open and stop when you finish your daily plan. Check in separately in the MaiMemo app.

## Settings

| Setting | Default | Behavior |
| --- | --- | --- |
| Interval · 弹出间隔 | 120 s | Starts when a card closes. The next card waits for any pending submission to finish. |
| Auto-hide · 自动隐藏 | 10 s | Starts when a card appears. Hover to stop the countdown. Moving away restarts it. |
| Dark mode · 深色模式 | Off | Changes the theme of both the settings window and the cards. |
| Transparency · 浮窗透明度 | 0% | Adjust cards from fully opaque to 90% transparent. Use the arrow keys for fine adjustments. |
| Title · 自定义标题 | MOHP | Takes up at most half the card width. Long titles appear with an ellipsis. Clear the field to hide the title. |

<details>
<summary>View settings in light and dark mode</summary>

<p align="center">
  <img src="docs/settings.png" width="45%" alt="Settings in light mode">
  <img src="docs/settings-dark.png" width="45%" alt="Settings in dark mode">
</p>

With a preview open, you can see title, transparency and theme changes as you make them. Use **保存设置** to save or **取消** to discard changes.

</details>

## Sync and privacy

- **Learning progress.** MOHP keeps the current word in memory and reuses the connection between cards. When MaiMemo reports a change from another device, MOHP closes the outdated card and syncs again. It never automatically resends a rating if the outcome is uncertain.
- **Credentials.** MOHP stores your SID locally and uses it to authenticate with MaiMemo. Windows protects it with the current user's DPAPI key. macOS and Linux store it in plain text in a file with mode `0600`. To remove it, click **×** in the SID field and save.

<details>
<summary>Find the configuration file</summary>

| Platform | Default path |
| --- | --- |
| macOS | `~/Library/Application Support/app.mohp.mohp/settings.toml` |
| Windows | `%APPDATA%\mohp\mohp\config\settings.toml` |
| Linux | `~/.config/mohp/settings.toml` or `$XDG_CONFIG_HOME/mohp/settings.toml` if set |

Keep your SID, sign-in page and settings file out of public issues, logs and screenshots.

</details>

## FAQ

<details>
<summary>Why does MOHP say my account lacks study access?</summary>

Enable automatic sync in the mobile app, send it to the background and let it sync. Try [MaiMemo Web Study](https://www.maimemo.com/home/web_study) with the same account. The [official CLI prerequisites](https://app.unpkg.com/@maimemo/memo-cli@1.2.1/files/README.md) also require that the account have no outstanding balance. Once access is restored, test the connection and save. Web Study requires an SID. An Open API token cannot replace it.

</details>

<details>
<summary>How do I open settings or quit if the tray icon is missing?</summary>

Launch the app again to open Settings in the running instance. Click **退出程序** at the bottom left to quit. On Linux, the tray requires a panel or extension that supports StatusNotifierItem.

</details>

<details>
<summary>Which monitor shows the card?</summary>

Windows uses the foreground window's monitor. macOS uses the monitor under the pointer. On Linux, MOHP prefers Wayland Layer Shell. It uses the focused output on niri and lets other compositors choose the output. The XWayland fallback prefers the focused window's monitor. Native X11 is outside the test matrix.

</details>

## Contributing

[Open an issue](https://github.com/po1onius/mohp/issues) to report a bug or suggest a feature. Include your OS, desktop environment, steps to reproduce and a redacted error message. See the [development guide](docs/development.md) for builds, packaging and tests.

MOHP uses [Rust](https://www.rust-lang.org/) and [GPUI](https://github.com/zed-industries/gpui). Its WebStudy integration follows the [official MaiMemo CLI 1.2.1](https://app.unpkg.com/@maimemo/memo-cli@1.2.1/files/README.md). Changes to the service may affect compatibility.
