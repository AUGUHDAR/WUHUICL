//! 启动门：复刻 shared/startup.ts 的 StartupGate 与 startupSplash.ts 的编排。
//!
//! 状态流：splash ready → 显示玻璃层并推送 boot:state；
//! 主渲染层逐阶段上报 boot:stage → 全部完成且 renderer-ready 且 painted 且 assembled → reveal。

use super::AppState;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandGeometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 主界面在双 RAF 后上报，此时尚未 renderer-ready，一定先于 reveal。
pub fn brand_geometry(app: &AppHandle, value: serde_json::Value) {
    let Ok(rect) = serde_json::from_value::<BrandGeometry>(value) else { return };
    if !rect.x.is_finite() || !rect.y.is_finite() || rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    *app.state::<AppState>().brand_geometry.lock().unwrap() = Some(rect);
}

/// 物理像素统一跨显示器/混合 DPI；macOS 原生标题栏也用 inner_position 而不是 outer。
fn reveal_target(app: &AppHandle) -> Option<BrandGeometry> {
    let rect = *app.state::<AppState>().brand_geometry.lock().unwrap();
    let main = app.get_webview_window("main")?;
    let splash = app.get_webview_window("splash")?;
    let main_scale = main.scale_factor().ok()?;
    let splash_scale = splash.scale_factor().ok()?;
    // 隐藏窗口在部分平台上取不到 inner_position，退回 outer_position（Windows 主窗无边框，两者一致）。
    let main_origin = main
        .inner_position()
        .or_else(|_| main.outer_position())
        .ok()?;
    let splash_origin = splash
        .inner_position()
        .or_else(|_| splash.outer_position())
        .ok()?;
    let rect = match rect {
        Some(rect) => rect,
        None => {
            gate_log(app, "reveal: 主界面未上报头像矩形，退化为中央停住");
            return None;
        }
    };
    let size = rect.width.min(rect.height);
    let target = BrandGeometry {
        x: (main_origin.x - splash_origin.x) as f64 / splash_scale
            + (rect.x + (rect.width - size) / 2.0) * main_scale / splash_scale,
        y: (main_origin.y - splash_origin.y) as f64 / splash_scale
            + (rect.y + (rect.height - size) / 2.0) * main_scale / splash_scale,
        width: size * main_scale / splash_scale,
        height: size * main_scale / splash_scale,
    };
    gate_log(
        app,
        &format!(
            "reveal: main_origin={:?},{:?} splash_origin={:?},{:?} scale={main_scale}/{splash_scale} rect={},{},{},{} -> target={:.1},{:.1},{:.1}",
            main_origin.x, main_origin.y, splash_origin.x, splash_origin.y,
            rect.x, rect.y, rect.width, rect.height, target.x, target.y, target.width
        ),
    );
    Some(target)
}

/// 启动/归位诊断日志：只写 user_data/logs/splash.log，便于复现定位问题。
fn gate_log(app: &AppHandle, message: &str) {
    use std::io::Write;
    let path = crate::settings::user_data_dir(app)
        .join("logs")
        .join("splash.log");
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            file,
            "[{}] {}",
            chrono::Local::now().format("%H:%M:%S%.3f"),
            message
        );
    }
}

pub const BOOT_STAGES: [&str; 5] = ["settings", "accounts", "instances", "assets", "paint"];

#[derive(Default)]
pub struct BootGate {
    completed: Vec<String>,
    painted: bool,
    renderer_ready: bool,
    assembled: bool,
    revealed: bool,
}

impl BootGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state(&self) -> serde_json::Value {
        json!({
            "completed": self.completed,
            "ready": self.painted && self.renderer_ready
        })
    }

    pub fn can_reveal(&self) -> bool {
        self.painted && self.renderer_ready && self.assembled
    }
}

fn publish(app: &AppHandle) {
    if let Some(splash) = app.get_webview_window("splash") {
        let state = {
            let st = app.state::<AppState>();
            let gate = st.gate.lock().unwrap();
            gate.state()
        };
        let _ = splash.emit_to("splash", "boot:state", state);
    }
}

