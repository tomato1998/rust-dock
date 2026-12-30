use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub dock: DockSettings,
    pub appearance: AppearanceSettings,
    pub items: Vec<DockItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DockSettings {
    pub auto_hide: bool,
    pub desktop_only_hover: bool,
    pub always_on_top: bool,
    pub pause_in_fullscreen: bool,
    pub lock_items: bool,
    pub hotkey_enabled: bool,
    pub hotkey: String,
    pub active_group: String,
    pub show_group_bar: bool,
    pub groups: Vec<String>,
    pub monitor: usize,
    pub trigger_height: i32,
    pub hide_delay_ms: u32,
    pub anim_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub icon_size: i32,
    pub icon_roundness: u8,
    pub hover_zoom_enabled: bool,
    pub hover_scale: f32,
    pub icon_spacing: i32,
    pub padding_x: i32,
    pub padding_y: i32,
    pub corner_radius: i32,
    pub show_background: bool,
    pub show_border: bool,
    pub opacity: u8,
    pub bg_color: String,
    pub border_color: String,
    pub show_labels: bool,
    pub show_hide_hint: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    App,
    Separator,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct DockItem {
    pub name: String,
    pub note: String,
    pub group: String,
    pub target: String,
    pub args: String,
    pub working_dir: String,
    pub icon: String,
    pub kind: ItemKind,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            auto_hide: true,
            desktop_only_hover: true,
            always_on_top: true,
            pause_in_fullscreen: true,
            lock_items: false,
            hotkey_enabled: true,
            hotkey: "Alt+Space".to_string(),
            active_group: String::new(),
            show_group_bar: true,
            groups: Vec::new(),
            monitor: 0,
            trigger_height: 4,
            hide_delay_ms: 450,
            anim_ms: 240,
        }
    }
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            icon_size: 48,
            icon_roundness: 22,
            hover_zoom_enabled: true,
            hover_scale: 1.5,
            icon_spacing: 10,
            padding_x: 14,
            padding_y: 8,
            corner_radius: 16,
            show_background: false,
            show_border: false,
            opacity: 215,
            bg_color: "#1A1C23".to_string(),
            border_color: "#3A3F52".to_string(),
            show_labels: true,
            show_hide_hint: true,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::default_starter()
    }
}

impl DockItem {
    pub fn separator() -> Self {
        Self {
            name: String::new(),
            note: String::new(),
            group: String::new(),
            target: String::new(),
            args: String::new(),
            working_dir: String::new(),
            icon: String::new(),
            kind: ItemKind::Separator,
        }
    }
}

