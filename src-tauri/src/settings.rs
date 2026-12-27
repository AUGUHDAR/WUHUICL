//! 设置持久化：userData/settings.json（对应原版 core/settings.ts）。
//!
//! 策略与原版一致：默认值 JSON（镜像 defaults()）+ 文件内容浅合并 +
//! 少数字段深合并（resolution/custom/homeLayout/background/launchThumbnail）。

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::Manager;

static CACHE: Mutex<Option<Arc<Value>>> = Mutex::new(None);

/// exe 所在目录（对应 PCL 的 Paths.Base）：Windows 便携化的根。
/// 取不到时回落 %APPDATA%\WUHUICL，保持可用。仅 Windows 使用——
/// macOS/Linux 的应用在 /Applications 或 /usr 下，exe 旁不可写。
#[cfg(windows)]
fn exe_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    // current_exe 可能是临时目录里的短路径/符号链接，规范化成真实位置
    Some(dunce_canonical(&dir))
}

/// 规范化并去掉 `\\?\` 逐字前缀（dunce 的行为）：canonicalize 会把盘符路径
/// 变成 `\\?\D:\...`，直接入库会带进设置与 UI；UNC 前缀还原成 `\\server\share`。
#[cfg(windows)]
fn dunce_canonical(path: &PathBuf) -> PathBuf {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
    let text = canon.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{}", rest));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest.to_string());
    }
    canon
}

/// WUHUICL 启动器数据根。
/// Windows：exe 旁 `WUHUICL\`（PCL 血统，settings/账号/清单缓存跟随 exe 移动）；
/// macOS/Linux/Android：系统应用数据目录（macOS `~/Library/Application Support/com.wuhuicl.app`、
/// Linux `~/.local/share/com.wuhuicl.app`、Android 应用沙箱——移动端打基础的关键一环）。
pub fn user_data_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> PathBuf {
    #[cfg(windows)]
    {
        exe_dir()
            .map(|d| d.join(LAUNCHER_DATA_DIR_NAME))
            .unwrap_or_else(|| {
                app.path()
                    .app_data_dir()
                    .unwrap_or_else(|_| dirs::data_dir().unwrap_or_default().join("WUHUICL"))
            })
    }
    #[cfg(not(windows))]
    {
        app.path()
            .app_data_dir()
            .unwrap_or_else(|_| dirs::data_dir().unwrap_or_default().join("com.wuhuicl.app"))
    }
}

/// 启动器数据文件夹名（Windows exe 旁）
pub const LAUNCHER_DATA_DIR_NAME: &str = "WUHUICL";

/// panic 日志落点（panic hook 没有 AppHandle，单独推算；hook 阶段不允许再 panic，全部静默失败）。
/// Windows：exe 旁 WUHUICL\logs\panic.log；其它平台：应用数据目录 logs\panic.log
pub fn user_data_dir_panic_log() -> std::path::PathBuf {
    #[cfg(windows)]
    let dir = exe_dir()
        .map(|d| d.join(LAUNCHER_DATA_DIR_NAME).join("logs"))
        .unwrap_or_else(std::env::temp_dir);
    #[cfg(not(windows))]
    let dir = dirs::data_dir()
        .map(|d| d.join("com.wuhuicl.app").join("logs"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&dir);
    dir.join("panic.log")
}

/// 旧版数据根（Windows %APPDATA%\com.wuhuicl.app）：一次性迁移的来源。
/// 非 Windows 上与 user_data_dir 同路径，返回 None 即跳过迁移。
fn legacy_user_data_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    let new_dir = user_data_dir(app);
    if same_dir(&dir, &new_dir) {
        None
    } else {
        Some(dir)
    }
}

