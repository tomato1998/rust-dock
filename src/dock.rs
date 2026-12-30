use crate::config::{AppConfig, DockItem, ItemKind};
use crate::icon::{load_item_icon, CachedIcon};
use std::f32::consts::PI;

pub const DRAG_START_THRESHOLD_PX: f32 = 8.0;
pub const DRAG_REMOVE_OFFSET_PX: f32 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HideState {
    Hidden,
    Showing,
    Visible,
    Hiding { since_ms: u64 },
}

#[derive(Debug, Clone, Copy)]
pub struct SlotLayout {
    pub item_index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone)]
pub struct GroupTabRect {
    pub name: String,  // "" = all items
    pub label: String, // "全部" or group name
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct DockLayout {
    pub win_x: i32,
    pub win_y: i32,
    pub win_w: i32,
    pub win_h: i32,
    pub shelf_x: f32,
    pub shelf_y: f32,
    pub shelf_w: f32,
    pub shelf_h: f32,
    pub group_tabs: Vec<GroupTabRect>,
    pub slots: Vec<SlotLayout>,
    pub base_icon: f32,
    pub max_icon: f32,
    pub y_offset: f32,
    pub slide_alpha: u8,
    pub trigger_w: f32,
    pub trigger_h: f32,
}

#[derive(Debug, Clone)]
pub struct DragState {
    pub item_index: usize,
    pub start_x: f32,
    pub start_y: f32,
    pub curr_x: f32,
    pub curr_y: f32,
    pub active: bool,
    pub will_remove: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct TickResult {
    pub needs_redraw: bool,
    pub keep_animating: bool,
    pub just_settled_hidden: bool,
}

pub struct DockRuntime {
    pub config: AppConfig,
    pub icons: Vec<Option<CachedIcon>>,
    pub scales: Vec<f32>,
    pub bounces: Vec<f32>,
    pub hide_state: HideState,
    pub slide_progress: f32,
    pub hover_x: Option<f32>,
    pub smooth_hover_x: Option<f32>,
    pub hover_blend: f32,
    pub hovered_index: Option<usize>,
    pub drag_state: Option<DragState>,
    pub dpi_scale: f32,
    pub menu_open: bool,
    pub hotkey_pinned: bool,
    pub memory_trimmed: bool,
    pub monitor_rect: (i32, i32, i32, i32),
    pub last_tick_sec: f64,
}

impl DockRuntime {
    pub fn new(config: AppConfig, monitor_rect: (i32, i32, i32, i32), dpi_scale: f32) -> Self {
        let count = config.items.len();
        let auto_hide = config.dock.auto_hide;
        let mut runtime = Self {
            config,
            icons: vec![None; count],
            scales: vec![1.0; count],
            bounces: vec![0.0; count],
            hide_state: if auto_hide {
                HideState::Hidden
            } else {
                HideState::Visible
            },
            slide_progress: if auto_hide { 0.0 } else { 1.0 },
            hover_x: None,
            smooth_hover_x: None,
            hover_blend: 0.0,
            hovered_index: None,
            drag_state: None,
            dpi_scale: dpi_scale.clamp(1.0, 3.0),
            menu_open: false,
            hotkey_pinned: false,
            memory_trimmed: false,
            monitor_rect,
            last_tick_sec: 0.0,
        };
        runtime.reload_all_icons();
        runtime
    }

    fn desired_icon_px(&self) -> i32 {
        ((self.config.appearance.icon_size as f32)
            * self.config.appearance.hover_scale
            * self.dpi_scale)
            .ceil()
            .max(48.0) as i32
    }

    pub fn reload_all_icons(&mut self) {
        let desired = self.desired_icon_px();
        let roundness = self.config.appearance.icon_roundness;
        self.icons = self
            .config
            .items
            .iter()
            .map(|item| load_item_icon(item, desired, roundness))
            .collect();
        self.scales.resize(self.config.items.len(), 1.0);
        self.bounces.resize(self.config.items.len(), 0.0);
    }