pub fn set_painted(app: &AppHandle) {
    {
        let st = app.state::<AppState>();
        let mut gate = st.gate.lock().unwrap();
        gate.painted = true;
    }
    publish(app);
    try_reveal(app);
}

/// 主渲染层 boot:stage 上报（原版只认 BOOT_STAGES 内的阶段）
pub fn stage(app: &AppHandle, stage: &str) {
    if !BOOT_STAGES.contains(&stage) {
        return;
    }
    {
        let st = app.state::<AppState>();
        let mut gate = st.gate.lock().unwrap();
        if !gate.completed.iter().any(|s| s == stage) {
            gate.completed.push(stage.to_string());
        }
    }
    publish(app);
}

/// 主渲染层就绪（boot:renderer-ready）
pub fn renderer_ready(app: &AppHandle) {
    {
        let st = app.state::<AppState>();
        let mut gate = st.gate.lock().unwrap();
        gate.renderer_ready = true;
    }
    publish(app);
    try_reveal(app);
}

/// 闪屏动画装配完成（boot:assembled）
pub fn assembled(app: &AppHandle) {
    {
        let st = app.state::<AppState>();
        let mut gate = st.gate.lock().unwrap();
        gate.assembled = true;
    }
    try_reveal(app);
}

fn try_reveal(app: &AppHandle) {
    let can = {
        let st = app.state::<AppState>();
        let gate = st.gate.lock().unwrap();
        gate.can_reveal()
    };
    if !can {
        return;
    }
    let first = {
        let st = app.state::<AppState>();
        let mut gate = st.gate.lock().unwrap();
        if gate.revealed {
            false
        } else {
            gate.revealed = true;
            true
        }
    };
    if !first {
        return;
    }
    // 顺序很重要：先把主窗显示出来（它在闪屏下方），确认可见并合成完毕，
    // 再让闪屏带着头像飞过去，交接那一帧两者重合。
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
        // tao 的 set_visible 会经 apply_diff 把 WS_CAPTION/WS_SYSMENU 写回，显示后补一次无边框复位
        crate::windowctl::schedule_frameless(app);
        for _ in 0..40 {
            if main.is_visible().unwrap_or(false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // 这里以前调 resync_webview_surface（+1px → 60ms → -1px）：那是两次真实 resize，
        // 每次都让主窗重绘一遍，观感就是"闪两下"。
        // 主窗刚 show，合成层偏移在闪屏还盖着的时候看不出来；
        // 而闪屏关闭后主窗已稳定，所以这里直接跳过抖动，一次都不做。
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    if let Some(splash) = app.get_webview_window("splash") {
        let target = reveal_target(app);
        let _ = splash.emit_to("splash", "boot:reveal", json!({ "target": target }));
        // 只兜底清理：闪屏动画正常会自己发 boot:finished。
        // 这个超时必须大于"归位飞行 + 加载卡抛起/弹跳/停留/淡出"的整段演出，
        // 否则卡片还没淡完窗口就被关掉，看起来就是"突然消失"。
        // 前端 FALL_LINGER_MS 约 5.8s，飞行最多 2.2s，这里留到 12s。
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(12_000));
            if let Some(s) = handle.get_webview_window("splash") {
                let _ = s.close();
            }
        });
    }
}

/// 闪屏动画完成（boot:finished）：销毁闪屏窗口
pub fn finish(app: &AppHandle) {
    let _ = app.emit_to("main", "boot:finished", ());
    if let Some(splash) = app.get_webview_window("splash") {
        let _ = splash.close();
    }
}

/// 闪屏失败（boot:splash-failed）：直接销毁并揭示主窗（动画失败不阻断启动）
pub fn splash_failed(app: &AppHandle) {
    finish(app);
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
    }
}

