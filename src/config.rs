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
    pub always_on_top: bool,
    pub pause_in_fullscreen: bool,
    pub lock_items: bool,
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
            always_on_top: true,
            pause_in_fullscreen: true,
            lock_items: false,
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
                    target: r"C:\Windows\explorer.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem {
                    name: "记事本".to_string(),
                    target: r"C:\Windows\System32\notepad.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem {
                    name: "计算器".to_string(),
                    target: r"C:\Windows\System32\calc.exe".to_string(),
                    args: String::new(),
                    working_dir: String::new(),
                    icon: String::new(),
                    kind: ItemKind::App,
                },
                DockItem::separator(),
                DockItem {
                    name: "命令提示符".to_string(),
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
        self.appearance.icon_size = self.appearance.icon_size.clamp(24, 96);
        self.appearance.hover_scale = self.appearance.hover_scale.clamp(1.0, 2.2);
        self.appearance.icon_spacing = self.appearance.icon_spacing.clamp(2, 32);
        self.appearance.padding_x = self.appearance.padding_x.clamp(4, 48);
        self.appearance.padding_y = self.appearance.padding_y.clamp(4, 32);
        self.appearance.corner_radius = self.appearance.corner_radius.clamp(0, 40);
    }

    pub fn to_commented_toml(&self) -> Result<String, String> {
        let body = toml::to_string_pretty(self).map_err(|e| format!("序列化配置失败: {e}"))?;
        let header = "\
# RustDock 配置文件 (TOML)
# 修改后可在右键菜单点击「重新加载配置」生效。
#
# [dock]
#   auto_hide           = true   # 顶部自动隐藏
#   always_on_top       = true   # 窗口置顶
#   pause_in_fullscreen = true   # 全屏游戏/视频时不自动弹出
#   lock_items          = false  # 锁定图标（防止误拖拽排序或删除）
#   monitor             = 0      # 显示器索引（0 为主屏）
#   trigger_height      = 4      # 顶部唤醒热区高度 (px)
#   hide_delay_ms       = 450    # 鼠标移开后隐藏延迟 (ms)
#   anim_ms             = 240    # 滑入/滑出动画时长 (ms)
#
# [appearance]
#   theme               = \"dark\"    # 主题预设: \"dark\" / \"light\" / \"custom\"
#   icon_size           = 48        # 基础图标尺寸 (px)
#   hover_zoom_enabled  = true      # 启用鼠标滑动放大
#   hover_scale         = 1.5       # 悬停放大倍数 (1.0 - 2.2)
#   show_background     = false     # 显示半透明底栏背景
#   show_border         = false     # 显示底栏边框
#   opacity             = 215       # 背景透明度 (0-255)
#   bg_color            = \"#1A1C23\" # custom/dark 背景色
#   border_color        = \"#3A3F52\" # 边框高光色
#   show_labels         = true      # 显示悬停图标名称标签
#   show_hide_hint      = true      # 自动隐藏时在顶部显示微光指示条
#
# [[items]]
#   kind = \"app\" 或 \"separator\"
#   支持将 .lnk 快捷方式、.exe、文件夹或任意文件直接拖入 Dock 自动创建。

";
        Ok(format!("{header}{body}"))
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("读取配置失败 ({}): {e}", path.display()))?;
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
    fn toml_round_trip_with_windows_paths_and_unicode() {
        let mut cfg = AppConfig::default_starter();
        cfg.items.push(DockItem {
            name: "我的工具 (测试)".to_string(),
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
    fn parse_hex_colors_and_fallback() {
        assert_eq!(parse_hex_rgb("#1A1C23"), (0x1A, 0x1C, 0x23));
        assert_eq!(parse_hex_rgb("fff"), (255, 255, 255));
        assert_eq!(parse_hex_rgb("invalid"), (26, 28, 35));
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let raw = "[dock]\nauto_hide = false\n";
        let cfg: AppConfig = toml::from_str(raw).expect("partial toml should parse");
        assert!(!cfg.dock.auto_hide);
        assert!(cfg.dock.always_on_top);
        assert_eq!(cfg.appearance.icon_size, 48);
        assert!(!cfg.appearance.show_background);
        assert!(!cfg.appearance.show_border);
        assert!(cfg.appearance.hover_zoom_enabled);
    }

    #[test]
    fn upgrades_v01_toml_without_border_or_background_fields() {
        let raw = r#"
[dock]
auto_hide = true

[appearance]
icon_size = 52
hover_scale = 1.6
opacity = 215
"#;
        let cfg: AppConfig = toml::from_str(raw).expect("v0.1 toml should parse");
        assert_eq!(cfg.appearance.icon_size, 52);
        assert!(!cfg.appearance.show_background);
        assert!(!cfg.appearance.show_border);
        assert!(cfg.appearance.hover_zoom_enabled);
    }
}
