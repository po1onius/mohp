<p align="center">
  <img src="mohp.png" width="88" height="88" alt="MOHP">
</p>

<h1 align="center">MOHP</h1>

<p align="center">
  <strong>在桌面一角，跟着墨墨的今日计划背单词。</strong><br>
  常驻系统托盘或菜单栏的非官方墨墨背单词客户端
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust 1.100+" src="https://img.shields.io/badge/Rust-1.100%2B-B7472A?style=flat-square&amp;logo=rust&amp;logoColor=white"></a>
  <a href="https://github.com/zed-industries/gpui"><img alt="GPUI 0.3.0" src="https://img.shields.io/badge/GPUI-0.3.0-0B7769?style=flat-square"></a>
  <img alt="macOS、Windows、Linux" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-416278?style=flat-square">
</p>

<p align="center">
  <a href="README.en.md">English</a> ·
  <a href="https://github.com/po1onius/mohp/releases">下载</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#个性化">个性化</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="https://github.com/po1onius/mohp/issues">反馈问题</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/word-dark.png">
    <img src="docs/word.png" width="288" alt="浮窗显示单词 serendipity、音标和今日进度">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/answer-dark.png">
    <img src="docs/answer.png" width="288" alt="展开中文释义后，鼠标所在的左栏高亮为绿色">
  </picture>
</p>

MOHP 定时在屏幕右下角显示一个单词和音标，不抢键盘焦点。**点一下看释义，再点一下评分。** 评分后浮窗立即关闭，MOHP 在后台提交反馈。墨墨决定下一词和复习时间，无需导入词库。

| 点击左侧 ⅓ | 点击中间 ⅓ | 点击右侧 ⅓ |
| :---: | :---: | :---: |
| 🟢 认识 | 🟡 模糊 | 🔴 忘记 |

展开释义后，鼠标所在区域会整栏高亮。忙时可以点 **×** 或让浮窗自动消失，两种操作都不会评分。若学习进度未变，下次仍显示这个词，释义会重新隐藏。

## 快速开始

### 1. 下载并启动

