<div align="center">

# FPS Overlay

**在 Windows 11 上实时显示游戏的 FPS 与 1% Low 的轻量悬浮窗**

[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
![Platform: Windows 10 / 11](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4.svg)
![Rust](https://img.shields.io/badge/rust-1.89%2B-orange.svg)

<img src="docs/images/overlays.png" alt="四种悬浮窗样式叠在游戏画面上" width="820">

<sub>同一程序的四种样式：横排、竖排 + 按帧率着色、单行紧凑、无标签。截图来自 Linux 演示版，背景为模拟的游戏画面。</sub>

</div>

## 特点

- **FPS 与 1% Low**：可选显示帧时间（毫秒）。统计窗口、1% Low 算法、帧率口径和刷新间隔都可以调。
- **不注入游戏**：用 Intel [PresentMon](https://github.com/GameTechDev/PresentMon) 读取 Windows 事件跟踪（ETW）中的帧时间，不修改、不读取游戏进程的内存。
- **每项单独可调**：
  - 布局：横排 / 竖排 / 单行紧凑
  - 字体、字号、颜色、圆角
  - 两种不透明度：只调底板，或整体一起变淡
  - 停靠在游戏窗口的四个角并跟随移动，或固定在屏幕任意位置
  - 始终置顶、鼠标穿透
- **常驻托盘**：关闭设置窗口时，窗口被销毁，程序留在任务栏通知区域（`^`）。右键图标 →「退出」才真正结束程序。
- **全局快捷键**：显示 / 隐藏悬浮窗、切换鼠标穿透。
- **内置免费字体**：数字等宽，数值变化时不会左右跳动。
  - JetBrains Mono、Inter、Rajdhani
  - FO Orbital：由 Orbitron 修改而来，按字体许可要求改了名
- **小巧**：单个 exe（约 5.5 MB），不需要安装，不写注册表。设置改动立即生效并自动保存。

## 截图

| 显示内容 | 外观 |
| :---: | :---: |
| <img src="docs/images/settings-display.png" alt="设置：显示内容" width="420"> | <img src="docs/images/settings-appearance.png" alt="设置：外观" width="420"> |

设置窗口有六页：目标窗口、显示内容、位置、外观、行为与统计、关于。「显示内容」和「外观」两页顶部有实时预览。界面跟随系统的浅色 / 深色模式。

## 下载与运行

1. 从 [Releases](https://github.com/OranImp/fps-overlay/releases) 下载 `FpsOverlay-win-x64.zip`，或按下文「从源码构建」自行编译。
2. 解压。`FpsOverlay.exe` 和 `PresentMon-2.6.1-x64.exe` 必须在同一个文件夹。
3. 双击 `FpsOverlay.exe`。
   - 读取帧时间需要管理员权限，启动时会弹出 UAC 提示（免去提示的方法见下文「权限」）。
   - 程序没有数字签名，SmartScreen 可能拦截。点「更多信息」→「仍要运行」。
4. 第一次启动会打开设置窗口，之后程序只在通知区域显示一个图标。
   - 要让图标常驻任务栏：打开「设置 → 个性化 → 任务栏 → 其他系统托盘图标」，打开「FPS Overlay」。

再次双击 `FpsOverlay.exe` 不会启动第二份，而是打开正在运行那一份的设置窗口。

## 使用

| 操作 | 作用 |
| --- | --- |
| 左键单击托盘图标 | 打开设置窗口 |
| 右键托盘图标 | 菜单：打开设置 / 显示悬浮窗 / 鼠标穿透 / 始终置顶 / **退出** |
| `Ctrl` + `Alt` + `F` | 显示 / 隐藏悬浮窗 |
| `Ctrl` + `Alt` + `T` | 切换鼠标穿透（关闭穿透后可以拖动悬浮窗） |
| 关闭设置窗口 | 窗口被销毁，程序继续在后台运行 |

快捷键可以在「行为与统计 → 快捷键」中修改或关闭。

**选择游戏**（「目标窗口」页）：

- **跟随前台窗口**（默认）：统计当前激活的窗口，切到哪个游戏就显示哪个。
- **指定程序**：从列表中选择一个程序，只统计它。设置按程序名（如 `eldenring.exe`）保存，游戏重启后会自动重新找到。

其他常用设置：

- 「仅在游戏位于前台时显示」：切出游戏时悬浮窗自动隐藏。打开设置窗口时会显示预览。
- 「始终置顶」：每两秒重新置顶一次，以免被其他置顶窗口盖住。

## 数值的含义

| 数值 | 计算方式 |
| --- | --- |
| **FPS** | 最近 1 秒内的帧数 ÷ 这些帧的总时长 |
| **1% Low** | 统计窗口内（默认 10 秒，可选 5 / 10 / 30 / 60 秒）最慢的 1% 帧，换算成帧率。越接近 FPS，画面越平稳 |
| **帧时间** | 最近 1 秒的平均帧时间（毫秒） |

1% Low 有两种算法：

- **最慢 1% 帧的平均**（默认）：常称为「1% Low average」，对偶发卡顿更敏感。
- **第 99 百分位帧时间**（P99）：常称为「P1 / 1% percentile」，数值通常略高。

不同工具的定义和统计窗口不同，对比数值时请使用相同的算法。

帧率口径也有两种：

- **游戏输出帧率**（默认）：两次 Present 调用之间的间隔，与多数帧数工具一致。
- **屏幕实际显示帧率**：会排除没有显示到屏幕上的帧。

游戏 3 秒没有新帧时（暂停、最小化、加载中），数值显示为 `--`。

## 权限

ETW 跟踪需要以下两者之一：

- **管理员权限**：程序以普通权限启动，需要时才通过 UAC 申请。
  - 如果在 UAC 提示里选了「否」，程序仍会运行，设置窗口会说明原因，并提供「以管理员身份重启」按钮。
- **Performance Log Users 组**：把当前用户加入这个组后，以普通权限就能采集，不再弹 UAC。
  1. 以管理员身份打开终端，运行下面的命令（PowerShell 中把 `%USERNAME%` 换成 `$env:USERNAME`）：
     ```bat
     net localgroup "Performance Log Users" %USERNAME% /add
     ```
  2. 注销后重新登录，组成员身份才会生效。

## 已知限制

- **真正的独占全屏无法被覆盖**：如果游戏使用独占全屏，并且关闭了「全屏优化」，任何普通窗口都显示不到它上面。把游戏改为「无边框窗口 / 窗口化全屏」即可，Windows 10/11 下的大多数游戏默认就是这种方式。
- **延迟**：有窗口覆盖在游戏上时，Windows 可能让游戏改为经由桌面合成显示，延迟会稍有增加。所有悬浮窗类工具都是如此。
- **反作弊**：程序只读取系统的帧时间事件，不接触游戏进程，但少数反作弊系统对所有置顶窗口都敏感，请自行判断。
- **多显示器、不同缩放比例**：都支持，悬浮窗按游戏所在显示器的缩放比例绘制。

## 常见问题

<details>
<summary><b>悬浮窗不显示 / 一直是 <code>--</code></b></summary>

- 打开设置窗口，「目标窗口 → 当前状态」会显示采集状态和当前统计的程序。
- 如果显示「需要管理员权限」，点「以管理员身份重启」。
- 如果显示「采集失败」，检查 `PresentMon-2.6.1-x64.exe` 是否和 `FpsOverlay.exe` 在同一个文件夹，以及是否被杀毒软件隔离。
- 在「跟随前台窗口」模式下，只有正在渲染画面的窗口才会显示悬浮窗。桌面、资源管理器这类窗口没有帧数据。

</details>

<details>
<summary><b>点不到游戏 / 拖不动悬浮窗</b></summary>

鼠标穿透开启时，点击会穿过悬浮窗落到游戏上，这时无法拖动悬浮窗。按 `Ctrl` + `Alt` + `T` 关闭穿透，拖好位置后再按一次打开。

</details>

<details>
<summary><b>如何卸载</b></summary>

右键托盘图标 →「退出」，然后删除程序文件夹和 `%APPDATA%\FpsOverlay`（设置文件所在的文件夹）。程序不写注册表。

</details>

## 从源码构建

需要 Rust 1.89 或更高版本。在 Linux 或 WSL 上交叉编译：

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 zip python3-venv
rustup target add x86_64-pc-windows-gnu
./scripts/fetch-assets.sh     # 下载 PresentMon（校验 SHA-256）和字体
./scripts/build-windows.sh    # 运行测试，编译并打包到 dist/FpsOverlay-win-x64.zip
```

在 Linux 桌面上运行 `cargo run -p fps-overlay`，会启动一个使用模拟帧数据的演示版，方便调整界面。

```text
crates/
  fps-core/                 与平台无关：PresentMon CSV 解析、FPS / 1% Low 统计、设置（带单元测试）
  fps-overlay/              程序本体，界面基于 cpui
    src/app.rs              状态与后台逻辑：跟踪目标窗口、刷新统计、保存设置
    src/overlay.rs          悬浮窗
    src/settings_ui.rs      设置窗口
    src/platform/windows/   采集、托盘、快捷键、窗口跟踪、权限、单实例
    src/platform/demo.rs    非 Windows 平台上的演示数据
    assets/                 图标与精简后的字体
scripts/                    下载资源、生成字体、打包
```

### 工作原理

1. **采集**：程序以子进程运行 PresentMon，并用作业对象（Job Object）绑定子进程，主程序退出时子进程也随之结束。PresentMon 记录所有进程的 Present 事件，以 CSV 格式输出到 stdout。
2. **统计**：`fps-core` 按列名解析 CSV，按进程和交换链分别保存帧时间。一个进程有多个交换链时，取最活跃的那个计算 FPS 与 1% Low。
3. **跟踪**：用 `SetWinEventHook` 跟踪前台切换、最小化和窗口移动。悬浮窗是透明的分层窗口，按游戏窗口的位置和缩放比例放置。
4. **界面**：悬浮窗和设置窗口都用 [cpui](https://github.com/DEEIX-AI/cpui) 绘制。托盘和快捷键分别用 [tray-icon](https://github.com/tauri-apps/tray-icon) 和 [global-hotkey](https://github.com/tauri-apps/global-hotkey) 实现。

## 项目状态

早期版本（v0.1.0）。核心逻辑有单元测试覆盖，Windows 部分欢迎在 [Issues](https://github.com/OranImp/fps-overlay/issues) 反馈问题。反馈时请附上：

- 系统版本
- 游戏名称和显示模式
- 设置窗口「目标窗口」页的状态信息

## 许可

本项目以 [MIT License](LICENSE) 发布。打包时附带的第三方组件各自遵循其许可，许可证文本都放在发行包的 `LICENSES/` 文件夹中。

| 组件 | 许可 |
| --- | --- |
| [cpui](https://github.com/DEEIX-AI/cpui) | Apache-2.0 |
| [Intel PresentMon](https://github.com/GameTechDev/PresentMon)（随发行包分发，不在仓库中） | MIT |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono)、[Inter](https://github.com/rsms/inter)、[Rajdhani](https://fonts.google.com/specimen/Rajdhani) | SIL OFL 1.1 |
| FO Orbital，修改自 [Orbitron](https://github.com/theleagueof/orbitron) | SIL OFL 1.1 |
| 其他 Rust 依赖 | 见发行包中的 `THIRD-PARTY-CRATES.txt` |

Orbitron 的许可保留了「Orbitron」这个字体名，而本项目对它做了子集化并统一了数字宽度，因此按许可要求改名为 FO Orbital。

---

## English

FPS Overlay is a small Windows 10/11 tray app that shows a game's **FPS and 1% low** in a translucent, always-on-top, click-through overlay.

- Frame times come from Event Tracing for Windows via Intel PresentMon; nothing is injected into the game.
- Layout, font, colours, both opacities, anchor, topmost and click-through can each be set.
- Closing the settings window destroys it while the app stays in the notification area; right-click the tray icon → 退出 (Exit) to quit.
- The interface is in Chinese. Build with `scripts/build-windows.sh`, or run the cross-platform demo with `cargo run -p fps-overlay`.
- Licensed under MIT.
