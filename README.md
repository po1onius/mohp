# MOHP · 单词浮窗

用 Rust 和 GPUI 实现的非官方墨墨背单词桌面客户端。程序常驻系统托盘或菜单栏，每次从墨墨学习服务获取当前词。今日计划、词序、反馈和后续复习都由墨墨管理。程序不读取、修改或打包 `momo.db`，不建立本地词库或学习队列。

![单词卡片](docs/word.png) ![显示释义后的卡片](docs/answer.png)

## 使用

1. 在墨墨 App 的「我的 → 学习数据同步」中打开「学习数据自动同步」，等待数据同步完成。账号需要能使用[墨墨网页版学习](https://memodocs.maimemo.com/docs/memo-web_study)。
2. 首次启动会打开设置。选择「浏览器登录」，在[墨墨提供的 CLI 登录页](https://tc-apis.maimemo.com/study/api/v1/users/auth/cli)完成登录，复制 Session ID，回到设置页点击「粘贴」。不要把 SID 发给其他人。
3. 点击「测试连接」。程序先核对登录和学习权限，再连接学习服务读取今日学习状态。测试结束即断开，不提交反馈。在「提醒与外观」中设置提醒时间、深色模式、浮窗透明度和自定义标题，点击「保存设置」。
4. 第一次点击浮窗（右上角 × 除外）展开释义。此时整个浮窗纵向等分为三栏，鼠标所在栏会填色。点击左栏（绿色）表示「认识」，中栏（黄色）表示「模糊」，右栏（红色）表示「忘记」。点击后卡片立即关闭，后台向墨墨提交一次反馈。正式反馈会影响账号学习记录。
5. 在托盘菜单查看进度、立即显示、暂停或恢复、打开设置、退出。再次启动程序也会请求打开已有实例的设置。点击 SID 右侧的 × 并保存即可清除本机登录信息。

![设置窗口](docs/settings.png) ![深色模式设置窗口](docs/settings-dark.png)

| 设置 | 默认值 | 说明 |
| --- | ---: | --- |
| 深色模式 | 关闭 | 设置页和单词浮窗同步切换配色。可点击开关，或用 Tab 选中后按空格切换。取消会放弃本次修改 |
| 弹出间隔 | 120 秒 | 从上次关闭浮窗开始计时。反馈提交期间即使间隔已到，也会等待提交结束后再显示 |
| 自动隐藏 | 10 秒 | 显示后鼠标未进入，或鼠标离开浮窗，均从零计时。移入时取消倒计时 |
| 浮窗透明度 | 0% | 0% 完全不透明，最高 90%。点击滑条或拖动滑块调节。选中滑条后，方向键每次调整 1 个百分点，Home 和 End 分别移到两端。设置页保持不透明 |
| 自定义标题 | MOHP | 标题显示在浮窗左上角，最多占浮窗宽度的一半，进度条填满剩余空间。超长标题以省略号收尾，保存时保留完整文字。留空可隐藏标题 |

鼠标停留期间卡片保持显示。超时、点击 × 和暂停都不会评分，即使看过释义也一样。超时或点击 × 后，若会话仍有效且进度未变，下次会重显当前词并隐藏释义。应用只统计卡片实际显示期间的回忆和学习时长。

新登录后和已有登录的程序启动时会尝试直接取词。打开设置期间暂停自动弹出。当天完成后停止自动提醒，不自动签到。跨本地日期后重新取词。若当日增加了学习量，可在托盘选择「立即显示」。

## 预览和启动

- `mohp` 启动常驻客户端。
- `mohp --settings` 直接打开设置。
- `mohp --demo` 使用固定示例词离线演示，间隔默认为 8 秒，自动隐藏默认为 10 秒。演示进程不读取或保存正式账号配置，不向墨墨提交反馈。
- 设置页的「预览浮窗」使用示例词，按当前的自动隐藏时间和外观设置显示。预览期间修改标题、切换深色模式或拖动透明度滑块可实时查看效果。预览无需保存设置，也不会提交学习记录。

![深色单词卡片](docs/word-dark.png) ![深色模式中展开释义并悬停左栏](docs/answer-dark.png)

## 运行发布版

本工作区的 Guix 版本位于 `target/release/mohp`。在项目目录运行 `./target/release/mohp --settings` 即可配置登录。可在不启动正式客户端的情况下用 `./target/release/mohp --demo` 预览。

普通 Linux x86_64 版在 Debian 12 上构建，解压后运行 `./mohp`。需要系统提供 libxkbcommon、libxkbcommon-x11、libxcb、Fontconfig、可用的图形驱动和中文字体。Windows x64 版解压后运行 `mohp.exe`。macOS 的本机打包脚本见下文。

## 构建

项目使用 Rust 1.100 及以上版本和 GPUI 0.3.0。请保留 Cargo.lock。程序不需要 Node.js 或单独安装墨墨 CLI。

### Guix

当前开发环境的 Guix 频道提供 `rust-toolchain`，已在 Rust 1.100.1 下验证。系统需要可用的图形驱动、英文字体和中文字体。

```sh
guix shell -m manifest.scm -- cargo build --release --locked
./target/release/mohp --demo
./target/release/mohp
```

如果已有 Rust 工具链，可在安装 [GPUI 的 Linux 依赖](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/linux.md)后直接运行 `cargo build --release --locked`。Linux 需要 Fontconfig 的 `fc-match` 以补充加载系统字体，尤其是非标准字体目录中的字体。

### Windows

使用带有 C++ 工具和 Windows SDK 的 Visual Studio Build Tools。在[配置好的开发环境](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/windows.md)中运行以下命令。发布构建用 Windows SDK 的 `fxc.exe` 编译着色器。

```powershell
cargo build --release --locked
.\target\release\mohp.exe --demo
```

### macOS

准备 Rust 和 [Xcode 工具链](https://github.com/zed-industries/gpui/blob/main/docs/src/platforms/macos.md)。启用 GPUI 的字体渲染和运行时 Metal 着色器编译。以下脚本会生成适合在本机运行的菜单栏应用并进行本地临时签名。

```sh
bash packaging/macos/build.sh
open target/release/MOHP.app
```

## 桌面行为

- Linux 优先使用 Wayland Layer Shell，贴在右下角，不请求键盘焦点。niri 通过 IPC 获取活动屏幕。其他合成器负责选择输出。
- 无 Layer Shell 时使用 XWayland，优先选择焦点窗口所在屏幕，其次参考鼠标位置。没有可用的 Layer Shell 或 XWayland 时会报告错误。原生 X11 不在测试目标内。niri 上应使用原生 Wayland，强制通过 xwayland-satellite 可能被平铺。
- Linux 托盘使用 StatusNotifierItem，需要支持该协议的面板。缺少托盘入口时，可再次启动程序打开设置，点击「退出程序」退出。
- Windows 按前台窗口所在屏幕定位，macOS 按鼠标所在屏幕定位。浮窗避开系统工作区边缘，设置窗口可以正常获得键盘焦点。

## 同步与隐私

程序参考 [@maimemo/memo-cli 1.2.1](https://www.npmjs.com/package/@maimemo/memo-cli/v/1.2.1) 所用的 WebStudy 协议，以 SID 登录，用 WebSocket 和 Protobuf 获取当前词并提交英中学习反馈。该协议没有公开的稳定性承诺。墨墨开放 API Token 不能用于这里的学习提交。

正式学习时，后台在两次浮窗之间复用同一条 WebSocket 连接，响应心跳并监听进度变化。内存中只保留墨墨安排的当前词。评分确认后优先使用回执中的下一词，缺失时在原连接补取。收到其他设备的进度变更通知后会丢弃旧词、关闭失效的卡片并重新同步。若通知在提交过程中到达，会等待提交回执再同步。

连接长时间无消息时会主动探测。等待或展示期间意外断线会清除缓存并尝试后台重连，若仍失败则在下次提醒时重新取词。提交结果不明确时不会自动重发评分。暂停、打开设置、切换账号、跨日、完成今日学习或退出时会释放学习连接，正在提交的反馈会先等待结果。设置页的连接测试独立使用短连接，预览始终离线。

墨墨返回的音标或释义缺失时会显示提示。可在托盘查看异常状态。登录失效时请在设置页更新 SID。

如果提示「墨墨未授予学习权限」，说明预检返回了 `data.is_privileged=false` 或学习服务拒绝访问。请更新墨墨 App，打开「学习数据自动同步」，将 App 切到后台等一次同步完成。再用同一账号确认[网页版](https://www.maimemo.com/home/web_study)能否进入学习，并按 [CLI 使用前提](https://www.npmjs.com/package/@maimemo/memo-cli)检查是否处于欠款模式。权限恢复后可以在托盘选「立即显示」重试。若已打开设置，可先测试，再保存。

| 系统 | 设置文件 | SID 保护 |
| --- | --- | --- |
| Linux | `$XDG_CONFIG_HOME/mohp/settings.toml`，默认 `~/.config/mohp/settings.toml` | 文件权限 0600，SID 明文 |
| macOS | `~/Library/Application Support/app.mohp.mohp/settings.toml` | 文件权限 0600，SID 明文 |
| Windows | `%APPDATA%\mohp\mohp\config\settings.toml` | 当前用户的 Windows DPAPI 加密 |

设置使用临时文件原子替换。配置目录中的 `mohp.lock` 用于防止重复启动。请勿共享配置文件或登录页截图。需要排查问题时可从终端设置 `RUST_LOG=mohp=debug`，应用日志不输出 SID 和 WebSocket 原始报文。

## 验证

```sh
guix shell -m manifest.scm -- cargo fmt --all -- --check
guix shell -m manifest.scm -- cargo clippy --locked --all-targets -- -D warnings
guix shell -m manifest.scm -- cargo test --locked --all-targets
```

协议测试使用 CLI 编码器生成的固定样本，网络测试使用本地 HTTP 和 WebSocket 服务。两者均不访问真实墨墨账号。

在 Guix x86_64 上，以下命令在隔离的 Xvfb、niri 和 D-Bus 会话内验证 Linux 发布版。测试使用独立配置目录和软件图形驱动，可加 `--capture 目录` 导出界面截图。

```sh
guix shell -m tests/desktop.scm -- sh -c '
  export LD_LIBRARY_PATH="$GUIX_ENVIRONMENT/lib"
  export VK_DRIVER_FILES="$GUIX_ENVIRONMENT/share/vulkan/icd.d/lvp_icd.x86_64.json"
  python3 tests/desktop.py target/release/mohp
'
```