fn same_dir(a: &PathBuf, b: &PathBuf) -> bool {
    let norm = |p: &PathBuf| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// 游戏根目录默认值。
/// Windows：exe 旁 `.minecraft\`（对应 PCL 首启创建 `Paths.Base & ".minecraft\versions\"`）；
/// macOS/Linux：应用数据目录下 `minecraft\`（用户可在设置里改指已有的 ~/.minecraft 等）；
/// Android：应用沙箱 app_data_dir/minecraft（dirs crate 在 Android 沙箱里算出的
/// XDG 路径不存在，必须走 Tauri app_data_dir；该值由 ensure_exe_side_dirs 提前注入）。
#[cfg(target_os = "android")]
static ANDROID_GAME_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Android 游戏根目录注入点（lib.rs setup 最先调用，先于任何 settings 读取）。
pub fn init_android_game_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(target_os = "android")]
    {
        if let Ok(d) = app.path().app_data_dir() {
            let _ = ANDROID_GAME_DIR.set(d.join("minecraft"));
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
    }
}

pub fn default_game_dir() -> PathBuf {
    #[cfg(windows)]
    {
        exe_dir()
            .unwrap_or_else(|| dirs::data_dir().unwrap_or_default())
            .join(".minecraft")
    }
    #[cfg(target_os = "android")]
    {
        ANDROID_GAME_DIR.get().cloned().unwrap_or_else(|| {
            dirs::data_dir()
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".local/share"))
                .join("com.wuhuicl.app")
                .join("minecraft")
        })
    }
    #[cfg(all(not(windows), not(target_os = "android")))]
    {
        dirs::data_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".local/share"))
            .join("com.wuhuicl.app")
            .join("minecraft")
    }
}

/// 旧默认游戏目录集合（%APPDATA%\.wuhuicl / %APPDATA%\.kamucl）：
/// 落盘设置还指向它们时会被改写到新的 exe 旁默认值
fn legacy_game_dirs() -> Vec<PathBuf> {
    let data = dirs::data_dir();
    let mut out = Vec::new();
    if let Some(d) = data {
        out.push(d.join(".wuhuicl"));
        out.push(d.join(".kamucl"));
    }
    out
}

/// 首启建目录 + 旧数据迁移（lib.rs setup 调用，先于任何 settings 读取）：
/// 1) PCL 式目录：exe 旁 `.minecraft\versions\` 与 `WUHUICL\`
/// 2) 旧 %APPDATA%\com.wuhuicl.app 的小文件与子目录一次性搬进 `WUHUICL\`
///    （条件：新目录还没有 settings.json；搬完不删旧目录，失败静默回退）
pub fn ensure_exe_side_dirs<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    init_android_game_dir(app);
    let new_dir = user_data_dir(app);
    let _ = std::fs::create_dir_all(&new_dir);
    let _ = std::fs::create_dir_all(default_game_dir().join("versions"));

    if let Some(old_dir) = legacy_user_data_dir(app) {
        let marker = new_dir.join("settings.json");
        let old_marker = old_dir.join("settings.json");
        if !marker.exists() && old_marker.exists() {
            for name in [
                "settings.json",
                "accounts.json",
                "yggdrasil-providers.json",
                "version_manifest.json",
                "running-game.json",
            ] {
                let from = old_dir.join(name);
                if from.is_file() {
                    let _ = std::fs::copy(&from, new_dir.join(name));
                }
            }
            for sub in ["yggdrasil-metadata", "authlib-injector", "launcher-managed"] {
                let from = old_dir.join(sub);
                if from.is_dir() {
                    let _ = copy_dir_recursive(&from, &new_dir.join(sub));
                }
            }
        }
    }
}

fn copy_dir_recursive(from: &PathBuf, to: &PathBuf) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// WUHUICL 自己的 Entra 应用注册：任何 Entra ID 租户 + 个人 Microsoft 账户，SPA 重定向 http://localhost
const MS_CLIENT_ID: &str = "e692df62-9c0e-497f-99ae-749e26537817";
/// 已退役的 client_id：落盘设置里存着这些的统一迁移到 MS_CLIENT_ID。
/// c36a9fb6… 是原版 shared/types.ts:978 的公共 client_id；ced46a35… 是 2026-10-24 之前社区版自建的注册。
const RETIRED_MS_CLIENT_IDS: &[&str] = &[
    "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb",
    "ced46a35-61d5-434d-8bf7-9dbca71ef616",
];