    pub fn reload_item_icon(&mut self, index: usize) {
        if let Some(item) = self.config.items.get(index) {
            let icon = load_item_icon(
                item,
                self.desired_icon_px(),
                self.config.appearance.icon_roundness,
            );
            if index < self.icons.len() {
                self.icons[index] = icon;
            }
        }
    }

    pub fn apply_config(
        &mut self,
        mut config: AppConfig,
        monitor_rect: (i32, i32, i32, i32),
        reload_icons: bool,
    ) {
        config.sanitize();
        let count_changed = config.items.len() != self.config.items.len();
        let roundness_changed =
            config.appearance.icon_roundness != self.config.appearance.icon_roundness;
        self.config = config;
        self.monitor_rect = monitor_rect;
        if !self.config.dock.auto_hide {
            self.hide_state = HideState::Visible;
            self.slide_progress = 1.0;
        }
        if !self.config.appearance.hover_zoom_enabled {
            self.hover_blend = 0.0;
        }
        self.drag_state = None;
        self.hovered_index = None;
        if reload_icons || count_changed || roundness_changed {
            self.reload_all_icons();
        } else {
            self.scales.resize(self.config.items.len(), 1.0);
            self.bounces.resize(self.config.items.len(), 0.0);
        }
    }

    pub fn visible_item_indices(&self) -> Vec<usize> {
        let active = self.config.dock.active_group.trim();
        if active.is_empty() {
            return (0..self.config.items.len()).collect();
        }
        self.config
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.group.trim() == active)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn cycle_group(&mut self, delta: i32) -> bool {
        let groups = self.config.all_groups();
        if groups.is_empty() {
            return false;
        }
        let mut options = Vec::with_capacity(groups.len() + 1);
        options.push(String::new());
        options.extend(groups);

        let curr_pos = options
            .iter()
            .position(|g| g == &self.config.dock.active_group)
            .unwrap_or(0) as i32;
        let len = options.len() as i32;
        let next_pos = (curr_pos + delta).rem_euclid(len) as usize;
        self.config.dock.active_group = options[next_pos].clone();
        self.hovered_index = None;
        self.hover_x = None;
        self.smooth_hover_x = None;
        true
    }

    pub fn set_active_group(&mut self, group: &str) {
        self.config.dock.active_group = group.trim().to_string();
        self.hovered_index = None;
        self.hover_x = None;
        self.smooth_hover_x = None;
        self.hover_blend = 0.0;
    }

    pub fn insert_item(&mut self, index: usize, item: DockItem) -> bool {
        if item.kind == ItemKind::App && !item.target.is_empty() {
            let exists = self.config.items.iter().any(|existing| {
                existing.kind == ItemKind::App
                    && existing.target.eq_ignore_ascii_case(&item.target)
                    && existing.args == item.args
            });
            if exists {
                return false;
            }
        }
        let pos = index.min(self.config.items.len());
        let icon = load_item_icon(
            &item,
            self.desired_icon_px(),
            self.config.appearance.icon_roundness,
        );
        self.config.items.insert(pos, item);
        self.icons.insert(pos, icon);
        self.scales.insert(pos, 1.0);
        self.bounces.insert(pos, 1.0);
        true
    }

    pub fn remove_item(&mut self, index: usize) -> Option<DockItem> {
        if index >= self.config.items.len() {
            return None;
        }
        self.icons.remove(index);
        self.scales.remove(index);
        self.bounces.remove(index);
        self.hovered_index = None;
        Some(self.config.items.remove(index))
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        let len = self.config.items.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let item = self.config.items.remove(from);
        let icon = self.icons.remove(from);
        let scale = self.scales.remove(from);
        let bounce = self.bounces.remove(from);
        self.config.items.insert(to, item);
        self.icons.insert(to, icon);
        self.scales.insert(to, scale);
        self.bounces.insert(to, bounce);
    }

    pub fn trigger_bounce(&mut self, index: usize) {
        if index < self.bounces.len() {
            self.bounces[index] = 1.0;
        }
    }

