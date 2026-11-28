//! 主窗口几何记忆（尺寸 + 位置 + 最大化）。
//!
//! 之前窗口尺寸写死在 `setup_windows` 里（1360×860），用户调过的尺寸每次启动都被重置——
//! 这就是「分辨率记忆没了」。这里单独存 `window-state.json`：
//! 不改 settings.json，因为窗口尺寸在拖动时会高频变化，混进用户设置里既噪音又容易误触发
//! 整份设置的读写与校验。
//!
//! 恢复时的安全性（这几条都必须满足，否则宁可用默认尺寸）：
//! 1. 尺寸不得小于 `min_inner_size`（960×620），否则窗口内容会被裁掉；
//! 2. 尺寸不得大于当前显示器可用区域（换到小屏后旧尺寸会顶出屏幕）；
//! 3. 位置必须落在某块显示器内（外接屏拔掉后旧坐标会飞到屏幕外·窗口看不见）；
//! 4. 任何字段缺失/损坏都退回默认值，不阻塞启动。
//!
//! 与开屏眼神归位的关系：归位落点是启动后在前端实测 `.brand-head` 的真实矩形再回传的
//! （`boot:brand-geometry`），窗口尺寸怎么变都不影响，无需在那边做额外适配。

use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime};

/// 默认窗口尺寸（与 tauri 配置/旧写死值一致）
pub const DEFAULT_SIZE: (f64, f64) = (1360.0, 860.0);
/// 最小尺寸（与 `min_inner_size` 一致）
pub const MIN_SIZE: (f64, f64) = (960.0, 620.0);

fn state_path<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    crate::settings::user_data_dir(app).join("window-state.json")
}

/// 读取上次保存的窗口几何。
pub fn load<R: Runtime>(app: &AppHandle<R>) -> Option<Value> {
    let text = std::fs::read_to_string(state_path(app)).ok()?;
    serde_json::from_str::<Value>(&text).ok()
}

/// 计算启动时的初始 inner size：优先用记忆值，并夹到合法区间。
/// 返回值是逻辑像素（Tauri `inner_size` 的口径）。
pub fn initial_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    let saved = load(app);
    let w = saved.as_ref().and_then(|v| v["width"].as_f64());
    let h = saved.as_ref().and_then(|v| v["height"].as_f64());
    let (w, h) = match (w, h) {
        (Some(w), Some(h)) if w >= MIN_SIZE.0 && h >= MIN_SIZE.1 => (w, h),
        _ => DEFAULT_SIZE,
    };
    let saved_position = saved
        .as_ref()
        .and_then(|v| Some((v["x"].as_f64()?, v["y"].as_f64()?)));
    let limits = saved_position
        .and_then(|(x, y)| work_area_at(app, x, y))
        .or_else(|| primary_work_area(app));
    if let Some((max_w, max_h)) = limits {
        return clamp_size(w, h, max_w, max_h);
    }
    (w, h)
}

/// 上次保存的位置（逻辑像素），仅在仍落在某块显示器内时返回。
pub fn initial_position<R: Runtime>(app: &AppHandle<R>) -> Option<(f64, f64)> {
    let saved = load(app)?;
    let x = saved["x"].as_f64()?;
    let y = saved["y"].as_f64()?;
    // 每块显示器都用自己的 scale 换算，Retina 副屏不能套主窗缩放。
    let monitors: Vec<_> = app
        .available_monitors()
        .ok()?
        .iter()
        .map(|m| monitor_rect(m, false))
        .collect();
    position_is_visible(&monitors, x, y).then_some((x, y))
}