impl AppConfig {
    pub fn default_starter() -> Self {
        Self {
            dock: DockSettings::default(),
            appearance: AppearanceSettings::default(),
            items: vec![
                DockItem {
                    name: "文件资源管理器".to_string(),
                    note: "浏览磁盘与文件夹".to_string(),
                    group: String::new(),
                    target: r"C:\Windows\explorer.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem {
                    name: "记事本".to_string(),
                    note: "快速文本记录".to_string(),
                    group: String::new(),
                    target: r"C:\Windows\System32\notepad.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem {
                    name: "计算器".to_string(),
                    note: String::new(),
                    group: String::new(),
                    target: r"C:\Windows\System32\calc.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem::separator(),
                DockItem {
                    name: "命令提示符".to_string(),
                    note: "Windows 终端命令行".to_string(),
                    group: String::new(),
                    target: r"C:\Windows\System32\cmd.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
            ],
        }
    }

    pub fn sanitize(&mut self) {
        self.dock.trigger_height = self.dock.trigger_height.clamp(2, 24);
        self.dock.hide_delay_ms = self.dock.hide_delay_ms.clamp(50, 5000);
        self.dock.anim_ms = self.dock.anim_ms.clamp(40, 1000);
        self.dock.hotkey = self.dock.hotkey.trim().to_string();
        if self.dock.hotkey.is_empty() {
            self.dock.hotkey = "Alt+Space".to_string();
        }
        self.appearance.icon_size = self.appearance.icon_size.clamp(24, 96);
        self.appearance.icon_roundness = self.appearance.icon_roundness.min(50);
        self.appearance.hover_scale = self.appearance.hover_scale.clamp(1.0, 2.2);
        self.appearance.icon_spacing = self.appearance.icon_spacing.clamp(2, 32);
        self.appearance.padding_x = self.appearance.padding_x.clamp(4, 48);
        self.appearance.padding_y = self.appearance.padding_y.clamp(4, 32);
        self.appearance.corner_radius = self.appearance.corner_radius.clamp(0, 40);

        // Deduplicate configured group names
        let mut seen = Vec::new();
        for g in &self.dock.groups {
            let trimmed = g.trim();
            if !trimmed.is_empty() && !seen.iter().any(|s: &String| s == trimmed) {
                seen.push(trimmed.to_string());
            }
        }
        self.dock.groups = seen;

        // If active group no longer exists anywhere, reset to all
        if !self.dock.active_group.is_empty() {
            let all = self.all_groups();
            if !all.iter().any(|g| g == &self.dock.active_group) {
                self.dock.active_group.clear();
            }
        }
    }

    pub fn all_groups(&self) -> Vec<String> {
        let mut out = Vec::new();
        for g in &self.dock.groups {
            let t = g.trim();
            if !t.is_empty() && !out.iter().any(|x: &String| x == t) {
                out.push(t.to_string());
            }
        }
        for item in &self.items {
            let t = item.group.trim();
            if !t.is_empty() && !out.iter().any(|x: &String| x == t) {
                out.push(t.to_string());
            }
        }
        out
    }

    pub fn ensure_group(&mut self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        if !self.dock.groups.iter().any(|g| g == trimmed) {
            self.dock.groups.push(trimmed.to_string());
        }
    }

    pub fn remove_group(&mut self, name: &str) {
        let trimmed = name.trim();
        self.dock.groups.retain(|g| g != trimmed);
        for item in &mut self.items {
            if item.group.trim() == trimmed {
                item.group.clear();
            }
        }
        if self.dock.active_group == trimmed {
            self.dock.active_group.clear();
        }
    }

    pub fn rename_group(&mut self, old_name: &str, new_name: &str) {
        let old_t = old_name.trim();
        let new_t = new_name.trim();
        if old_t.is_empty() || new_t.is_empty() || old_t == new_t {
            return;
        }
        for g in &mut self.dock.groups {
            if g.trim() == old_t {
                *g = new_t.to_string();
            }
        }
        for item in &mut self.items {
            if item.group.trim() == old_t {
                item.group = new_t.to_string();
            }
        }
        if self.dock.active_group == old_t {
            self.dock.active_group = new_t.to_string();
        }
        self.sanitize();
    }

    pub fn to_commented_toml(&self) -> Result<String, String> {
        let body = toml::to_string_pretty(self).map_err(|e| format!("序列化配置失败: {e}"))?;
        let header = "\
# RustDock 配置文件 (TOML)
# 修改后可在右键菜单点击「重新加载配置」生效。
#
# [dock]
#   auto_hide           = true        # 顶部自动隐藏
#   desktop_only_hover  = true        # 仅在桌面时鼠标触发弹出
#   always_on_top       = true        # 窗口置顶
#   pause_in_fullscreen = true        # 全屏或最大化窗口时隐藏避让
#   lock_items          = false       # 锁定图标（防止误拖拽排序或删除）
#   hotkey_enabled      = true        # 启用全局快捷键弹出/隐藏
#   hotkey              = \"Alt+Space\" # 全局快捷键
#   groups              = []          # 自定义分组名称列表
#   show_group_bar      = true        # 是否在 Dock 顶部显示分组切换条
#   active_group        = \"\"          # 当前显示分组（空 = 全部）
#   monitor             = 0           # 显示器索引（0 为主屏）
#   trigger_height      = 4           # 顶部唤醒热区高度 (px)
#   hide_delay_ms       = 450         # 鼠标移开后隐藏延迟 (ms)
#   anim_ms             = 240         # 滑入/滑出动画时长 (ms)
#
# [appearance]
#   theme               = \"dark\"    # 主题预设: \"dark\" / \"light\" / \"custom\"
#   icon_size           = 48        # 基础图标尺寸 (px)
#   icon_roundness      = 22        # 图标圆角百分比 (0=方角, 22=圆角矩形, 50=圆形)
#   hover_zoom_enabled  = true      # 启用鼠标滑动放大
#   hover_scale         = 1.5       # 悬停放大倍数 (1.0 - 2.2)
#   show_background     = false     # 显示半透明底栏背景
#   show_border         = false     # 显示底栏边框
#   opacity             = 215       # 背景透明度 (0-255)
#   bg_color            = \"#1A1C23\" # custom/dark 背景色
#   border_color        = \"#3A3F52\" # 边框高光色
#   show_labels         = true      # 显示悬停图标名称与备注
#   show_hide_hint      = true      # 自动隐藏时在桌面顶部显示微光指示条
#
# [[items]]
#   kind  = \"app\" 或 \"separator\"
#   note  = \"备注信息（悬停时显示在名称下方）\"
#   group = \"所属分组（空 = 默认/全部）\"

";
        Ok(format!("{header}{body}"))
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("读取配置失败 ({}): {e}", path.display()))?;
        let mut cfg: Self = toml::from_str(&text).map_err(|e| format!("解析 TOML 失败: {e}"))?;
        cfg.sanitize();
        Ok(cfg)
    }

    pub fn load_or_create(path: &Path) -> Self {
        if path.exists() {
            if let Ok(cfg) = Self::load_from_path(path) {
                return cfg;
            }
        }
        let cfg = Self::default_starter();
        let _ = cfg.save_to_path(path);
        cfg
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("创建配置目录失败 ({}): {e}", parent.display()))?;
            }
        }
        let content = self.to_commented_toml()?;
        fs::write(path, content).map_err(|e| format!("写入配置失败 ({}): {e}", path.display()))
    }

    pub fn export_to_path(&self, path: &Path) -> Result<(), String> {
        self.save_to_path(path)
    }

    pub fn import_from_path(path: &Path) -> Result<Self, String> {
        Self::load_from_path(path)
    }
}

