# RustDock

参考 **RocketDock**，使用纯 **Rust + Win32 API + Windows 内置 GDI+** 打造的超轻量级 Windows 桌面顶部 Dock 启动器。

An ultra-lightweight RocketDock-inspired Windows desktop dock built with pure **Rust + Win32 + GDI+** (zero Electron, zero WebView2, zero external runtime DLLs).

---

## 核心特性 / Features

- **极致轻量与低内存**：单可执行文件仅 **574 KB**（587,776 字节），无任何重型 UI/浏览器框架依赖；空闲 CPU 为 **0%**，自动隐藏后主动裁剪工作集，实测空闲物理内存仅 **0.40 MB**。
- **纯净无边框悬浮样式（v0.2.0 默认）**：默认去掉黑色底栏背景与边框，图标与带柔和阴影的名称标签直接悬浮在桌面上（也可在设置页面随时重新开启底栏背景、边框与透明度）。
- **原生图形化设置页面（v0.2.0 新增）**：右键 Dock 或系统托盘选择 **「设置...」** 即可打开实时预览设置窗口，支持滑块调整**图标大小**、**开关滑动放大**、**放大倍数**、**图标间距**、**动画时长**、**隐藏延迟**、背景/边框/透明度以及开机自启、导入/导出、恢复默认。
- **丝滑流畅动画（v0.2.0 升级）**：采用高精度 `QueryPerformanceCounter` 计时、静态基准位置余弦放大（无抖动回荡）、帧率无关指数平滑与滑入/滑出淡入淡出缓动，每帧零像素拷贝。
- **下拉即可删除图标（v0.2.0 升级）**：按住图标向下拖动约 `36px` 即可触发红色 `×` 角标与「松手移除」提示，松手即删除（拖离下方时不会误打乱相邻图标顺序）。
- **顶部自动隐藏**：默认停靠主屏顶部中央，平滑滑入/滑出；隐藏态保留顶部微光提示与透明触发热区，无论是鼠标移到顶边还是从资源管理器拖文件到顶边，都会自动唤醒。
- **拖入即创建快捷方式**：支持将 `.lnk` 快捷方式、`.exe`、文件夹及任意文件直接拖入 Dock 指定位置自动解析创建高清图标（通过 `IShellLinkW` 解析目标/参数/工作目录，支持 `SHIL_JUMBO` / `SHIL_EXTRALARGE` 图标提取）。
- **配置导出与导入 (`config.toml`)**：人类可读的带注释 TOML 配置；支持菜单与设置页一键导出/导入/打开/重载，并提供 `--export-config`、`--import-config`、`--config` 命令行参数与便携模式。
- **开机自启与全屏避让**：基于 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RustDock` 一键开关，无需管理员权限；全屏游戏或视频播放时默认自动避让。
- **完整安装/卸载程序**：基于 Inno Setup 6 打包，支持开始菜单、桌面快捷方式、开机自启勾选与干净卸载（卸载自动清理自启注册表项）。

---

## 实测指标 / Benchmarks (`v0.2.0`)

测试环境：Windows 10/11 x64，`rustc 1.101.0 (x86_64-pc-windows-gnu)`，`opt-level = "z"` + `lto = true` + `strip = true` + `panic = "abort"`。

| 指标 | 实测值 |
| --- | --- |
| Release 单文件体积 (`rust-dock.exe`) | **574 KB** (587,776 bytes) |
| 空闲工作集内存 (`WorkingSet64`, 自动隐藏裁剪后) | **0.40 MB** (421,888 bytes) |
| 私有提交内存 (`PrivateMemorySize64`) | **6.88 MB** (7,217,152 bytes) |
| 空闲 CPU 占用 | **0%**（动画结束即销毁定时器） |

---

## 安装与使用 / Installation

### 方式 1：安装/卸载程序（推荐）
前往 [GitHub Releases](https://github.com/tomato1998/rust-dock/releases/latest) 下载 `RustDock-Setup-0.2.0-x64.exe`：
- 双击按向导安装，可勾选创建桌面快捷方式及开机自启。
- 在 Windows「设置 → 应用」或开始菜单中的 `Uninstall RustDock` 可完整卸载（同时自动移除开机自启注册表项）。

### 方式 2：便携版（免安装）
下载 `RustDock-0.2.0-portable-x64.zip` 解压即可运行。若在 `rust-dock.exe` 同目录放置 `config.toml`（可将压缩包内 `config.example.toml` 重命名为 `config.toml`），将自动启用便携模式。

### 方式 3：从源码编译
需要 Rust 工具链（推荐 `x86_64-pc-windows-gnu`，无需安装 Visual Studio C++ Build Tools）：

```powershell
cargo test
cargo build --release
```

生成文件位于 `target\release\rust-dock.exe`。

打包 Inno Setup 安装程序（需已安装 Inno Setup 6）：

```powershell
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
# 导出当前（或默认）配置文件
rust-dock.exe --export-config D:\backup\my-dock.toml

