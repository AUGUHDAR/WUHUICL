//! 启动显示门：主窗默认隐藏，等主渲染层在 DOM 内挂好骨架覆盖层、画出空框架首帧后
//! 发 `boot:shell-ready`，这里再把主窗显示出来。
//! 骨架与真实界面共用同一个窗口、同一视口，不再有第二个闪屏窗口，交接没有跨窗口错位。

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

static SHOWN: AtomicBool = AtomicBool::new(false);

fn show_main(app: &AppHandle) {
    let Some(main) = app.get_webview_window("main") else {
        return;
    };
    if main.is_visible().unwrap_or(false) {
        return;
    }
    let _ = main.show();
    let _ = main.set_focus();
    // tao 的 set_visible 会经 apply_diff 把 WS_CAPTION/WS_SYSMENU 写回，显示后补一次无边框复位
    crate::windowctl::schedule_frameless(app);
}

/// 主渲染层已挂好骨架首帧（boot:shell-ready）：显示主窗口。
pub fn shell_ready(app: &AppHandle) {
    if SHOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    show_main(app);
}

/// 启动看门狗：渲染层异常迟迟没发 shell-ready 时，10s 后兜底显示主窗。
pub fn arm_watchdog(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if SHOWN.load(Ordering::SeqCst) {
                return;
            }
        }
        if SHOWN.swap(true, Ordering::SeqCst) {
            return;
        }
        show_main(&handle);
    });
}