    pub fn show(&mut self) {
        self.memory_trimmed = false;
        if self.slide_progress >= 0.999 {
            self.slide_progress = 1.0;
            self.hide_state = HideState::Visible;
        } else {
            self.hide_state = HideState::Showing;
        }
    }

    pub fn start_hide_countdown(&mut self, now_ms: u64) {
        if !self.config.dock.auto_hide
            || self.menu_open
            || self.hotkey_pinned
            || self.drag_state.is_some()
        {
            return;
        }
        match self.hide_state {
            HideState::Visible | HideState::Showing => {
                self.hide_state = HideState::Hiding { since_ms: now_ms };
            }
            HideState::Hidden | HideState::Hiding { .. } => {}
        }
    }

    pub fn force_hide(&mut self) {
        self.hotkey_pinned = false;
        self.hover_x = None;
        self.hovered_index = None;
        self.hide_state = HideState::Hiding { since_ms: 0 };
    }

    fn compute_rest_centers(&self, win_w: i32, visible: &[usize]) -> Vec<f32> {
        let s = self.dpi_scale;
        let base_icon = (self.config.appearance.icon_size as f32) * s;
        let spacing = (self.config.appearance.icon_spacing as f32) * s;
        let sep_w = 10.0 * s;

        let mut rest_content_w = 0.0f32;
        for (pos, &idx) in visible.iter().enumerate() {
            if pos > 0 {
                rest_content_w += spacing;
            }
            rest_content_w += if self.config.items[idx].kind == ItemKind::Separator {
                sep_w
            } else {
                base_icon
            };
        }

        let mut cursor_x = (win_w as f32 - rest_content_w) * 0.5;
        let mut centers = Vec::with_capacity(visible.len());
        for &idx in visible {
            let w = if self.config.items[idx].kind == ItemKind::Separator {
                sep_w
            } else {
                base_icon
            };
            centers.push(cursor_x + w * 0.5);
            cursor_x += w + spacing;
        }
        centers
    }

    pub fn compute_target_scale(&self, rest_center_x: f32, hover_x: Option<f32>) -> f32 {
        if !self.config.appearance.hover_zoom_enabled || self.hover_blend <= 0.001 {
            return 1.0;
        }
        let Some(hx) = hover_x else {
            return 1.0;
        };
        let pitch = (self.config.appearance.icon_size + self.config.appearance.icon_spacing) as f32
            * self.dpi_scale;
        let radius = (pitch * 2.35).max(1.0);
        let d = (rest_center_x - hx).abs() / radius;
        if d >= 1.0 {
            return 1.0;
        }
        let max_s = self.config.appearance.hover_scale.max(1.0);
        let bell = 0.5 * (1.0 + (PI * d).cos());
        1.0 + (max_s - 1.0) * self.hover_blend * bell
    }