/// 窗口建成后用真实缩放重新夹尺寸，并确保外框与至少一块显示器相交。
/// 只校正当前窗口，不写状态文件；保存仍由 `save_now` 负责。
pub fn post_create(window: &tauri::WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        return;
    }
    let Ok(scale) = window.scale_factor() else {
        return;
    };
    let Some(monitor) = window.current_monitor().ok().flatten() else {
        return;
    };
    let work = monitor_rect(&monitor, true);
    let Ok(inner) = window.inner_size() else {
        return;
    };
    let (w, h) = (inner.width as f64 / scale, inner.height as f64 / scale);
    let (max_w, max_h) = clamp_size(w, h, work.width, work.height);
    if (max_w - w).abs() > f64::EPSILON || (max_h - h).abs() > f64::EPSILON {
        let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(max_w, max_h)));
    }

    let Ok(position) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.outer_size() else {
        return;
    };
    let bounds = Rect::from_physical(position.x, position.y, size.width, size.height, scale);
    let monitors = window.app_handle().available_monitors().unwrap_or_default();
    let visible = monitors
        .iter()
        .map(|m| monitor_rect(m, false))
        .any(|m| m.intersects(&bounds));
    if !visible {
        let (x, y) = centered_position(bounds, work);
        let _ = window.set_position(tauri::LogicalPosition::new(x, y));
    }
}

