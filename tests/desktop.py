import argparse
import contextlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


@contextlib.contextmanager
def process(args, env, log):
    with subprocess.Popen(args, stdout=subprocess.PIPE, stderr=log, env=env, text=True) as child:
        try:
            yield child
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(3)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
            if isinstance(args[0], Path) and child.stdout and not child.stdout.closed:
                print(child.stdout.read()[-2000:])


def wait_for(test, message, seconds=6):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = test()
        if value:
            return value
        time.sleep(0.05)
    raise AssertionError(message)


def run(args, env):
    return subprocess.check_output(args, text=True, env=env, timeout=6)


def smoke(root, binary, capture):
    env = os.environ.copy()
    for name in ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "XAUTHORITY", "NIRI_SOCKET", "DBUS_SESSION_BUS_ADDRESS"]:
        env.pop(name, None)
    env.update(XDG_RUNTIME_DIR=str(root), XDG_CONFIG_HOME=str(root / "config"),
               XDG_CACHE_HOME=str(root / "cache"), RUST_LOG="mohp=debug", NO_COLOR="1",
               LIBGL_ALWAYS_SOFTWARE="1")
    niri_config = root / "niri.kdl"
    niri_config.write_text("layout { gaps 16; }\nanimations { off; }\nhotkey-overlay { skip-at-startup; }\nxwayland-satellite { off; }\n")
    settings = root / "config/mohp/settings.toml"
    settings.parent.mkdir(parents=True)
    with contextlib.ExitStack() as stack:
        log = stack.enter_context((root / "session.log").open("w"))

        def launch(*args):
            return stack.enter_context(process(args, env, log))

        display = launch("Xvfb", "-displayfd", "1", "-screen", "0", "1120x830x24", "-nolisten", "tcp")
        number = display.stdout.readline().strip()
        assert number.isdecimal(), "测试显示器启动失败"
        env["DISPLAY"] = ":" + number
        daemon = launch("dbus-daemon", "--session", "--nofork", "--print-address=1")
        address = daemon.stdout.readline().strip()
        assert address.startswith("unix:"), "测试总线启动失败"
        env["DBUS_SESSION_BUS_ADDRESS"] = address
        launch("niri", "-c", niri_config)
        socket = wait_for(lambda: next(root.glob("niri.*.sock"), None), "未找到 niri 测试会话")
        env["NIRI_SOCKET"] = str(socket)
        env["WAYLAND_DISPLAY"] = next(p.name for p in root.glob("wayland-*") if p.is_socket())
        env["XDG_SESSION_TYPE"] = "wayland"
        env["XDG_CURRENT_DESKTOP"] = "niri"

        def xdo(*args):
            assert display.poll() is None
            return run(["xdotool", *map(str, args)], env)

        def msg(name):
            return json.loads(run(["niri", "msg", "--json", name], env))

        def card():
            return next((layer for layer in msg("layers") if layer["namespace"] == "mohp"), None)

        def editor():
            return next((w for w in msg("windows") if w["app_id"] == "mohp.settings"), None)

        def click(x, y):
            xdo("mousemove", x, y)
            time.sleep(0.12)
            xdo("click", 1)

        def tray(app, item):
            service = f"org.kde.StatusNotifierItem-{app.pid}-1"
            run(["busctl", "--user", "call", service, "/MenuBar", "com.canonical.dbusmenu",
                 "Event", "isvu", str(item), "clicked", "i", "0", "0"], env)

        def screenshot(name, rect):
            if capture:
                capture.mkdir(parents=True, exist_ok=True)
                time.sleep(0.2)
                run(["grim", "-g", rect, capture / (name + ".png")], env)

        card_width, card_height = 288, 202
        card_left = 1000 - 22 - card_width
        card_top = 750 - 22 - card_height
        card_bounds = f"{card_left},{card_top} {card_width}x{card_height}"

        def card_point(horizontal, vertical):
            return card_left + round(card_width * horizontal), card_top + round(card_height * vertical)

        close_button = card_point(0.91, 0.10)
        left_margin = card_point(0.035, 0.35)
        word_center = card_point(0.5, 0.25)
        right_body = card_point(0.89, 0.52)
        sample_point = (card_width * 5 // 6, card_height * 3 // 4)

        def card_pixels():
            ppm = subprocess.check_output(
                ["grim", "-t", "ppm", "-g", card_bounds, "-"], env=env, timeout=3
            )
            pixels = ppm.split(b"\n", 3)[-1]
            assert len(pixels) == card_width * card_height * 3
            return pixels

        def sample(pixels, x, y):
            start = (card_width * y + x) * 3
            return pixels[start:start + 3]

        def check_card_size():
            width, height = card_width + 8, card_height + 8
            bounds = f"{card_left - 4},{card_top - 4} {width}x{height}"
            ppm = subprocess.check_output(["grim", "-t", "ppm", "-g", bounds, "-"], env=env, timeout=3)
            pixels = ppm.split(b"\n", 3)[-1]

            def occupied(x, y):
                start = (width * y + x) * 3
                return pixels[start:start + 3] != pixels[:3]

            columns = [x for x in range(width) if occupied(x, height // 2)]
            rows = [y for y in range(height) if occupied(width // 2, y)]
            assert columns == list(range(4, width - 4)), "浮窗宽度或右边距错误"
            assert rows == list(range(4, height - 4)), "浮窗高度或下边距错误"

        def highlights():
            pixels = card_pixels()
            result = []
            for y in (6, card_height * 3 // 4):
                line = []
                for x in (card_width // 6, card_width // 2, card_width * 5 // 6):
                    r, g, b = sample(pixels, x, y)
                    if min(r, g, b) > 248:
                        line.append("白")
                    elif max(r, g, b) < 48:
                        line.append("暗")
                    elif g > r + 10 and b > r:
                        line.append("绿")
                    elif r > b + 18 and g > b + 10:
                        line.append("黄")
                    elif r > g + 12 and r > b + 12:
                        line.append("红")
                    else:
                        line.append("?")
                result.append("".join(line))
            return result

        def expect_hover(colors):
            wait_for(lambda: highlights() == [colors, colors], f"浮窗上下两端应同时显示 {colors}", 1)

        def progress_left():
            pixels = card_pixels()
            x = card_width * 2 // 3
            while x > 0 and min(sample(pixels, x, 21)) < 246:
                x -= 1
            return x + 1

        def expect_transparency(background, percent, fill=(255, 255, 255)):
            assert max(background) < 200, "测试背景太亮，无法区分透明浮窗"
            expected = [(a * percent + b * (100 - percent)) / 100 for a, b in zip(background, fill)]

            def matches():
                actual = sample(card_pixels(), *sample_point)
                return all(abs(a - b) < 5 for a, b in zip(actual, expected))

            wait_for(matches, f"浮窗应按 {percent}% 透明度混合，预期 {expected}", 1.5)

        nested = xdo("search", "--sync", "--name", "^niri$").splitlines()[0]
        xdo("windowsize", nested, 1000, 750, "windowfocus", nested, "mousemove", 80, 100)
        wait_for(lambda: msg("focused-output")["logical"]["width"] == 1000, "测试屏幕大小错误")
        application = launch(binary, "--settings")
        wait_for(editor, "设置窗口未打开")
        time.sleep(0.35)
        layout = editor()["layout"]
        left, top = layout["tile_pos_in_workspace_view"] or (16, 16)
        width, height = layout["window_size"]
        x, y = int(left + width / 2), int(top + height / 2)
        preview = (x + min(260, width // 2) - 66, y - 256)
        dark_switch = (x + 190, y - 70)
        dark_surface = (24, 33, 37)
        title_field = (x + 48, y + 141)
        long_title = "早安，今天也要坚持学习新单词，慢慢进步"

        def expect_settings_surface(color):
            def matches():
                pixels = subprocess.check_output(
                    ["grim", "-t", "ppm", "-g", f"{x-180},{y+202} 1x1", "-"], env=env, timeout=3
                )
                return all(abs(a - b) < 4 for a, b in zip(pixels[-3:], color))
            wait_for(matches, f"设置页的背景颜色应为 {color}", 1.5)

        screenshot("settings", f"{x-231},{y-296} 462x593")
        background = sample(card_pixels(), *sample_point)

        click(*preview)
        wait_for(card, "外观预览未打开")
        expect_hover("白白白")
        check_card_size()
        default_left = progress_left()
        click(*title_field)
        xdo("key", "--delay", 60, "ctrl+a", "BackSpace")
        empty_left = wait_for(lambda: (left := progress_left()) < default_left and left,
                              "清空标题后进度条没有向左扩展")
        screenshot("empty-title", card_bounds)
        xdo("key", "--delay", 60, "a", "b", "space", "c")
        wait_for(lambda: empty_left < progress_left() < default_left, "短标题没有实时更新")
        screenshot("short-title", card_bounds)
        launch("wl-copy", "--foreground", long_title)
        time.sleep(0.25)
        xdo("key", "--delay", 60, "ctrl+a", "ctrl+v")
        wait_for(lambda: abs(progress_left() - empty_left - 8 - card_width // 2) <= 1,
                 "长标题应占半个窗口宽度，与进度条间距为 8 像素")
        screenshot("long-title", card_bounds)
        screenshot("title-editor", f"{x-231},{y-296} 462x593")
        xdo("key", "--delay", 50, "ctrl+a", "shift+m", "shift+o", "shift+h", "shift+p")
        click(*dark_switch)
        expect_settings_surface(dark_surface)
        expect_hover("暗暗暗")
        screenshot("settings-dark", f"{x-231},{y-296} 462x593")
        screenshot("word-dark", card_bounds)
        click(*left_margin)
        expect_hover("绿暗暗")
        screenshot("answer-dark", card_bounds)
        xdo("mousemove", *word_center)
        expect_hover("暗黄暗")
        xdo("mousemove", *right_body)
        expect_hover("暗暗红")
        xdo("key", "space")
        expect_hover("白白红")
        xdo("key", "space")
        expect_hover("暗暗红")
        click(x + 43, y + 255)
        wait_for(lambda: not editor() and not card(), "取消后应关闭设置和外观预览")
        assert not settings.exists(), "取消不能保存外观改动"
        run([binary, "--settings"], env)
        wait_for(editor, "取消后未能重新打开设置")
        expect_settings_surface((255, 255, 255))
        click(x + 100, y + 28)
        xdo("key", "--delay", 100, "ctrl+a", "2")
        click(*preview)
        layer = wait_for(card, "预览没有创建 Layer Shell 浮窗")
        assert layer["keyboard_interactivity"].lower() == "none"
        assert editor()["is_focused"], "浮窗抢走焦点"
        xdo("mousemove", *left_margin)
        expect_hover("白白白")
        screenshot("word", card_bounds)
        click(*left_margin)
        assert card(), "点击浮窗留白应展开释义并保留卡片"
        expect_hover("绿白白")
        screenshot("answer", card_bounds)
        xdo("mousemove", *word_center)
        expect_hover("白黄白")
        xdo("mousemove", *right_body)
        expect_hover("白白红")
        xdo("mousemove", *close_button)
        expect_hover("白白白")
        time.sleep(2.3)
        assert card(), "鼠标停留期间浮窗被关闭"
        xdo("mousemove", 516, 260)
        expect_hover("白白白")
        time.sleep(0.8)
        xdo("mousemove", *card_point(0.5, 0.18))
        expect_hover("白黄白")
        time.sleep(1.4)
        assert card(), "鼠标重新进入后旧计时器未取消"
        xdo("mousemove", 516, 260)
        time.sleep(1.5)
        assert card(), "鼠标移出后未重新等待完整的 t2"
        wait_for(lambda: not card(), "鼠标移出后浮窗未关闭", 1.8)

        click(*preview)
        wait_for(card, "无法预览待关闭的卡片")
        click(*close_button)
        wait_for(lambda: not card(), "关闭按钮没有关闭浮窗", 1)

        for position, target in [
            (card_point(0.5, 0.48), card_point(0.02, 0.78)),
            (card_point(0.48, 0.66), word_center),
            (card_point(0.18, 0.10), card_point(0.74, 0.10)),
        ]:
            click(*preview)
            wait_for(card, "无法重新预览")
            click(*position)
            assert card(), "展开释义不应关闭卡片"
            click(*target)
            wait_for(lambda: not card(), "点击评分区没有立即关闭浮窗", 1)
        click(*preview)
        wait_for(card, "无法预览待展开的卡片")
        click(*card_point(0.52, 0.85))
        assert card(), "首次点击评分区域不应直接评分"
        click(*close_button)
        wait_for(lambda: not card(), "展开后关闭按钮没有生效", 1)
        click(*preview)
        wait_for(card, "无法预览未作答卡片")
        wait_for(lambda: not card(), "无人操作时没有自动隐藏", 3.5)
        slider_midpoint = (x + 59, y + 89)
        click(*slider_midpoint)
        click(*preview)
        wait_for(card, "未能预览当前透明度")
        expect_transparency(background, 45)
        xdo("mousemove", *slider_midpoint)
        xdo("mousedown", 1)
        xdo("mousemove", x + 190, y + 89)
        expect_transparency(background, 90)
        xdo("mousemove", x - 90, y + 89)
        expect_transparency(background, 0)
        xdo("mousemove", x + 69, y + 48)
        expect_transparency(background, 50)
        xdo("mouseup", 1)
        xdo("mousemove", x - 90, y + 89)
        screenshot("slider", f"{x-231},{y-296} 462x593")
        assert not settings.exists(), "预览不应改变配置文件"
        click(*right_body)
        expect_transparency(background, 50, (253, 228, 226))
        screenshot("transparent", card_bounds)
        click(*close_button)
        wait_for(lambda: not card(), "透明浮窗关闭失败")
        click(*title_field)
        xdo("key", "--delay", 60, "ctrl+a", "ctrl+v", "Left", "BackSpace", "End", "x")
        click(*dark_switch)
        expect_settings_surface(dark_surface)
        click(x + 140, y + 255)
        wait_for(lambda: not editor(), "设置未关闭")
        assert application.poll() is None, "关闭设置不应退出托盘"
        run([binary, "--settings"], env)
        wait_for(editor, "重复启动未打开已有实例的设置")
        assert editor()["pid"] == application.pid
        expect_settings_surface(dark_surface)
        click(*preview)
        wait_for(card, "无法预览已保存的透明度")
        expect_transparency(background, 50, dark_surface)
        tray(application, 7)
        assert application.wait(4) == 0, "托盘退出失败"
        data = settings.read_text()
        assert "sid" not in data and "hide_secs = 2" in data and "transparency_percent = 50" in data
        assert "dark_mode = true" in data, "未保存深色模式"
        assert long_title[:-2] + long_title[-1] + "x" in data, "应完整保存经过编辑的中文标题"
        output = application.stdout.read()
        assert output.count("已展开单词释义") == 7, "每张卡片应只展开一次，关闭和超时不能触发展开"
        ratings = [line.split("反馈=")[-1].strip('"') for line in output.splitlines() if "反馈=" in line]
        assert ratings == ["认识", "模糊", "忘记"], f"左中右区域的评分顺序或次数错误 {ratings}"

        demo = launch(binary, "--demo", "--settings")
        wait_for(editor, "无法进入演示设置")
        time.sleep(0.4)
        xdo("key", "--delay", 40, "ctrl+a", "2", "Tab", "ctrl+a", "2", "Tab",
            "End", "Right", *(["Left"] * 10), "Tab", "Tab", "space", "Return")
        wait_for(lambda: not editor(), "未能保存演示设置")
        wait_for(card, "没有自动弹出", 4)
        expect_transparency(background, 80, dark_surface)
        wait_for(lambda: not card(), "没有自动关闭", 3.5)
        time.sleep(1.5)
        assert not card(), "新浮窗没有从关闭时刻开始等待 t1"
        wait_for(card, "未按 t1 再次显示", 1.8)
        tray(demo, 4)
        wait_for(lambda: not card(), "暂停提醒后仍显示浮窗")
        time.sleep(2.6)
        assert not card(), "暂停提醒没有生效"
        tray(demo, 3)
        wait_for(card, "暂停期间无法手动显示")
        tray(demo, 7)
        assert demo.wait(4) == 0
        assert settings.read_text() == data, "演示模式修改了实际设置"
        print("通过 GUI 检查，覆盖预览、自定义标题、深色模式、透明度、焦点、超时、移入移出、三种反馈、重复启动和托盘退出")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--capture", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mohp-ui-") as temp:
        try:
            smoke(Path(temp), args.binary.resolve(strict=True), args.capture)
        except Exception:
            log = Path(temp) / "session.log"
            if log.exists():
                print(log.read_text()[-2200:])
            raise