    pub fn compute_layout(&self) -> DockLayout {
        let s = self.dpi_scale;
        let base_icon = (self.config.appearance.icon_size as f32) * s;
        let max_scale = if self.config.appearance.hover_zoom_enabled {
            self.config.appearance.hover_scale.max(1.0)
        } else {
            1.0
        };
        let max_icon = base_icon * max_scale;
        let spacing = (self.config.appearance.icon_spacing as f32) * s;
        let pad_x = (self.config.appearance.padding_x as f32) * s;
        let pad_y = (self.config.appearance.padding_y as f32) * s;
        let top_margin = 4.0 * s;
        let sep_w = 10.0 * s;
        // Reserve room for 2-line hover label (Name + Note) or drag-remove indicator
        let label_reserve = if self.config.appearance.show_labels {
            52.0 * s
        } else {
            10.0 * s
        };
        let side_margin = 24.0 * s;
        let drag_bottom_reserve = label_reserve.max(58.0 * s) + 32.0 * s;

        let groups = self.config.all_groups();
        let show_bar = self.config.dock.show_group_bar && !groups.is_empty();
        let group_bar_h = if show_bar { 26.0 * s } else { 0.0 };

        let visible = self.visible_item_indices();

        let mut content_w = 0.0f32;
        let mut rest_content_w = 0.0f32;
        for (pos, &idx) in visible.iter().enumerate() {
            if pos > 0 {
                content_w += spacing;
                rest_content_w += spacing;
            }
            if self.config.items[idx].kind == ItemKind::Separator {
                content_w += sep_w;
                rest_content_w += sep_w;
            } else {
                let sc = self.scales.get(idx).copied().unwrap_or(1.0);
                content_w += base_icon * sc;
                rest_content_w += base_icon;
            }
        }
        if visible.is_empty() {
            let empty_w = 210.0 * s;
            content_w = empty_w;
            rest_content_w = empty_w;
        }

        // Compute group tabs width so window is wide enough for tabs even with few items
        let tab_h = 20.0 * s;
        let tab_gap = 6.0 * s;
        let mut tab_widths = Vec::new();
        let mut total_tabs_w = 0.0f32;
        if show_bar {
            let all_w = estimate_tab_width("全部", s);
            tab_widths.push((String::new(), "全部".to_string(), all_w));
            total_tabs_w += all_w;
            for g in &groups {
                let tw = estimate_tab_width(g, s);
                tab_widths.push((g.clone(), g.clone(), tw));
                total_tabs_w += tab_gap + tw;
            }
        }

        let zoom_extra_w = if !visible.is_empty() && self.config.appearance.hover_zoom_enabled {
            base_icon * (max_scale - 1.0) * 2.8
        } else {
            0.0
        };
        let max_content_w = (rest_content_w + zoom_extra_w).max(total_tabs_w);

        let shelf_w = content_w + pad_x * 2.0;
        let shelf_h = base_icon + pad_y * 2.0;

        let (ml, mt, mr, _mb) = self.monitor_rect;
        let mon_w = (mr - ml).max(400);

        let win_w = ((max_content_w + pad_x * 2.0 + side_margin * 2.0).ceil() as i32)
            .max((300.0 * s) as i32)
            .min(mon_w);
        let win_h = ((top_margin + group_bar_h + pad_y * 2.0 + max_icon + drag_bottom_reserve)
            .ceil() as i32)
            .max((140.0 * s) as i32);

        let win_x = ml + (mon_w - win_w) / 2;
        let win_y = mt;

        let shelf_x = (win_w as f32 - shelf_w) * 0.5;
        let shelf_y = top_margin + group_bar_h;

        let p = self.slide_progress.clamp(0.0, 1.0);
        let eased = match self.hide_state {
            HideState::Hiding { .. } => ease_in_out_cubic(p),
            _ => ease_out_quint(p),
        };
        let hidden_travel = top_margin + group_bar_h + shelf_h + 12.0 * s;
        let y_offset = -hidden_travel * (1.0 - eased);

        let slide_alpha = if p <= 0.005 || p >= 0.995 {
            255
        } else {
            ((p * 1.45).clamp(0.0, 1.0) * 255.0).round() as u8
        };

        let mut group_tabs = Vec::with_capacity(tab_widths.len());
        if !tab_widths.is_empty() {
            let mut tx = (win_w as f32 - total_tabs_w) * 0.5;
            let ty = top_margin + (group_bar_h - tab_h) * 0.5;
            for (name, label, tw) in tab_widths {
                let active = self.config.dock.active_group.trim() == name;
                group_tabs.push(GroupTabRect {
                    name,
                    label,
                    x: tx,
                    y: ty,
                    width: tw,
                    height: tab_h,
                    active,
                });
                tx += tw + tab_gap;
            }
        }

        let mut slots = Vec::with_capacity(visible.len());
        let mut cursor_x = shelf_x + pad_x;
        for &idx in &visible {
            let item = &self.config.items[idx];
            if item.kind == ItemKind::Separator {
                slots.push(SlotLayout {
                    item_index: idx,
                    x: cursor_x,
                    y: shelf_y + pad_y + base_icon * 0.14,
                    width: sep_w,
                    height: base_icon * 0.72,
                });
                cursor_x += sep_w + spacing;
            } else {
                let sc = self.scales.get(idx).copied().unwrap_or(1.0);
                let sz = base_icon * sc;
                slots.push(SlotLayout {
                    item_index: idx,
                    x: cursor_x,
                    y: shelf_y + pad_y,
                    width: sz,
                    height: sz,
                });
                cursor_x += sz + spacing;
            }
        }

        let trigger_w = (rest_content_w + pad_x * 2.0)
            .max(total_tabs_w + pad_x * 2.0)
            .max(200.0 * s)
            .min(win_w as f32);
        let trigger_h = (self.config.dock.trigger_height as f32 * s).max(3.0);

        DockLayout {
            win_x,
            win_y,
            win_w,
            win_h,
            shelf_x,
            shelf_y,
            shelf_w,
            shelf_h,
            group_tabs,
            slots,
            base_icon,
            max_icon,
            y_offset,
            slide_alpha,
            trigger_w,
            trigger_h,
        }
    }