pub fn settings_file<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> PathBuf {
    user_data_dir(app).join("settings.json")
}

/// 默认眼神帧由代码逐项构造，避免把整份设置塞进过深的 json! 嵌套宏。
/// 序列（用户口述）：盯玩家 → 左眼向左 → 回来 → 右眼向右 → 回来，每帧 500ms。
fn default_gaze() -> Value {
    let frames: Vec<Value> = [
        ("look", false, false, 500), ("left", true, false, 500),
        ("center", false, false, 500), ("right", false, true, 500),
        ("back", false, false, 500),
    ].into_iter().map(|(id, left, right, hold_ms)| {
        let mut frame = serde_json::Map::new();
        frame.insert("id".into(), json!(id));
        frame.insert("left".into(), json!(left));
        frame.insert("right".into(), json!(right));
        frame.insert("holdMs".into(), json!(hold_ms));
        Value::Object(frame)
    }).collect();
    json!({
        "version": 3, "faceKey": "",
        "region": { "x": 0.125, "y": 0.625, "width": 0.75, "height": 0.25 },
        "frames": frames
    })
}

/// 镜像 core/settings.ts defaults()（含 shared/types.ts 各 DEFAULT_* 常量）
pub fn defaults() -> Value {
    let game_dir = default_game_dir();
    let game_dir_s = game_dir.to_string_lossy().to_string();
    json!({
        "gameDir": game_dir_s,
        "folders": [{ "path": game_dir_s, "name": "默认文件夹", "isDefault": true }],
        "activeFolder": game_dir_s,
        "javaPath": "",
        "javaAuto": true,
        "javaCustom": [],
        "javaHidden": [],
        "memoryMB": 4096,
        "memoryAuto": true,
        "jvmArgs": "",
        "resolution": { "width": 854, "height": 480, "mode": "windowed", "fullscreen": false },
        "mirror": "bmclapi",
        "downloadThreads": 64,
        "downloadSpeedKBps": 0,
        "defaultIsolation": true,
        "reduceMotion": false,
        "memTrimOnMinimize": true,
        // Windows：失焦仍按激活态合成 Acrylic 玻璃。默认关＝跟随系统省电策略
        "keepGlassWhenUnfocused": false,
        "msClientId": MS_CLIENT_ID,
        "theme": "transparent",
        "custom": {
            "colors": {
                "accent": "#2563eb", "bg": "#edf0f7", "card": "#ffffff", "text": "#1b2437",
                "textDim": "#68718a", "border": "#e1e6f0", "sidebarBg": "#f5f7fb",
                "sidebarText": "#1b2437", "bannerText": "#ffffff"
            },
            "layout": { "sidebarWidth": 208, "bannerHeight": 430, "radius": 14 }
        },
        "disabledFeatures": [],
        "favoriteVersions": [],
        "homeLayout": {
            "main": [
                { "key": "banner", "visible": true },
                { "key": "logDrawer", "visible": true },
                { "key": "recentGames", "visible": true }
            ],
            "side": [
                { "key": "accountCard", "visible": true },
                { "key": "sysInfo", "visible": true },
                { "key": "quickActions", "visible": true },
                { "key": "authorCard", "visible": true }
            ]
        },
        "splashAnimation": "tiles",
        "splashGaze": default_gaze(),
        "splashFaceSource": "default",
        "splashFacePath": "",
        "logoFaceSource": "default",
        "logoFacePath": "",
        // 顶栏标语：空串＝用前端内置默认句（与 shared/types.ts 的 DEFAULT_TOPBAR_MOTTO 一致）
        "topbarMotto": "",
        "background": { "mode": "none", "color": "#1b2437", "image": "", "opacity": 0.5, "blur": 0, "fit": "crop" },
        "launchThumbnail": { "image": "", "fit": "crop", "mode": "animation", "animation": { "speed": 1.0, "dwellSeconds": 9.5 } },
        "skinEditorPalette": { "custom": [], "recent": [], "color": "#000000", "alpha": 1.0 },
        // 新 UI：底部栏页面、首页场景与命令面板开关（前端写入，后端只负责补默认与校验）
        "ui": { "dock": ["home", "game", "mods", "friends", "skins"], "scene": 2, "palette": true },
        "closeAfterLaunch": false,
        "configVersion": 1
    })
}