/// Parses a human-readable hotkey string such as `"Alt+Space"` or `"Ctrl+Alt+D"`
/// into `(win32_modifiers_with_norepeat, virtual_key_code)`.
pub fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let mut mods = 0u32;
    let mut vk = None;

    for raw in spec.split('+') {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        match token.as_str() {
            "alt" => mods |= MOD_ALT,
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            "space" => vk = Some(0x20),
            "tab" => vk = Some(0x09),
            "`" | "tilde" | "grave" => vk = Some(0xC0),
            s if s.len() == 1 => {
                let ch = s.as_bytes()[0];
                if ch.is_ascii_alphabetic() {
                    vk = Some(ch.to_ascii_uppercase() as u32);
                } else if ch.is_ascii_digit() {
                    vk = Some(ch as u32);
                } else {
                    return None;
                }
            }
            s if s.starts_with('f') => {
                let num: u32 = s[1..].parse().ok()?;
                if (1..=12).contains(&num) {
                    vk = Some(0x70 + num - 1);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }

    let key = vk?;
    if mods == 0 {
        return None;
    }
    Some((mods | MOD_NOREPEAT, key))
}

pub fn resolve_config_path(cli_override: Option<&Path>) -> PathBuf {
    if let Some(p) = cli_override {
        return p.to_path_buf();
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("config.toml");
            if portable.exists() {
                return portable;
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("rust-dock").join("config.toml");
    }
    PathBuf::from("config.toml")
}

pub fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return (r, g, b);
        }
    } else if s.len() == 3 {
        let mut chars = s.chars();
        if let (Some(rc), Some(gc), Some(bc)) = (chars.next(), chars.next(), chars.next()) {
            let expand = |c: char| -> Option<u8> {
                let d = c.to_digit(16)? as u8;
                Some(d * 17)
            };
            if let (Some(r), Some(g), Some(b)) = (expand(rc), expand(gc), expand(bc)) {
                return (r, g, b);
            }
        }
    }
    (26, 28, 35)
}

pub type RgbColor = (u8, u8, u8);

pub struct EffectiveTheme {
    pub bg: RgbColor,
    pub border: RgbColor,
    pub text: RgbColor,
}