    pub fn hit_test_group_tab(
        &self,
        layout: &DockLayout,
        local_x: f32,
        local_y: f32,
    ) -> Option<String> {
        if self.slide_progress < 0.2 {
            return None;
        }
        for tab in &layout.group_tabs {
            let ty = tab.y + layout.y_offset;
            if local_x >= tab.x
                && local_x <= tab.x + tab.width
                && local_y >= ty - 2.0
                && local_y <= ty + tab.height + 2.0
            {
                return Some(tab.name.clone());
            }
        }
        None
    }

    pub fn hit_test_slot(&self, layout: &DockLayout, local_x: f32, local_y: f32) -> Option<usize> {
        if self.slide_progress < 0.2 {
            return None;
        }
        for slot in &layout.slots {
            let sy = slot.y + layout.y_offset;
            let pad = 3.0 * self.dpi_scale;
            if local_x >= slot.x - pad
                && local_x <= slot.x + slot.width + pad
                && local_y >= sy - pad
                && local_y <= sy + slot.height + pad
            {
                return Some(slot.item_index);
            }
        }
        None
    }

    pub fn insertion_index_for_x(&self, layout: &DockLayout, local_x: f32) -> usize {
        for slot in &layout.slots {
            let center = slot.x + slot.width * 0.5;
            if local_x < center {
                return slot.item_index;
            }
        }
        if let Some(last) = layout.slots.last() {
            last.item_index + 1
        } else {
            self.config.items.len()
        }
    }

    pub fn drag_remove_threshold_px(&self) -> f32 {
        DRAG_REMOVE_OFFSET_PX * self.dpi_scale
    }

    pub fn should_remove_at_y(&self, layout: &DockLayout, local_y: f32) -> bool {
        let shelf_bottom = layout.shelf_y + layout.shelf_h + layout.y_offset;
        local_y > shelf_bottom + self.drag_remove_threshold_px()
    }

    pub fn is_cursor_in_trigger_zone(
        &self,
        layout: &DockLayout,
        screen_x: i32,
        screen_y: i32,
    ) -> bool {
        let trigger_left = layout.win_x + ((layout.win_w as f32 - layout.trigger_w) * 0.5) as i32;
        let trigger_right = trigger_left + layout.trigger_w.ceil() as i32;
        let trigger_bottom = layout.win_y + layout.trigger_h.ceil() as i32;
        screen_x >= trigger_left
            && screen_x <= trigger_right
            && screen_y >= layout.win_y
            && screen_y <= trigger_bottom
    }