/// 读取设置（内存缓存 → 文件 → 默认值），合并规则照抄 getSettings()
pub fn get<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Value {
    get_arc(app).as_ref().clone()
}

/// 零克隆读取：高频只读场景用这份 Arc（设置文档小时差异不大，主要是省掉每调一次的深拷贝）
pub fn get_arc<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Arc<Value> {
    if let Some(cached) = CACHE.lock().unwrap().clone() {
        return cached;
    }
    let def = defaults();
    let merged = std::fs::read(settings_file(app))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .map(|raw| merge(def, raw))
        .unwrap_or_else(|| {
            // 首次运行：确保默认游戏目录存在（对应 ensureDefaultGameFolder）
            let d = defaults();
            let _ = std::fs::create_dir_all(default_game_dir());
            d
        });
    // 对应 settings.ts:153 的默认值迁移：老落盘值里还写着公共/退役 client_id 的，换成社区版自己的应用
    let mut merged = merged;
    if merged
        .get("msClientId")
        .and_then(|v| v.as_str())
        .is_some_and(|id| RETIRED_MS_CLIENT_IDS.contains(&id))
    {
        merged["msClientId"] = Value::String(MS_CLIENT_ID.to_string());
    }
    // Android 目录迁移：首启时 dirs crate 在沙箱里算出的 XDG 坏路径（…/.local/share/
    // com.wuhuicl.app/minecraft）已落盘的，统一改写到沙箱内正确默认，只改写坏路径自身。
    #[cfg(target_os = "android")]
    {
        let bad_suffix = ".local/share/com.wuhuicl.app/minecraft";
        let good = default_game_dir().to_string_lossy().into_owned();
        let fix = |v: &mut Value| {
            if let Some(s) = v.as_str() {
                if s.ends_with(bad_suffix) {
                    *v = Value::String(good.clone());
                }
            }
        };
        fix(&mut merged["gameDir"]);
        fix(&mut merged["activeFolder"]);
        if let Some(arr) = merged["folders"].as_array_mut() {
            for f in arr.iter_mut() {
                fix(&mut f["path"]);
            }
        }
    }
    // 目录迁移：落盘设置还指向 %APPDATA% 旧默认（.wuhuicl/.kamucl）时，改写到 exe 旁 .minecraft；
    // 旧 C 盘目录保留为非默认条目，已有实例不丢。只生效一次（改完落盘）。
    if migrate_legacy_game_dir_entries(&mut merged) {
        let file = settings_file(app);
        if file.parent().map(|d| d.exists()).unwrap_or(false) {
            let bytes = serde_json::to_vec_pretty(&merged).unwrap_or_default();
            let _ = std::fs::write(&file, bytes);
        }
    }
    let merged = Arc::new(merged);
    *CACHE.lock().unwrap() = Some(merged.clone());
    merged
}

