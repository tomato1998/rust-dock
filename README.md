# RustDock

参考 **RocketDock**，使用纯 **Rust + Win32 API + Windows 内置 GDI+** 打造的超轻量级 Windows 桌面顶部 Dock 启动器。

An ultra-lightweight RocketDock-inspired Windows desktop dock built with pure **Rust + Win32 + GDI+** (zero Electron, zero WebView2, zero external runtime DLLs).

---

## 核心特性 / Features

- **极致轻量与低内存**：单可执行文件仅 **612 KB**（626,688 字节），无任何重型 UI/浏览器框架依赖；空闲 CPU 为 **0%**，自动隐藏后主动裁剪工作集，实测空闲物理内存低至 **0.40–2.88 MB**。
- **仅在桌面弹出 + 全屏/最大化避让（v0.3.0 新增）**：默认开启 `desktop_only_hover = true` 与 `pause_in_fullscreen = true`，在桌面时移至顶边即可唤醒；使用普通窗口、最大化浏览器或全屏游戏/视频时自动隐藏并撤掉顶部触发热区，绝不误触弹出或抢夺标签页点击。
- **全局快捷键随时呼出（v0.3.0 新增）**：默认 `Alt+Space`（可在设置页切换 `Alt+D`、`Alt+Q`、`Ctrl+Alt+Space`、`Ctrl+Alt+D`、`Ctrl+Space` 或关闭），即使在任意应用窗口中也随时一键弹出/收起 Dock。
- **程序备注与双行悬浮标签（v0.3.0 新增）**：右键任意图标 → **「编辑名称/备注/分组...」** 可自定义名称、备注、分组、目标路径与启动参数；鼠标悬停时以无底色柔和阴影双行显示 **软件名称 + 备注信息**。
- **自定义分组管理（v0.3.0 新增）**：支持在设置页添加/删除分组，在图标右键菜单一键移动分组；存在分组时 Dock 顶部自动显示精致胶囊切换条（支持点击或鼠标滚轮快速切换分组），拖入文件自动归入当前激活分组。
- **圆角抗锯齿图标（v0.3.0 新增）**：内置 SDF 抗锯齿圆角遮罩，告别生硬方角图标，默认圆角 `22%`，可在设置页实时滑块调整 `0%`（原图）– `50%`（圆形）。
- **现代化 Fluent 卡片设置界面（v0.3.0 全面美化）**：启用 ComCtl32 v6 现代控件与 Windows 11 圆角窗口，采用双栏圆角白卡片布局，滑块实时预览生效，关闭即销毁不占后台内存。
- **纯净无边框悬浮 & 下拉即删**：默认去掉黑色底栏背景与边框；按住图标向下拖动约 `36px` 即显示红色 `×` 角标与「松手移除」，松手即删。
- **丝滑流畅动画**：`QueryPerformanceCounter` 高精度计时 + 静态基准位置余弦放大（无回荡抖动）+ 帧率无关指数平滑 + 零每帧像素拷贝。
- **配置导出/导入 (`config.toml`) & 开机自启 & 安装卸载程序**：支持 TOML 一键导入导出、命令行 `--export-config` / `--import-config` / `--config`、便携模式、`HKCU\...\Run` 开机自启，以及 Inno Setup 6 安装/卸载程序。

---

## 实测指标 / Benchmarks (`v0.3.0`)

测试环境：Windows 10/11 x64，`rustc 1.101.0 (x86_64-pc-windows-gnu)`，`opt-level = "z"` + `lto = true` + `strip = true` + `panic = "abort"`。

| 指标 | 实测值 |
| --- | --- |
| Release 单文件体积 (`rust-dock.exe`) | **612 KB** (626,688 bytes) |
| 空闲 CPU 占用 | **0%**（动画结束即销毁定时器） |
| 单元测试 | **16 passed / 0 failed**（`clippy -D warnings` 0 警告） |

---

## 安装与使用 / Installation