    pub fn is_cursor_over_active_dock(
        &self,
        layout: &DockLayout,
        screen_x: i32,
        screen_y: i32,
    ) -> bool {
        let lx = (screen_x - layout.win_x) as f32;
        let ly = (screen_y - layout.win_y) as f32;
        let margin = 16.0 * self.dpi_scale;
        let bottom_ext = if self.hovered_index.is_some() {
            layout.max_icon - layout.base_icon + 28.0 * self.dpi_scale
        } else {
            16.0 * self.dpi_scale
        };
        let min_x = layout
            .group_tabs
            .first()
            .map_or(layout.shelf_x, |t| t.x.min(layout.shelf_x));
        let max_x = layout
            .group_tabs
            .last()
            .map_or(layout.shelf_x + layout.shelf_w, |t| {
                (t.x + t.width).max(layout.shelf_x + layout.shelf_w)
            });
        lx >= min_x - margin
            && lx <= max_x + margin
            && ly >= 0.0
            && ly <= layout.shelf_y + layout.shelf_h + layout.y_offset + bottom_ext
    }

    pub fn update_hover(&mut self, local_x: Option<f32>, local_y: Option<f32>) {
        let layout = self.compute_layout();
        self.hover_x = local_x;
        if let Some(hx) = local_x {
            if self.smooth_hover_x.is_none() {
                self.smooth_hover_x = Some(hx);
            }
        }
        self.hovered_index = match (local_x, local_y) {
            (Some(lx), Some(ly)) => self
                .hit_test_slot(&layout, lx, ly)
                .filter(|&idx| self.config.items[idx].kind == ItemKind::App),
            _ => None,
        };
    }

    pub fn tick(&mut self, now_sec: f64, now_ms: u64) -> TickResult {
        let dt = if self.last_tick_sec <= 0.0 {
            0.016
        } else {
            (now_sec - self.last_tick_sec).clamp(0.001, 0.05) as f32
        };
        self.last_tick_sec = now_sec;

        let mut needs_redraw = false;
        let mut keep_animating = false;
        let mut just_settled_hidden = false;

        let anim_speed = 1000.0 / (self.config.dock.anim_ms.max(40) as f32);
        match self.hide_state {
            HideState::Showing => {
                let prev = self.slide_progress;
                self.slide_progress = (self.slide_progress + dt * anim_speed).min(1.0);
                if (self.slide_progress - prev).abs() > 0.0004 {
                    needs_redraw = true;
                }
                if self.slide_progress >= 0.999 {
                    self.slide_progress = 1.0;
                    self.hide_state = HideState::Visible;
                } else {
                    keep_animating = true;
                }
            }
            HideState::Hiding { since_ms } => {
                if !self.config.dock.auto_hide {
                    self.hide_state = HideState::Visible;
                    self.slide_progress = 1.0;
                    needs_redraw = true;
                } else if now_ms.saturating_sub(since_ms) >= self.config.dock.hide_delay_ms as u64 {
                    let prev = self.slide_progress;
                    self.slide_progress = (self.slide_progress - dt * anim_speed * 1.1).max(0.0);
                    if (self.slide_progress - prev).abs() > 0.0004 {
                        needs_redraw = true;
                    }
                    if self.slide_progress <= 0.001 {
                        self.slide_progress = 0.0;
                        self.hide_state = HideState::Hidden;
                        self.hover_x = None;
                        self.smooth_hover_x = None;
                        self.hover_blend = 0.0;
                        self.hovered_index = None;
                        just_settled_hidden = true;
                    } else {
                        keep_animating = true;
                    }
                } else {
                    keep_animating = true;
                }
            }
            HideState::Hidden | HideState::Visible => {}
        }

        let drag_active = self.drag_state.as_ref().is_some_and(|d| d.active);
        let target_blend =
            if self.hover_x.is_some() && !drag_active && self.config.appearance.hover_zoom_enabled {
                1.0
            } else {
                0.0
            };
        let blend_alpha = 1.0 - (-16.0 * dt).exp();
        let next_blend = self.hover_blend + (target_blend - self.hover_blend) * blend_alpha;
        if (next_blend - self.hover_blend).abs() > 0.001 {
            self.hover_blend = next_blend;
            keep_animating = true;
        } else {
            self.hover_blend = target_blend;
        }

        if let Some(tx) = self.hover_x {
            let x_alpha = 1.0 - (-28.0 * dt).exp();
            let curr = self.smooth_hover_x.unwrap_or(tx);
            let next = curr + (tx - curr) * x_alpha;
            if (next - curr).abs() > 0.15 {
                self.smooth_hover_x = Some(next);
                keep_animating = true;
            } else {
                self.smooth_hover_x = Some(tx);
            }
        } else if self.hover_blend <= 0.002 {
            self.smooth_hover_x = None;
        }

        let layout_snapshot = self.compute_layout();
        let visible = self.visible_item_indices();
        let rest_centers = self.compute_rest_centers(layout_snapshot.win_w, &visible);
        let scale_alpha = 1.0 - (-18.0 * dt).exp();
        for (pos, &idx) in visible.iter().enumerate() {
            let target = if self.config.items[idx].kind == ItemKind::Separator {
                1.0
            } else {
                self.compute_target_scale(rest_centers[pos], self.smooth_hover_x)
            };
            let current = self.scales[idx];
            let next = current + (target - current) * scale_alpha;
            if (next - current).abs() > 0.0008 {
                self.scales[idx] = next;
                needs_redraw = true;
                keep_animating = true;
            } else if (target - current).abs() > 0.0002 {
                self.scales[idx] = target;
                needs_redraw = true;
            }
        }

        for b in &mut self.bounces {
            if *b > 0.0 {
                *b = (*b - dt * 2.5).max(0.0);
                needs_redraw = true;
                if *b > 0.0 {
                    keep_animating = true;
                }
            }
        }

        TickResult {
            needs_redraw,
            keep_animating,
            just_settled_hidden,
        }
    }

