# RustDock

参考 **RocketDock**，使用纯 **Rust + Win32 API + Windows 内置 GDI+** 打造的超轻量级 Windows 桌面顶部 Dock 启动器。

**简单、纯粹、极致轻量化**：专为收纳**平时不常用、但偶尔离不开的小工具与快捷方式**而设计——还你一个干净清爽的桌面，同时支持为每个软件写一句**备注**，鼠标悬停即刻看到**名称 + 用途**，再久也不会忘记它是干嘛的。

An ultra-lightweight, clean, and focused RocketDock-inspired Windows desktop dock built with pure **Rust + Win32 + GDI+** (zero Electron, zero WebView2, zero external runtime DLLs).

---

## 为什么做 RustDock？

- **极致轻量化**：单可执行文件仅 **624 KB**（638,976 字节），拒绝 Electron / WebView2 动辄百 MB 的内存负担；空闲 CPU **0%**，自动隐藏后主动裁剪工作集，实测空闲物理内存低至 **0.4–2.9 MB**。
- **收纳低频程序，桌面更清爽**：把平时不常点开、但又舍不得删掉的实用小工具统一收进顶部 Dock，需要时在桌面顶边轻滑或按快捷键（默认 `Alt+Space`）秒呼出。
- **支持程序备注，再久也不忘用途**：给每个软件加一句简洁备注（例如 `CC Switch` → `模型api切换`），悬停时以无底色柔和阴影双行显示 **软件名称 + 备注信息**，彻底告别「装了一堆工具却忘了它有什么用」。
- **功能简单纯粹**：聚焦快捷收纳、备注提示、分组归类与极速启动，零广告、零冗余插件、零后台骚扰。

---

## 界面预览 / Preview

### 1. 无边框悬浮图标、平滑放大与双行名称+备注
默认去掉黑色背景与边框，图标经 SDF 抗锯齿圆角处理后直接悬浮在桌面；鼠标滑过时平滑抛物线放大，并在下方清晰显示 **软件名称 + 自定义备注**，方便快速识别每个低频工具的用途。

![RustDock 悬浮图标与备注预览](docs/screenshots/dock-preview.png)

### 2. 五页签 Fluent 简洁设置中心
右键 Dock 或系统托盘即可打开清爽的五页签设置窗口（外观与图标 / 行为与隐藏 / 快捷方式管理 / 分组管理 / 配置与维护），支持桌面专属弹出、全屏/最大化窗口避让、全局快捷键呼出及开机自启，关闭设置窗口即销毁，平时零额外内存占用。

![RustDock 五页签设置中心](docs/screenshots/settings-preview.png)

---

## 核心特性 / Features (`v0.4.0`)

- **极致轻量与低内存**：单可执行文件仅 **624 KB**，无外部 DLL 依赖；空闲 CPU **0%**，空闲物理内存 **0.4–2.9 MB**。
- **极简清爽右键菜单**：
  - **Dock 图标右键**：仅保留 `打开`、`编辑名称/备注/分组...`、`打开文件位置`、`打开设置`（空白处仅保留 `打开设置`）。
  - **任务栏托盘右键**：仅保留 `打开设置`、`重新启动`、`退出`。
- **仅在桌面弹出 + 全屏/最大化避让 + 全局快捷键 (`Alt+Space`)**：非桌面、最大化浏览器或全屏游戏/视频时自动彻底隐藏并撤掉顶部触发热区；任意窗口下按快捷键随时呼出/收起。
- **五页签 Fluent 设置中心**：支持**外观与图标**、**行为与隐藏**、**快捷方式管理**（新增/浏览选择 `.exe` 或 `.lnk`/分组/备注/排序/删除）、**分组管理**（新增/重命名/删除 + 控制是否在 Dock 顶部显示分组切换条）、**配置与维护**（导出/导入/打开/重载/重置/重启）。
- **无边框悬浮 & 下拉即删 & 拖入创建**：支持将 `.lnk`、`.exe`、文件夹及任意文件拖入 Dock 自动创建图标；按住图标向下拖动约 `36px` 出现红色 `×` 角标松手即删。
- **丝滑流畅动画 & 圆角图标**：`QueryPerformanceCounter` 高精度计时 + 静态基准位置余弦放大（无抖动）+ 帧率无关指数平滑 + 抗锯齿圆角遮罩（`0%–50%` 可调）。
- **配置导出/导入 (`config.toml`) & 便携模式 & 安装卸载程序**：基于人类可读的带注释 TOML 文件，支持一键导入导出、命令行 `--export-config` / `--import-config` / `--config`、便携模式、开机自启（`HKCU\...\Run`）与 Inno Setup 6 安装/卸载程序。

---

## 实测指标 / Benchmarks (`v0.4.0`)

| 指标 | 实测值 |
| --- | --- |
| Release 单文件体积 (`rust-dock.exe`) | **624 KB** (638,976 bytes) |
| 空闲 CPU 占用 | **0%**（动画结束即销毁定时器） |
| 空闲物理内存 (`WorkingSet64`) | **0.4–2.9 MB**（自动隐藏后裁剪工作集） |
| 单元测试 / 静态检查 | **16 passed / 0 failed**；`clippy -D warnings` **0 警告** |

---

## 安装与使用 / Installation

### 方式 1：安装/卸载程序（推荐）
前往 [GitHub Releases](https://github.com/tomato1998/rust-dock/releases/latest) 下载 `RustDock-Setup-0.4.0-x64.exe`（支持直接覆盖升级，卸载自动清理开机自启项）。

### 方式 2：便携版（免安装）
下载 `RustDock-0.4.0-portable-x64.zip` 解压即可运行。若在 `rust-dock.exe` 同目录放置 `config.toml`，将自动启用便携模式。

### 方式 3：从源码编译
```powershell
cargo test
cargo build --release
ISCC.exe installer\rust-dock.iss
```

---

## 配置文件示例 (`config.toml`)

```toml
[dock]
auto_hide = true            # 顶部自动隐藏
desktop_only_hover = true   # 仅在桌面时鼠标触发弹出
always_on_top = true        # 窗口置顶
pause_in_fullscreen = true  # 全屏或最大化窗口时隐藏避让
lock_items = false          # 锁定图标位置与内容
hotkey_enabled = true       # 启用全局快捷键弹出/隐藏
hotkey = "Alt+Space"        # 全局快捷键（支持 Alt+Q / Alt+D / Ctrl+Alt+Space 等）
show_group_bar = true       # 是否在 Dock 顶部显示分组切换条
active_group = ""           # 当前显示分组（空 = 全部）
groups = ["办公", "开发"]    # 自定义分组列表
monitor = 0
trigger_height = 4
hide_delay_ms = 450
anim_ms = 240

[appearance]
theme = "dark"
icon_size = 48
icon_roundness = 22         # 图标圆角百分比 (0=方角, 22=圆角矩形, 50=圆形)
hover_zoom_enabled = true
hover_scale = 1.5
icon_spacing = 10
padding_x = 14
padding_y = 8
corner_radius = 16
show_background = false     # 默认无黑底
show_border = false         # 默认无边框
opacity = 215
bg_color = "#1A1C23"
border_color = "#3A3F52"
show_labels = true
show_hide_hint = true

[[items]]
name = "CC Switch"
note = "模型api切换"
group = "开发"
target = 'C:\software\ccSwitch\cc-switch.exe'
args = ""
working_dir = ""
icon = ""
kind = "app"
```

## License

[MIT](LICENSE) © 2026 tomato1998