### 方式 1：安装/卸载程序（推荐）
前往 [GitHub Releases](https://github.com/tomato1998/rust-dock/releases/latest) 下载 `RustDock-Setup-0.3.0-x64.exe`：
- 双击按向导安装，支持直接覆盖升级，可勾选桌面快捷方式及开机自启。
- 在 Windows「设置 → 应用」或开始菜单中的 `Uninstall RustDock` 可完整卸载（同时自动移除开机自启注册表项）。

### 方式 2：便携版（免安装）
下载 `RustDock-0.3.0-portable-x64.zip` 解压即可运行。若在 `rust-dock.exe` 同目录放置 `config.toml`（可将压缩包内 `config.example.toml` 重命名为 `config.toml`），将自动启用便携模式。

### 方式 3：从源码编译
```powershell
cargo test
cargo build --release
ISCC.exe installer\rust-dock.iss
```

---

## 配置与命令行 / Configuration & CLI

### 配置文件路径优先级
1. 命令行 `--config <path>` 指定路径
2. 可执行文件同目录若存在 `config.toml`（便携模式）
3. 默认：`%APPDATA%\rust-dock\config.toml`

### 命令行参数
```powershell
rust-dock.exe --export-config D:\backup\my-dock.toml
rust-dock.exe --import-config D:\backup\my-dock.toml
rust-dock.exe --config D:\portable\config.toml
```

### `config.toml` 示例
```toml
[dock]
auto_hide = true            # 顶部自动隐藏
desktop_only_hover = true   # 仅在桌面时鼠标触发弹出
always_on_top = true        # 窗口置顶
pause_in_fullscreen = true  # 全屏或最大化窗口时隐藏避让
lock_items = false          # 锁定图标位置与内容
hotkey_enabled = true       # 启用全局快捷键弹出/隐藏
hotkey = "Alt+Space"        # 全局快捷键
active_group = ""           # 当前显示分组（空 = 全部）
groups = ["办公", "开发"]    # 自定义分组列表
monitor = 0                 # 显示器索引（0 为主屏）
trigger_height = 4          # 顶部唤醒热区高度 (px)
hide_delay_ms = 450         # 鼠标离开后隐藏延迟 (ms)
anim_ms = 240               # 滑入/滑出动画时长 (ms)

[appearance]
theme = "dark"
icon_size = 48              # 基础图标大小 (px)
icon_roundness = 22         # 图标圆角百分比 (0=方角, 22=圆角矩形, 50=圆形)
hover_zoom_enabled = true   # 启用鼠标滑动放大
hover_scale = 1.5           # 悬停放大倍数 (1.0 - 2.2)
icon_spacing = 10           # 图标间距 (px)
padding_x = 14
padding_y = 8
corner_radius = 16
show_background = false     # 默认无黑底
show_border = false         # 默认无边框
opacity = 215
bg_color = "#1A1C23"
border_color = "#3A3F52"
show_labels = true          # 悬停显示名称与备注
show_hide_hint = true       # 桌面隐藏态微光指示条

[[items]]
name = "文件资源管理器"
note = "浏览磁盘与文件夹"
group = "办公"
target = 'C:\Windows\explorer.exe'
args = ""
working_dir = ""
icon = ""
kind = "app"
```

---

## 项目结构 / Architecture

```text
rust-dock/
├── Cargo.toml
├── build.rs
├── assets/
│   ├── app.rc
│   └── rust-dock.ico
├── installer/
│   └── rust-dock.iss          # Inno Setup 6 安装/卸载脚本
└── src/
    ├── main.rs                # 视觉样式启用 / CLI / DPI / 单实例互斥锁 / 消息循环
    ├── config.rs              # TOML 读写 / 快捷键解析 / 分组管理 / 导出导入
    ├── autostart.rs           # HKCU Run 注册表开机自启
    ├── shortcut.rs            # COM IShellLinkW 解析 .lnk 与拖入文件
    ├── icon.rs                # SHIL_JUMBO/EXTRALARGE 提取 + SDF 抗锯齿圆角遮罩
    ├── gdiplus.rs             # GDI+ Flat API 与复用 32-bit DIB 分层画布
    ├── dock.rs                # 分组过滤 / 静态基准放大 / 指数平滑 / 下拉删除
    ├── render.rs              # 分组胶囊 / 无边框悬浮 / 双行名称+备注 / 删除角标
    ├── item_editor.rs         # Fluent 卡片图标属性编辑窗口（名称/备注/分组/参数）
    ├── settings_ui.rs         # Fluent 双栏卡片设置窗口（实时预览）
    ├── tray.rs                # 系统托盘 / 原生文件对话框 / 分组子菜单
    ├── window.rs              # 桌面检测 / 全局快捷键 / WM_DROPFILES / 双定时器
    └── win_util.rs            # 桌面与最大化检测 / ComCtl32 v6 / DWM 圆角 / QPC 计时
```

## License

[MIT](LICENSE) © 2026 tomato1998