/// 启动看门狗：原版渲染层失败会走 animationFailure 兜底；
/// 这里等价——主窗 45s 未就绪则强制揭示（加载失败时用户至少能看到界面状态）。
pub fn arm_watchdog(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        for _ in 0..45 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            {
                let st = handle.state::<AppState>();
                if st.gate.lock().unwrap().revealed {
                    return;
                }
            }
        }
        if let Some(main) = handle.get_webview_window("main") {
            let _ = main.show();
            let _ = main.set_focus();
        }
        if let Some(splash) = handle.get_webview_window("splash") {
            let _ = splash.close();
        }
    });
}

/// 飞行期间把闪屏窗口收缩到头像所在矩形。
/// 全屏闪屏在 WebView2 上无法“透出下层主窗”，只会盖住它（观感是飞到位置后界面才闪出来），
/// 所以归位必须让窗口本身跟着缩小，露出主界面。
static SPLASH_ORIGIN: std::sync::Mutex<Option<(i32, i32)>> = std::sync::Mutex::new(None);

pub fn splash_shrink(app: &AppHandle, value: &serde_json::Value) {
    let Some(splash) = app.get_webview_window("splash") else { return };
    let num = |k: &str| value.get(k).and_then(|v| v.as_f64());
    let (Some(x), Some(y), Some(w), Some(h)) = (num("x"), num("y"), num("width"), num("height")) else {
        return;
    };
    if !(x.is_finite() && y.is_finite() && w > 0.0 && h > 0.0) {
        return;
    }
    let scale = splash.scale_factor().unwrap_or(1.0);
    // 第一次调用时记住全屏原点，之后所有收缩都相对这个原点计算，
    // 否则窗口越缩越往右下漂。
    let origin = {
        let mut slot = SPLASH_ORIGIN.lock().unwrap();
        *slot.get_or_insert_with(|| {
            splash
                .inner_position()
                .or_else(|_| splash.outer_position())
                .map(|p| (p.x, p.y))
                .unwrap_or((0, 0))
        })
    };
    let _ = splash.set_position(tauri::PhysicalPosition::new(
        origin.0 + (x * scale).round() as i32,
        origin.1 + (y * scale).round() as i32,
    ));
    let _ = splash.set_size(tauri::PhysicalSize::new(
        (w * scale).round().max(1.0) as u32,
        (h * scale).round().max(1.0) as u32,
    ));
}

/// 闪屏窗口就绪（boot:splash-ready）：显示玻璃层并立即推送一次状态
pub fn splash_ready(app: &AppHandle) {
    if let Some(splash) = app.get_webview_window("splash") {
        // 顺序关键：先去掉 DWM 圆角/描边，再 show。
        // 反过来做的话，窗口会先带着 Windows 11 默认的圆角边框出现在屏幕上
        // （前几十毫秒能看到一圈透明框），再被后面的调用抹掉。
        crate::windowctl::ensure_borderless(&splash);
        let _ = splash.show();
        #[cfg(desktop)]
        let _ = splash.set_always_on_top(true);
        // show 之后系统还会再套一次窗口样式，补两次压住；间隔取短，尽量赶在首帧之前。
        crate::windowctl::ensure_borderless(&splash);
        let handle = splash.clone();
        std::thread::spawn(move || {
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_millis(45));
                crate::windowctl::ensure_borderless(&handle);
            }
        });
        publish(app);
    }
}

/// 多显示器混合 DPI 下 WebView2 合成层会沿用窗口落位前的旧偏移（窗口本体与
/// 子窗口矩形都对，唯独内容整体错位，窗口左侧露出一条透出壁纸的缝；任何一次
/// 真实 resize 都会自愈）。闪屏从不 resize、窗口化的主窗也未必有，所以 show
/// 之后强制一次 +1px → 60ms → -1px 的尺寸抖动：中间隔一拍是为了让 +1 那次
/// 真正走完一次异步合成，否则两笔 SetBounds 会被合并成净零。
fn resync_webview_surface(win: &tauri::WebviewWindow) {
    let Ok(sz) = win.inner_size() else {
        return;
    };
    let _ = win.set_size(tauri::PhysicalSize::new(sz.width + 1, sz.height));
    let handle = win.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let _ = handle.set_size(tauri::PhysicalSize::new(sz.width, sz.height));
    });
}