/// 把 folders 里指向旧默认目录的条目改写到 exe 旁 .minecraft：
/// 默认条目原位替换；旧目录若是独立条目则保留（去默认化），旧的 gameDir/activeFolder 一并跟移。
fn migrate_legacy_game_dir_entries(merged: &mut Value) -> bool {
    let new_default = default_game_dir();
    let legacy = legacy_game_dirs();
    let is_legacy = |p: &str| -> bool { legacy.iter().any(|l| same_dir(&PathBuf::from(p), l)) };
    let mut changed = false;
    if let Some(folders) = merged.get_mut("folders").and_then(|f| f.as_array_mut()) {
        // 顺手归一化历史落盘的 \\?\ 逐字前缀路径
        for f in folders.iter_mut() {
            if let Some(p) = f["path"].as_str().map(str::to_string) {
                if let Some(stripped) = p.strip_prefix(r"\\?\UNC\").map(|r| format!(r"\\{}", r)) {
                    f["path"] = json!(stripped);
                    changed = true;
                } else if let Some(stripped) = p.strip_prefix(r"\\?\") {
                    f["path"] = json!(stripped);
                    changed = true;
                }
            }
        }
        let old_default_path = folders
            .iter()
            .find(|f| f["isDefault"] == true)
            .and_then(|f| f["path"].as_str())
            .map(str::to_string);
        let old_default_is_legacy = old_default_path.as_deref().map(is_legacy).unwrap_or(false);
        if old_default_is_legacy {
            if let Some(def) = folders.iter_mut().find(|f| f["isDefault"] == true) {
                def["path"] = json!(new_default.to_string_lossy());
                def["name"] = json!("默认文件夹");
                changed = true;
            }
        }
        // 旧 C 盘目录作为独立条目保留（去默认化），实例清单不丢
        if let Some(old_path) = &old_default_path {
            if old_default_is_legacy {
                let already_listed = folders.iter().any(|f| {
                    f["isDefault"] != true
                        && f["path"]
                            .as_str()
                            .map(|p| same_dir(&PathBuf::from(p), &PathBuf::from(old_path)))
                            .unwrap_or(false)
                });
                if !already_listed {
                    folders.push(json!({
                        "path": old_path,
                        "name": "旧目录（C 盘）",
                        "isDefault": false
                    }));
                }
            }
        }
    }
    if let Some(gd) = merged
        .get_mut("gameDir")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    {
        if is_legacy(&gd) {
            merged["gameDir"] = json!(new_default.to_string_lossy());
            changed = true;
        }
    }
    if let Some(af) = merged
        .get_mut("activeFolder")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    {
        if is_legacy(&af) {
            merged["activeFolder"] = json!(new_default.to_string_lossy());
            changed = true;
        }
    }
    changed
}

/// 浅合并 + 指定字段深合并（对应 getSettings() 的合并顺序）
fn merge(def: Value, raw: Value) -> Value {
    let mut out = def.as_object().cloned().unwrap_or_default();
    let raw_obj = raw.as_object().cloned().unwrap_or_default();
    for (k, v) in raw_obj {
        match k.as_str() {
            "resolution" | "custom" | "background" | "launchThumbnail" | "skinEditorPalette" | "splashGaze" | "ui" => {
                let base = out.get(&k).cloned().unwrap_or(Value::Null);
                out.insert(k, deep_merge(base, v));
            }
            "homeLayout" => {
                // main/side 必须是数组，否则回落默认
                let base = out.get(&k).cloned().unwrap_or(json!({}));
                out.insert(k, deep_merge(base, v));
            }
            "folders" => {
                if !v.is_array() || v.as_array().map(|a| a.is_empty()).unwrap_or(true) {
                    // 保留默认
                } else {
                    out.insert(k, v);
                }
            }
            "activeFolder" => {
                let fallback = out.get("gameDir").cloned().unwrap_or(Value::Null);
                let v = if v.is_null() { fallback } else { v };
                out.insert(k, v);
            }
            _ => {
                out.insert(k, v);
            }
        }
    }
    Value::Object(out)
}

fn deep_merge(base: Value, overlay: Value) -> Value {
    match (base, overlay) {
        (Value::Object(mut b), Value::Object(o)) => {
            for (k, v) in o {
                let bv = b.remove(&k).unwrap_or(Value::Null);
                b.insert(k, deep_merge(bv, v));
            }
            Value::Object(b)
        }
        (_, o) => o,
    }
}