pub fn effective_colors(appearance: &AppearanceSettings) -> EffectiveTheme {
    match appearance.theme.trim().to_ascii_lowercase().as_str() {
        "light" => EffectiveTheme {
            bg: (242, 245, 250),
            border: (255, 255, 255),
            text: (24, 28, 36),
        },
        "custom" => {
            let bg = parse_hex_rgb(&appearance.bg_color);
            let border = parse_hex_rgb(&appearance.border_color);
            let lum = (bg.0 as u32 * 299 + bg.1 as u32 * 587 + bg.2 as u32 * 114) / 1000;
            let text = if lum > 150 { (24, 28, 36) } else { (245, 248, 255) };
            EffectiveTheme { bg, border, text }
        }
        _ => EffectiveTheme {
            bg: parse_hex_rgb(&appearance.bg_color),
            border: parse_hex_rgb(&appearance.border_color),
            text: (245, 248, 255),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_round_trip_with_notes_and_groups() {
        let mut cfg = AppConfig::default_starter();
        cfg.dock.groups = vec!["办公".to_string(), "开发".to_string()];
        cfg.items.push(DockItem {
            name: "我的工具 (测试)".to_string(),
            note: "日常效率工具".to_string(),
            group: "开发".to_string(),
            target: r"D:\Program Files\My App\tool.exe".to_string(),
            args: "--flag \"hello world\"".to_string(),
            working_dir: r"D:\Program Files\My App".to_string(),
            icon: r"D:\Icons\tool.ico".to_string(),
            kind: ItemKind::App,
        });

        let encoded = cfg.to_commented_toml().expect("serialize should succeed");
        assert!(encoded.contains("# RustDock 配置文件"));
        let decoded: AppConfig = toml::from_str(&encoded).expect("deserialize should succeed");
        assert_eq!(cfg, decoded);
    }

    #[test]
    fn export_and_import_temp_file() {
        let path = std::env::temp_dir().join("rust-dock-unit-test-config.toml");
        let cfg = AppConfig::default_starter();
        cfg.export_to_path(&path).expect("export should succeed");
        let loaded = AppConfig::import_from_path(&path).expect("import should succeed");
        let _ = fs::remove_file(&path);
        assert_eq!(cfg, loaded);
    }

    #[test]
    fn parse_hotkey_handles_modifiers_and_keys() {
        assert_eq!(parse_hotkey("Alt+Space"), Some((0x4001, 0x20)));
        assert_eq!(parse_hotkey("Ctrl+Alt+D"), Some((0x4003, b'D' as u32)));
        assert_eq!(parse_hotkey("Shift+F1"), Some((0x4004, 0x70)));
        assert_eq!(parse_hotkey("Space"), None);
        assert_eq!(parse_hotkey("Alt+Unknown"), None);
    }

    #[test]
    fn all_groups_deduplicates_and_remove_group_clears_items() {
        let mut cfg = AppConfig::default_starter();
        cfg.dock.groups = vec!["办公".to_string(), "办公".to_string()];
        cfg.items[0].group = "办公".to_string();
        cfg.items[1].group = "开发".to_string();
        cfg.dock.active_group = "办公".to_string();
        cfg.sanitize();
        assert_eq!(cfg.all_groups(), vec!["办公".to_string(), "开发".to_string()]);
        cfg.rename_group("办公", "工作");
        assert_eq!(cfg.items[0].group, "工作");
        assert_eq!(cfg.dock.active_group, "工作");
        cfg.remove_group("工作");
        assert!(cfg.items[0].group.is_empty());
        assert!(cfg.dock.active_group.is_empty());
    }

    #[test]
    fn parse_hex_colors_and_fallback() {
        assert_eq!(parse_hex_rgb("#1A1C23"), (0x1A, 0x1C, 0x23));
        assert_eq!(parse_hex_rgb("fff"), (255, 255, 255));
        assert_eq!(parse_hex_rgb("invalid"), (26, 28, 35));
    }

    #[test]
    fn upgrades_v02_toml_with_new_v03_defaults() {
        let raw = r#"
[dock]
auto_hide = true

[appearance]
icon_size = 52
hover_scale = 1.6
opacity = 215
"#;
        let cfg: AppConfig = toml::from_str(raw).expect("v0.2 toml should parse");
        assert_eq!(cfg.appearance.icon_size, 52);
        assert_eq!(cfg.appearance.icon_roundness, 22);
        assert!(!cfg.appearance.show_background);
        assert!(!cfg.appearance.show_border);
        assert!(cfg.appearance.hover_zoom_enabled);
        assert!(cfg.dock.desktop_only_hover);
        assert!(cfg.dock.show_group_bar);
        assert!(cfg.dock.hotkey_enabled);
        assert_eq!(cfg.dock.hotkey, "Alt+Space");
    }
}
