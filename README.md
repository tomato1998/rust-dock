# RustDock

参考 **RocketDock**，使用纯 **Rust + Win32 API + Windows 内置 GDI+** 打造的超轻量级 Windows 桌面顶部 Dock 启动器。

An ultra-lightweight RocketDock-inspired Windows desktop dock built with pure **Rust + Win32 + GDI+** (zero Electron, zero WebView2, zero external runtime DLLs).

---

## 核心特性 / Features (`v0.4.0`)

- **极致轻量与低内存**：单可执行文件仅 **624 KB**（638,976 字节），无任何重型 UI/浏览器框架依赖；空闲 CPU 为 **0%**，自动隐藏后主动裁剪工作集，实测空闲物理内存仅 **0.4–2.9 MB**。
- **极简清爽右键菜单（v0.4.0 精简）**：
  - **Dock 图标右键**：仅保留 `打开`、`编辑名称/备注/分组...`、`打开文件位置`、`打开设置`（空白处仅保留 `打开设置`）。
  - **任务栏托盘右键**：仅保留 `打开设置`、`重新启动`、`退出`。
- **全新 Dock 主题图标（v0.4.0 美化）**：采用深空蓝圆角玻璃底座 + 三枚悬浮彩色圆角图标（中间放大呼应 RocketDock 特效），在桌面、开始菜单与系统托盘均清晰精致。
- **五页签 Fluent 设置中心（v0.4.0 重构）**：左侧导航栏分为 **「外观与图标」**、**「行为与隐藏」**、**「快捷方式管理」**、**「分组管理」**、**「配置与维护」** 五大独立页签；支持实时预览，关闭即销毁不占后台内存。
- **快捷方式管理页签（v0.4.0 新增）**：在设置页面内直接浏览选择 `.exe`/`.lnk`、添加新快捷方式、插入分隔符、填写分组与备注、上移/下移排序、修改或删除。
- **分组条显示开关 & 分组重命名（v0.4.0 新增）**：可在「分组管理」中自定义添加/重命名/删除分组，并自由控制 **是否在 Dock 顶部显示分组切换条**（`show_group_bar`）。
- **仅在桌面弹出 + 全屏/最大化避让 + 全局快捷键 (`Alt+Space`)**：非桌面/最大化/全屏窗口时自动隐藏并撤掉顶部触发热区；任意窗口下按 `Alt+Space` 可随时呼出/收起。
- **程序备注与圆角图标**：支持双行悬浮阴影标签（**软件名称 + 备注信息**）与 SDF 抗锯齿圆角遮罩（`0%–50%` 可调）。
- **无边框悬浮 & 下拉即删 & 丝滑动画**：默认无黑底无边框；向下拖动图标约 `36px` 出现红色 `×` 角标松手即删。
- **配置导出/导入 (`config.toml`) & 开机自启 & 安装卸载程序**：支持 TOML 一键导入导出、命令行 `--export-config` / `--import-config` / `--config`、便携模式与 Inno Setup 6 安装/卸载程序。

---

## 实测指标 / Benchmarks (`v0.4.0`)

| 指标 | 实测值 |
| --- | --- |
| Release 单文件体积 (`rust-dock.exe`) | **624 KB** (638,976 bytes) |
| 空闲 CPU 占用 | **0%**（动画结束即销毁定时器） |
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
hotkey = "Alt+Space"        # 全局快捷键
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
name = "文件资源管理器"
note = "浏览磁盘与文件夹"
group = "办公"
target = 'C:\Windows\explorer.exe'
args = ""
working_dir = ""
icon = ""
kind = "app"
```

## License

[MIT](LICENSE) © 2026 tomato1998