在 [GitHub Releases](https://github.com/po1onius/mohp/releases) 选择与系统和处理器匹配的压缩包。文件名中的 `x86_64` 对应 Intel 或 AMD 64 位处理器，`aarch64` 对应 ARM64（包括 Apple 芯片）。

| 平台 | 压缩包后缀 | 启动方式 |
| --- | --- | --- |
| macOS | `macos-aarch64.zip` 或 `macos-x86_64.zip` | 解压后打开 `.app`。应用仅做了临时签名，未经 Apple 公证。 |
| Windows | `windows-x86_64.zip` | 解压后运行 `.exe`。 |
| Linux | `linux-x86_64.tar.gz` 或 `linux-aarch64.tar.gz` | 解压后运行可执行文件。需要中文字体及 Wayland Layer Shell 或 XWayland。 |

首次启动会打开设置。点击「预览浮窗」即可离线试用，无需登录。各平台的压缩包可用同一发布页的 `SHA256SUMS` 校验。

<details>
<summary>使用 Cargo 从源码安装</summary>

准备 Git、[Rust 1.100 或更高版本](https://rustup.rs/) 和对应平台的构建环境。下方命令直接从 GitHub 编译安装，无需单独安装墨墨 CLI。

| 平台 | 准备工作 |
| --- | --- |
| [macOS](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/macos.md) | 安装 Xcode。需要 `.app` 时可使用[打包脚本](docs/development.md#macos)。 |
| [Windows](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/windows.md) | 安装 MSVC C++ 构建工具和 Windows SDK，在 Developer PowerShell 中运行命令。 |
| [Linux](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md) | 安装 GPUI 的系统依赖和中文字体。桌面需要支持 Wayland Layer Shell 或 XWayland。 |

```sh
cargo install --locked --git https://github.com/po1onius/mohp.git mohp
mohp --demo
```

演示模式使用固定示例词，无需登录，不读写正式配置，也不会提交学习记录。从托盘或菜单栏选择「退出」即可结束演示。

</details>

### 2. 连接墨墨账号

从托盘或菜单栏打开「设置」。使用 Cargo 安装时也可以运行 `mohp --settings`。

1. 在墨墨 App 的「我的 → 学习数据同步」中开启「学习数据自动同步」，等待同步完成。
2. 点击「浏览器登录」，在墨墨登录页复制 Session ID（SID），回到设置页点击「粘贴」。
3. 点击「测试连接」。确认能读取今日计划后，点击「保存设置」开始学习。

> [!IMPORTANT]
> 正式模式下，点击评分区域会更新墨墨账号的学习记录。想先熟悉操作，可以随时在设置中点击「预览浮窗」。

从托盘菜单可以查看进度、立即显示单词、暂停或恢复提醒。打开设置时自动提醒会暂停。完成今日计划后，提醒会停止，签到仍需在墨墨 App 内完成。

## 个性化

| 设置 | 默认值 | 行为 |
| --- | --- | --- |
| 弹出间隔 | 120 秒 | 从上次浮窗关闭开始计时。上一条评分处理完毕后才会显示下一词。 |
| 自动隐藏 | 10 秒 | 浮窗出现后开始倒计时，鼠标移入时停止，移出后重新计时。 |
| 深色模式 | 关闭 | 同时切换设置页和浮窗的配色。 |
| 浮窗透明度 | 0% | 从完全不透明到 90% 透明，可用方向键微调。 |
| 自定义标题 | MOHP | 最多占浮窗宽度的一半，超出部分显示省略号。留空可隐藏标题。 |

<details>
<summary>查看浅色和深色设置界面</summary>

<p align="center">
  <img src="docs/settings.png" width="45%" alt="浅色设置界面">
  <img src="docs/settings-dark.png" width="45%" alt="深色设置界面">
</p>

打开「预览浮窗」后，修改标题、透明度或深色模式可以实时看到效果。点击「保存设置」保留修改，点击「取消」放弃修改。

</details>

## 同步与隐私

- **学习进度**由墨墨管理。MOHP 复用学习连接，只在内存中保留当前词。收到其他设备的进度变更通知后，会关闭过期卡片并重新同步。若无法确认评分是否成功，程序不会自动重发。
- **登录凭据**保存在本机，连接墨墨时用于身份验证。Windows 使用当前用户的 DPAPI 加密，macOS 和 Linux 以明文存储，文件权限为 `0600`。点击 SID 输入框右侧的 **×** 并保存即可清除本机凭据。

<details>
<summary>查看配置文件位置</summary>

| 系统 | 默认路径 |
| --- | --- |
| macOS | `~/Library/Application Support/app.mohp.mohp/settings.toml` |
| Windows | `%APPDATA%\mohp\mohp\config\settings.toml` |
| Linux | `~/.config/mohp/settings.toml`，设置了 `XDG_CONFIG_HOME` 时使用该目录下的 `mohp/settings.toml` |

请勿在 Issue、日志或截图中公开 SID、登录页面或配置文件内容。

</details>

## 常见问题

<details>
<summary>为什么提示「墨墨未授予学习权限」？</summary>

先在 App 中开启自动同步，将 App 切到后台，等待同步完成。再用同一账号尝试[墨墨网页版学习](https://www.maimemo.com/home/web_study)，并按[官方 CLI 的使用前提](https://app.unpkg.com/@maimemo/memo-cli@1.2.1/files/README.md)确认账号未处于欠款模式。权限恢复后重新测试连接并保存。学习登录需要 SID，开放 API Token 无法替代。

</details>

<details>
<summary>看不到托盘图标，怎么打开设置或退出？</summary>

再次启动应用会打开已有实例的设置页，左下角可选择「退出程序」。Linux 桌面需要支持 StatusNotifierItem 的面板或扩展才能显示托盘图标。

</details>

<details>
<summary>多显示器下，浮窗会出现在哪块屏幕？</summary>

Windows 使用前台窗口所在屏幕，macOS 使用鼠标所在屏幕。Linux 优先使用 Wayland Layer Shell，niri 使用活动屏幕，其他合成器自行选择输出。回退到 XWayland 时优先使用焦点窗口所在屏幕。原生 X11 未纳入测试范围。

</details>

## 参与贡献

欢迎通过 [Issues](https://github.com/po1onius/mohp/issues) 反馈问题或提出建议。报告问题时请附上操作系统、桌面环境、复现步骤和脱敏后的错误信息。开发、打包和测试命令见[开发指南](docs/development.md)。

MOHP 基于 [Rust](https://www.rust-lang.org/) 和 [GPUI](https://github.com/zed-industries/gpui) 构建，学习服务接入参考了[墨墨官方 CLI 1.2.1](https://app.unpkg.com/@maimemo/memo-cli@1.2.1/files/README.md)。WebStudy 协议可能随服务端更新而变化。