    pub fn bounce_offset_px(&self, index: usize) -> f32 {
        let t = self.bounces.get(index).copied().unwrap_or(0.0);
        if t <= 0.0 {
            return 0.0;
        }
        let phase = 1.0 - t;
        (phase * PI * 2.0).sin().abs() * t * 14.0 * self.dpi_scale
    }
}

fn estimate_tab_width(label: &str, dpi_scale: f32) -> f32 {
    let visual_units: f32 = label
        .chars()
        .map(|c| if c.is_ascii() { 7.2 } else { 12.6 })
        .sum();
    (visual_units + 20.0).max(46.0) * dpi_scale
}

pub fn ease_out_quint(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u * u * u
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_runtime() -> DockRuntime {
        let mut cfg = AppConfig::default_starter();
        cfg.dock.auto_hide = true;
        cfg.dock.hide_delay_ms = 200;
        cfg.dock.anim_ms = 100;
        let count = cfg.items.len();
        DockRuntime {
            config: cfg,
            icons: vec![None; count],
            scales: vec![1.0; count],
            bounces: vec![0.0; count],
            hide_state: HideState::Hidden,
            slide_progress: 0.0,
            hover_x: None,
            smooth_hover_x: None,
            hover_blend: 0.0,
            hovered_index: None,
            drag_state: None,
            dpi_scale: 1.0,
            menu_open: false,
            hotkey_pinned: false,
            memory_trimmed: false,
            monitor_rect: (0, 0, 1920, 1080),
            last_tick_sec: 0.0,
        }
    }

    #[test]
    fn cosine_magnification_peaks_at_cursor_and_clamps_to_one() {
        let mut rt = test_runtime();
        rt.hover_blend = 1.0;
        let center = rt.compute_target_scale(500.0, Some(500.0));
        let near = rt.compute_target_scale(540.0, Some(500.0));
        let far = rt.compute_target_scale(900.0, Some(500.0));
        assert!((center - rt.config.appearance.hover_scale).abs() < 0.001);
        assert!(near > 1.0 && near < center);
        assert!((far - 1.0).abs() < 0.001);

        rt.config.appearance.hover_zoom_enabled = false;
        assert!((rt.compute_target_scale(500.0, Some(500.0)) - 1.0).abs() < 0.001);
    }

    #[test]
    fn window_width_stays_constant_during_magnification() {
        let mut rt = test_runtime();
        rt.slide_progress = 1.0;
        rt.hide_state = HideState::Visible;
        let w_rest = rt.compute_layout().win_w;
        rt.scales = vec![1.5; rt.config.items.len()];
        let w_zoom = rt.compute_layout().win_w;
        assert_eq!(w_rest, w_zoom);
    }

    #[test]
    fn auto_hide_state_transitions_properly() {
        let mut rt = test_runtime();
        assert_eq!(rt.hide_state, HideState::Hidden);

        rt.show();
        assert_eq!(rt.hide_state, HideState::Showing);
        for step in 1..=12 {
            rt.tick(step as f64 * 0.025, step * 25);
        }
        assert_eq!(rt.hide_state, HideState::Visible);
        assert!((rt.slide_progress - 1.0).abs() < 0.001);

        rt.start_hide_countdown(300);
        assert!(matches!(rt.hide_state, HideState::Hiding { since_ms: 300 }));
        rt.tick(0.35, 350);
        assert!((rt.slide_progress - 1.0).abs() < 0.001);

        let mut settled = false;
        for step in 1..=24 {
            let ms = 500 + step * 25;
            let res = rt.tick(ms as f64 * 0.001, ms);
            if res.just_settled_hidden {
                settled = true;
            }
        }
        assert!(settled);
        assert_eq!(rt.hide_state, HideState::Hidden);
        assert!((rt.slide_progress - 0.0).abs() < 0.001);
    }

    #[test]
    fn group_filtering_and_cycling_work() {
        let mut rt = test_runtime();
        rt.config.dock.groups = vec!["办公".to_string(), "开发".to_string()];
        rt.config.items[0].group = "办公".to_string();
        rt.config.items[1].group = "开发".to_string();
        rt.slide_progress = 1.0;

        assert_eq!(rt.visible_item_indices().len(), rt.config.items.len());
        assert!(rt.cycle_group(1));
        assert_eq!(rt.config.dock.active_group, "办公");
        assert_eq!(rt.visible_item_indices(), vec![0]);

        let layout = rt.compute_layout();
        assert_eq!(layout.group_tabs.len(), 3);
        let dev_tab = &layout.group_tabs[2];
        assert_eq!(
            rt.hit_test_group_tab(&layout, dev_tab.x + 5.0, dev_tab.y + 5.0),
            Some("开发".to_string())
        );

        assert!(rt.cycle_group(-1));
        assert_eq!(rt.config.dock.active_group, "");

        rt.config.dock.show_group_bar = false;
        assert!(rt.compute_layout().group_tabs.is_empty());
    }

    #[test]
    fn move_and_remove_items_keep_parallel_vectors_synced() {
        let mut rt = test_runtime();
        let orig_len = rt.config.items.len();
        let first_name = rt.config.items[0].name.clone();
        rt.move_item(0, 2);
        assert_eq!(rt.config.items[2].name, first_name);
        assert_eq!(rt.icons.len(), orig_len);
        assert_eq!(rt.scales.len(), orig_len);
        assert_eq!(rt.bounces.len(), orig_len);

        rt.remove_item(2);
        assert_eq!(rt.config.items.len(), orig_len - 1);
        assert_eq!(rt.icons.len(), orig_len - 1);
    }

    #[test]
    fn drag_remove_threshold_triggers_and_removes_item() {
        let mut rt = test_runtime();
        rt.slide_progress = 1.0;
        rt.hide_state = HideState::Visible;
        let layout = rt.compute_layout();
        let shelf_bottom = layout.shelf_y + layout.shelf_h + layout.y_offset;
        assert!(!rt.should_remove_at_y(&layout, shelf_bottom + 10.0));
        assert!(rt.should_remove_at_y(&layout, shelf_bottom + rt.drag_remove_threshold_px() + 1.0));
        let orig = rt.config.items.len();
        assert!(rt.remove_item(0).is_some());
        assert_eq!(rt.config.items.len(), orig - 1);
    }
}