/// 保存设置补丁（settings:set）：合并后落盘，返回完整设置
pub fn save(app: &tauri::AppHandle, patch: Value) -> Result<Value, String> {
    // 校验合并后的整份设置（原版 settings.ts:187 validateDownloadLimits({ ...cur, ...patch })），
    // 只改主题时补丁里没有下载字段，拿补丁校验会误判成限额非法。
    let current = merge_and_validate(&get(app), patch)?;
    let file = settings_file(app);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(&current).map_err(|e| e.to_string())?;
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    *CACHE.lock().unwrap() = Some(Arc::new(current.clone()));
    crate::download::configure_limiter_from_settings(app);
    Ok(current)
}

/// 合并补丁并校验下载限额，返回可直接落盘的完整设置。
fn merge_and_validate(current: &Value, patch: Value) -> Result<Value, String> {
    let mut merged = current.clone();
    let obj = merged.as_object_mut().ok_or("设置损坏")?;
    for (k, v) in patch.as_object().cloned().unwrap_or_default() {
        obj.insert(k, v);
    }
    // 顶栏标语是单行文案：换行/制表会让标题栏排版错乱，长度与前端 MAX_TOPBAR_MOTTO_LENGTH 同口径
    if let Some(motto) = obj
        .get("topbarMotto")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    {
        let cleaned: String = motto
            .chars()
            .map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c })
            .take(40)
            .collect();
        let cleaned = cleaned.trim();
        if cleaned != motto {
            obj.insert("topbarMotto".into(), Value::String(cleaned.to_string()));
        }
    }
    // 背景自动切换间隔：非法值会让前端计时器退化成近乎 0ms 疯狂闪图，
    // 这里统一钳到 30..86400 秒（前端 bgIntervalMs 同口径兜底，双保险）
    if let Some(bg) = obj.get_mut("background").and_then(|v| v.as_object_mut()) {
        if let Some(raw) = bg.get("switchIntervalSec").cloned() {
            let clamped = match raw.as_f64() {
                Some(n) if n.is_finite() => n.clamp(30.0, 86400.0),
                _ => 300.0,
            };
            let clamped = Value::from(clamped.round() as i64);
            if clamped != raw {
                bg.insert("switchIntervalSec".into(), clamped);
            }
        }
    }
    // 新 UI 偏好：底部栏只允许页面注册表里的 key（与前端 uiRoutes.ts 对齐），去重、上限 14、空则回退默认五项；scene 为非负有限整数。
    if let Some(ui) = obj.get_mut("ui").and_then(|v| v.as_object_mut()) {
        const ALLOWED: [&str; 18] = [
            "home", "game", "game-download", "mods", "packs", "shaders", "projections",
            "seedmap", "worldmap", "recordings", "screenshots", "community", "skins",
            "accounts", "friends", "servers", "settings", "feedback",
        ];
        let mut dock: Vec<Value> = Vec::new();
        if let Some(arr) = ui.get("dock").and_then(|v| v.as_array()) {
            for raw in arr {
                if let Some(key) = raw.as_str() {
                    if ALLOWED.contains(&key) && !dock.iter().any(|d| d.as_str() == Some(key)) {
                        dock.push(Value::String(key.to_string()));
                    }
                    if dock.len() >= 14 { break; }
                }
            }
        }
        if dock.is_empty() {
            dock = ["home", "game", "mods", "friends", "skins"].iter().map(|s| json!(s)).collect();
        }
        ui.insert("dock".into(), Value::Array(dock));
        let scene = ui.get("scene").and_then(|v| v.as_f64()).filter(|n| n.is_finite() && *n >= 0.0).unwrap_or(2.0);
        ui.insert("scene".into(), json!(scene.floor() as i64));
    }    crate::download::validate_limits(&merged)?;
    Ok(merged)
}