# 导入指定配置文件
rust-dock.exe --import-config D:\backup\my-dock.toml

# 使用指定配置文件启动
rust-dock.exe --config D:\portable\config.toml
```

### 右键与托盘菜单
在 Dock 任意位置或系统托盘图标上右键：
- **打开 / 打开文件位置 / 从 Dock 移除**（在图标上右键时显示）
- **设置...**（打开实时预览图形化设置窗口）
- **显示 / 隐藏 Dock**
- **顶部自动隐藏 / 窗口置顶 / 锁定图标 / 开机自启**（勾选切换）
- **添加分隔符**
- **导出配置文件... / 导入配置文件... / 打开配置文件 / 重新加载配置**
- **退出 RustDock**

### `config.toml` 示例
```toml
[dock]
auto_hide = true           # 顶部自动隐藏
always_on_top = true       # 窗口置顶
pause_in_fullscreen = true # 全屏应用时不弹出
lock_items = false         # 锁定图标位置与内容
monitor = 0                # 显示器索引（0 为主屏）
trigger_height = 4         # 顶部唤醒热区高度 (px)
hide_delay_ms = 450        # 鼠标离开后隐藏延迟 (ms)
anim_ms = 240              # 滑入/滑出动画时长 (ms)

[appearance]
theme = "dark"             # "dark" / "light" / "custom"
icon_size = 48             # 基础图标大小 (px)
hover_zoom_enabled = true  # 启用鼠标滑动放大
hover_scale = 1.5          # 悬停放大倍数 (1.0 - 2.2)
icon_spacing = 10          # 图标间距 (px)
padding_x = 14             # 左右内边距 (px)
padding_y = 8              # 上下内边距 (px)
corner_radius = 16         # 圆角半径 (px)
show_background = false    # 显示半透明底栏背景（默认关闭，纯净悬浮）
show_border = false        # 显示底栏边框（默认关闭）
opacity = 215              # 背景不透明度 (0-255)
bg_color = "#1A1C23"       # 背景色
border_color = "#3A3F52"   # 边框高光色
show_labels = true         # 悬停显示无边框阴影文字标签
show_hide_hint = true      # 隐藏态顶部微光指示条

[[items]]
name = "文件资源管理器"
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
    ├── main.rs                # CLI 参数 / DPI 感知 / 单实例互斥锁 / 消息循环
    ├── config.rs              # TOML 读写 / 便携路径 / 导出导入
    ├── autostart.rs           # HKCU Run 注册表开机自启
    ├── shortcut.rs            # COM IShellLinkW 解析 .lnk 与拖入文件
    ├── icon.rs                # SHIL_JUMBO/EXTRALARGE 图标提取与缓存
    ├── gdiplus.rs             # GDI+ Flat API 与复用 32-bit DIB 分层画布
    ├── dock.rs                # 静态基准位置放大 / 指数平滑物理 / 下拉删除逻辑
    ├── render.rs              # 无边框透明悬浮 / 阴影文字标签 / 删除角标绘制
    ├── settings_ui.rs         # 原生轻量 Win32 图形化设置页面（实时预览）
    ├── tray.rs                # 系统托盘 / 原生文件对话框 / 右键菜单
    ├── window.rs              # Win32 分层窗口 / WM_DROPFILES / 双定时器调度
    └── win_util.rs            # 高精度 QPC 计时 / ShellExecuteW / 内存裁剪
```

## License

[MIT](LICENSE) © 2026 tomato1998