/// 上次是否最大化
pub fn initial_maximized<R: Runtime>(app: &AppHandle<R>) -> bool {
    load(app)
        .as_ref()
        .and_then(|v| v["maximized"].as_bool())
        .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    /// 显示器 API 返回物理像素；先按该显示器自身缩放换算为逻辑矩形。
    fn from_physical(x: i32, y: i32, width: u32, height: u32, scale: f64) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        Self {
            x: x as f64 / scale,
            y: y as f64 / scale,
            width: width as f64 / scale,
            height: height as f64 / scale,
        }
    }

    fn contains_point(&self, x: f64, y: f64, tolerance: f64) -> bool {
        x >= self.x - tolerance
            && y >= self.y - tolerance
            && x <= self.x + self.width + tolerance
            && y <= self.y + self.height + tolerance
    }

    fn intersects(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

fn monitor_rect(m: &tauri::Monitor, work_area: bool) -> Rect {
    let scale = m.scale_factor();
    let (position, size) = if work_area {
        let area = m.work_area();
        (area.position, area.size)
    } else {
        (*m.position(), *m.size())
    };
    Rect::from_physical(position.x, position.y, size.width, size.height, scale)
}

/// 位置校验：必须与某块显示器的矩形有交集，否则窗口会跑到看不见的地方。
fn position_is_visible(monitors: &[Rect], x: f64, y: f64) -> bool {
    // 留一点逻辑像素容差，允许标题栏刚好压在边缘。
    monitors.iter().any(|m| m.contains_point(x, y, 120.0))
}

fn clamp_size(w: f64, h: f64, max_w: f64, max_h: f64) -> (f64, f64) {
    (
        w.max(MIN_SIZE.0).min(max_w.max(MIN_SIZE.0)),
        h.max(MIN_SIZE.1).min(max_h.max(MIN_SIZE.1)),
    )
}

fn centered_position(bounds: Rect, work: Rect) -> (f64, f64) {
    let max_x = (work.x + work.width - bounds.width).max(work.x);
    let max_y = (work.y + work.height - bounds.height).max(work.y);
    let x = (work.x + (work.width - bounds.width) / 2.0)
        .max(work.x)
        .min(max_x);
    let y = (work.y + (work.height - bounds.height) / 2.0)
        .max(work.y)
        .min(max_y);
    (x, y)
}

/// 主显示器可用区域（逻辑像素）
fn primary_work_area<R: Runtime>(app: &AppHandle<R>) -> Option<(f64, f64)> {
    let m = app.primary_monitor().ok()??;
    let work = monitor_rect(&m, true);
    Some((work.width, work.height))
}

fn work_area_at<R: Runtime>(app: &AppHandle<R>, x: f64, y: f64) -> Option<(f64, f64)> {
    let monitors = app.available_monitors().ok()?;
    monitors
        .iter()
        .map(|m| monitor_rect(m, true))
        .find(|work| work.contains_point(x, y, 120.0))
        .map(|work| (work.width, work.height))
}

/// 把当前窗口几何写盘。`scheduled` 防抖：拖动/缩放会连续触发，避免每帧都写文件。
pub fn save_now(window: &tauri::WebviewWindow) {
    let Ok(scale) = window.scale_factor() else { return };
    let maximized = window.is_maximized().unwrap_or(false);
    // 最大化时 inner_size 是屏幕大小；记「还原后」的尺寸更有用，
    // 但 Tauri 没有直接读数——最大化时只更新 maximized 标志，保留旧尺寸。
    let (w, h) = if maximized {
        let old = load(window.app_handle());
        match (
            old.as_ref().and_then(|v| v["width"].as_f64()),
            old.as_ref().and_then(|v| v["height"].as_f64()),
        ) {
            (Some(w), Some(h)) => (w, h),
            _ => DEFAULT_SIZE,
        }
    } else {
        match window.inner_size() {
            Ok(s) => (s.width as f64 / scale, s.height as f64 / scale),
            Err(_) => return,
        }
    };
    // 位置：最大化时不覆盖（还原后才有意义），否则记当前外框位置
    let pos = if maximized {
        load(window.app_handle())
            .and_then(|v| Some((v["x"].as_f64()?, v["y"].as_f64()?)))
    } else {
        window
            .outer_position()
            .ok()
            .map(|p| (p.x as f64 / scale, p.y as f64 / scale))
    };

    let payload = json!({
        "width": w.round(),
        "height": h.round(),
        "x": pos.map(|p| p.0.round()),
        "y": pos.map(|p| p.1.round()),
        "maximized": maximized,
        "savedAt": chrono::Utc::now().to_rfc3339(),
    });
    let path = state_path(window.app_handle());
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // 写失败静默：窗口几何记不住不该影响用户使用
    let _ = std::fs::write(&path, serde_json::to_string_pretty(&payload).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retina_secondary_negative_coordinates_use_its_own_scale() {
        let primary = Rect::from_physical(0, 0, 3840, 2160, 1.0);
        let secondary = Rect::from_physical(-1920, 0, 1920, 1080, 2.0);
        let monitors = [primary, secondary];

        assert_eq!(secondary.x, -960.0);
        assert_eq!(secondary.width, 960.0);
        assert_eq!(secondary.height, 540.0);
        assert!(position_is_visible(&monitors, -500.0, 100.0));
        // 用主屏 scale=1 会把 -1200 当成物理坐标误判为可见。
        assert!(!position_is_visible(&monitors, -1200.0, 100.0));
    }

    #[test]
    fn position_validation_uses_each_monitors_scale() {
        let primary = Rect::from_physical(0, 0, 3840, 2160, 1.0);
        let retina_right = Rect::from_physical(7680, 0, 2560, 1440, 2.0);
        let monitors = [primary, retina_right];

        assert_eq!(retina_right.x, 3840.0);
        assert_eq!(retina_right.width, 1280.0);
        assert!(position_is_visible(&monitors, 3900.0, 200.0));
        assert!(!position_is_visible(&monitors, 5300.0, 200.0));
    }

    #[test]
    fn size_clamp_uses_logical_work_area_and_minimum() {
        let retina_work = Rect::from_physical(0, 0, 3840, 2160, 2.0);

        assert_eq!(
            clamp_size(3000.0, 1400.0, retina_work.width, retina_work.height),
            (1920.0, 1080.0)
        );
        assert_eq!(
            clamp_size(500.0, 400.0, retina_work.width, retina_work.height),
            MIN_SIZE
        );
    }

    #[test]
    fn offscreen_window_is_centered_on_retina_work_area() {
        let work = Rect::from_physical(-2880, 0, 2880, 1800, 2.0);
        let bounds = Rect {
            x: -5000.0,
            y: -1000.0,
            width: 1360.0,
            height: 860.0,
        };

        assert!(!work.intersects(&bounds));
        assert_eq!(centered_position(bounds, work), (-1400.0, 20.0));
        let corrected = Rect {
            x: -1400.0,
            y: 20.0,
            ..bounds
        };
        assert!(work.intersects(&corrected));
    }
}