/// 受管图片根目录（kamucl-asset 协议的授权范围）
pub fn managed_dir(app: &tauri::AppHandle) -> PathBuf {
    user_data_dir(app).join("launcher-managed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        json!({ "appearance": { "theme": "default" }, "downloadThreads": 16, "downloadSpeedKBps": 0 })
    }


    #[test]
    fn ui_preferences_are_sanitized_for_new_dock() {
        let merged = merge_and_validate(
            &base(),
            json!({ "ui": { "dock": ["home", "bogus", "home", "skins", "worldmap"], "scene": -3 } }),
        )
        .unwrap();
        assert_eq!(merged["ui"]["dock"], json!(["home", "skins", "worldmap"]));
        assert_eq!(merged["ui"]["scene"], 2);
        let empty = merge_and_validate(&base(), json!({ "ui": { "dock": [] } })).unwrap();
        assert_eq!(empty["ui"]["dock"], json!(["home", "game", "mods", "friends", "skins"]));
    }
    #[test]
    fn theme_only_patch_is_not_blocked_by_download_limits() {
        let merged =
            merge_and_validate(&base(), json!({ "appearance": { "theme": "whiteBlue" } })).unwrap();
        assert_eq!(merged["appearance"]["theme"], "whiteBlue");
        assert_eq!(merged["downloadThreads"], 16);
    }

    #[test]
    fn out_of_range_threads_still_rejected() {
        let e = merge_and_validate(&base(), json!({ "downloadThreads": 999 })).unwrap_err();
        assert!(e.contains("1–64"), "实际 {}", e);
    }

    #[test]
    fn partial_limit_pair_validates_against_merged_value() {
        let merged = merge_and_validate(&base(), json!({ "downloadSpeedKBps": 512 })).unwrap();
        assert_eq!(merged["downloadSpeedKBps"], 512);
        assert_eq!(merged["downloadThreads"], 16);
    }

    #[test]
    fn missing_limits_in_storage_falls_back_to_defaults() {
        let stored = json!({ "appearance": {} });
        let merged = merge_and_validate(&stored, json!({ "appearance": { "theme": "pink" } }));
        assert!(merged.is_err(), "默认值缺失时应报限额非法，不能静默写盘");
    }

    #[test]
    fn topbar_motto_is_flattened_and_capped() {
        // 换行/制表折叠成空格，避免标题栏排版错乱
        let merged = merge_and_validate(&base(), json!({ "topbarMotto": "第一行\n第二行\t尾巴" })).unwrap();
        assert_eq!(merged["topbarMotto"], "第一行 第二行 尾巴");
        // 超长按 40 字截断，与前端口径一致
        let long = "字".repeat(60);
        let merged = merge_and_validate(&base(), json!({ "topbarMotto": long })).unwrap();
        assert_eq!(merged["topbarMotto"].as_str().unwrap().chars().count(), 40);
        // 合法值原样保留
        let merged = merge_and_validate(&base(), json!({ "topbarMotto": "来点新口号" })).unwrap();
        assert_eq!(merged["topbarMotto"], "来点新口号");
        // 空串＝回落默认文案，不报错
        let merged = merge_and_validate(&base(), json!({ "topbarMotto": "" })).unwrap();
        assert_eq!(merged["topbarMotto"], "");
    }

    #[test]
    fn background_switch_interval_is_clamped() {
        let with_iv = |v: Value| {
            let cur = json!({ "downloadThreads": 16, "downloadSpeedKBps": 0,
                "background": { "mode": "image", "switchIntervalSec": 300 } });
            merge_and_validate(&cur, json!({ "background": { "mode": "image", "switchIntervalSec": v } }))
                .unwrap()["background"]["switchIntervalSec"]
                .clone()
        };
        // 0 / 负数会被前端兜底，但不该落盘成非法值
        assert_eq!(with_iv(json!(0)), 30);
        assert_eq!(with_iv(json!(-5)), 30);
        // 超大值钳到一天
        assert_eq!(with_iv(json!(999999999)), 86400);
        // 非法类型回落默认 300
        assert_eq!(with_iv(json!("abc")), 300);
        // 合法值原样保留
        assert_eq!(with_iv(json!(120)), 120);
    }
}
