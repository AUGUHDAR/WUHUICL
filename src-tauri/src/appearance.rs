//! 外观系统（对应原版 core/visualTheme / appearanceDraft / appearanceAssets /
//! appearanceAssetActions / assetsSettings）：主题草稿、受管背景/启动卡图、
//! kamucl-asset 协议的受管根。图片处理用 image crate 等价 imageAssetProcessor。

use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn draft_file(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("appearance-draft.json")
}

fn managed_root(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("launcher-managed")
}

// ---------------- 主题（visualTheme.ts） ----------------

/// appearance:resetTheme：清空 settings.visualDesign
fn reset_theme(app: &tauri::AppHandle) -> Result<Value, String> {
    crate::settings::save(app, json!({ "visualDesign": Value::Null }))?;
    Ok(Value::Null)
}

/// appearance:exportTheme：导出主题代码（base64 JSON）
fn export_theme(app: &tauri::AppHandle) -> Result<Value, String> {
    let s = crate::settings::get(app);
    let design = s.get("visualDesign").cloned().unwrap_or(Value::Null);
    if design.is_null() {
        return Err("当前没有可导出的自定义外观".into());
    }
    let bytes = serde_json::to_vec(&design).map_err(|e| e.to_string())?;
    Ok(json!(format!(
        "WUHUICL-THEME:{}",
        base64::engine::general_purpose::URL_SAFE.encode(bytes)
    )))
}

/// appearance:importTheme：解析主题代码写入（preview=true 时不落盘，直接返回设计）
fn import_theme(app: &tauri::AppHandle, code: &str, preview: bool) -> Result<Value, String> {
    let raw = code
        .trim()
        .strip_prefix("WUHUICL-THEME:")
        .or_else(|| code.trim().strip_prefix("KAMUCL-THEME:"))
        .ok_or("无法识别的外观代码")?;
    let bytes = base64::engine::general_purpose::URL_SAFE
        .decode(raw.trim())
        .map_err(|_| "外观代码已损坏".to_string())?;
    let design: Value = serde_json::from_slice(&bytes).map_err(|_| "外观代码已损坏".to_string())?;
    if !preview {
        crate::settings::save(app, json!({ "visualDesign": design }))?;
    }
    Ok(design)
}

// ---------------- 草稿（appearanceDraft.ts） ----------------

fn draft_read(app: &tauri::AppHandle) -> Value {
    std::fs::read(draft_file(app))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or(Value::Null)
}

fn draft_save(app: &tauri::AppHandle, value: &Value) -> Result<Value, String> {
    let file = draft_file(app);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&file, serde_json::to_vec(value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

fn draft_discard(app: &tauri::AppHandle) -> Result<Value, String> {
    let _ = std::fs::remove_file(draft_file(app));
    Ok(Value::Null)
}

fn draft_apply(app: &tauri::AppHandle, value: &Value) -> Result<Value, String> {
    crate::settings::save(app, json!({ "visualDesign": value }))?;
    draft_discard(app)?;
    Ok(crate::settings::get(app))
}

// ---------------- 受管图（appearanceAssets / appearanceAssetActions） ----------------

/// 图片校验 + 复制进受管根，返回受管绝对路径（importBackground 等共用）
fn import_managed_image(app: &tauri::AppHandle, src: &PathBuf, kind: &str) -> Result<String, String> {
    let bytes = std::fs::read(src).map_err(|_| "图片文件不存在".to_string())?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("图片文件过大".into());
    }
    let format = image::guess_format(&bytes).map_err(|_| "图片无法解码（支持 PNG/JPG/WebP/GIF）".to_string())?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP | image::ImageFormat::Gif) {
        return Err("图片无法解码（支持 PNG/JPG/WebP/GIF）".to_string());
    }
    let root = managed_root(app).join(kind);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let ext = match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Gif => "gif",
        _ => "webp",
    };
    let name = format!("{}-{}.{}", chrono::Local::now().format("%Y%m%d%H%M%S"), &crate::accounts::uuid_v4()[..8], ext);
    let dest = root.join(&name);
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

/// appearance:saveFaceImage(dataUrl, slot) → 受管路径。开屏头像/左上角图标：
/// 前端已把皮肤渲染成方块头 PNG，这里校验后落盘到受管 faces/ 目录。
fn save_face_image(app: &tauri::AppHandle, args: &[Value]) -> Result<Value, String> {
    let data_url = args.first().and_then(|v| v.as_str()).unwrap_or("");
    let slot = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
    if !matches!(slot, "splash" | "logo" | "account") {
        return Err("未知的形象槽位".into());
    }
    let raw = data_url
        .strip_prefix("data:image/png;base64,")
        .ok_or("头像数据无效")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .map_err(|_| "头像数据无效".to_string())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("头像图片过大".into());
    }
    if bytes.len() < 24 || bytes[0..4] != [0x89, 0x50, 0x4e, 0x47] {
        return Err("头像必须是 PNG 图片".into());
    }
    let root = managed_root(app).join("faces");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let dest = root.join(format!("{slot}.png"));
    std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    Ok(json!(dest.to_string_lossy().to_string()))
}

/// appearance:faceKey(path)：仅供编辑器绑定当前头像，限制在受管 faces/ 中的 PNG。
fn face_key(app: &tauri::AppHandle, args: &[Value]) -> Result<Value, String> {
    let path = args.first().and_then(|v| v.as_str()).unwrap_or("");
    let path = PathBuf::from(path);
    let root = managed_root(app).join("faces");
    if path.parent() != Some(root.as_path()) || path.extension().and_then(|v| v.to_str()) != Some("png") {
        return Err("只能读取启动形象目录中的头像".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "头像文件不存在".to_string())?;
    if bytes.len() < 24 || bytes[0..4] != [0x89, 0x50, 0x4e, 0x47] {
        return Err("头像必须是 PNG 图片".into());
    }
    Ok(json!(hex::encode(Sha256::digest(&bytes))))
}

/// appearance:resetFaceImage(slot)：删除自定义头图文件（设置字段由前端一并清空）
fn reset_face_image(app: &tauri::AppHandle, args: &[Value]) -> Result<Value, String> {
    let slot = args.first().and_then(|v| v.as_str()).unwrap_or("");
    if !matches!(slot, "splash" | "logo" | "account") {
        return Err("未知的形象槽位".into());
    }
    let _ = std::fs::remove_file(managed_root(app).join("faces").join(format!("{slot}.png")));
    Ok(Value::Null)
}

fn patch_background(app: &tauri::AppHandle, patch: Value) -> Result<Value, String> {
    crate::settings::save(app, json!({ "background": patch }))
}

fn patch_launch_thumbnail(app: &tauri::AppHandle, patch: Value) -> Result<Value, String> {
    crate::settings::save(app, json!({ "launchThumbnail": patch }))
}

fn pick_images(app: &tauri::AppHandle, multi: bool) -> Vec<String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif"]);
    if multi {
        dialog
            .blocking_pick_files()
            .map(|ps| ps.iter().map(|p| p.to_string()).collect())
            .unwrap_or_default()
    } else {
        dialog
            .blocking_pick_file()
            .map(|p| vec![p.to_string()])
            .unwrap_or_default()
    }
}

/// 背景切换列表上限（与 shared/appearancePolicy.ts 的 MAX_CAROUSEL_IMAGES 保持一致）
const MAX_BACKGROUND_IMAGES: usize = 20;

/// 计算导入后的完整 background 对象（纯函数，便于单测回归）。
///
/// 注意：`settings::save` 会用补丁整份替换 `background`，所以这里必须提交完整对象。
/// 另外不能写 `obj["images"]` —— serde_json 的 `Map: IndexMut` 在键不存在时会
/// panic("no entry found for key")，而默认背景里没有 `images` 键（曾导致导入即崩）。
fn background_after_import(current: &Value, imported: Vec<String>, multi: bool) -> Value {
    let mut bg = current
        .get("background")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    let existing: Vec<String> = bg
        .get("images")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    // 单张导入是"替换"，多张导入是"追加"
    let mut list = if multi { existing } else { Vec::new() };
    list.extend(imported.into_iter().filter(|s| !s.is_empty()));
    // 超上限时丢掉最老的，保留刚导入的
    if list.len() > MAX_BACKGROUND_IMAGES {
        let overflow = list.len() - MAX_BACKGROUND_IMAGES;
        list.drain(0..overflow);
    }
    if multi && list.len() > 1 && bg.get("switchMode").and_then(|v| v.as_str()).is_none() {
        // 只有从未选过策略时才给个默认值；用户显式选过"固定"就别覆盖
        bg.insert("switchMode".into(), json!("order"));
    }
    if !multi {
        bg.insert("switchMode".into(), json!("off"));
    }
    bg.insert("mode".into(), json!("image"));
    bg.insert(
        "image".into(),
        json!(list.first().cloned().unwrap_or_default()),
    );
    bg.insert("images".into(), json!(list));
    Value::Object(bg)
}

/// appearance:importBackground → Settings | null
///
/// - 单张导入：用新图替换整份切换列表，并关闭自动切换（前端 toast 承诺的语义）。
/// - 多张导入：追加进切换列表；用户从未选过策略时给"按顺序"作默认。
fn import_background(app: &tauri::AppHandle, multi: bool) -> Result<Value, String> {
    let picked = pick_images(app, multi);
    if picked.is_empty() {
        return Ok(Value::Null);
    }
    let mut imported = Vec::new();
    for p in &picked {
        imported.push(import_managed_image(app, &PathBuf::from(p), "backgrounds")?);
    }
    let bg = background_after_import(&crate::settings::get(app), imported, multi);
    patch_background(app, bg)
}

/// appearance:resetBackground → Settings
fn reset_background(app: &tauri::AppHandle) -> Result<Value, String> {
    // 必须把 images/switchMode/switchIntervalSec 一起清掉：save 是整份替换 background，
    // 少了这几个字段看着"恢复了默认"，但残留列表会让下次导入或切模式时旧图重新冒出来。
    patch_background(app, json!({
        "mode": "none", "color": "#1b2437", "image": "",
        "images": [], "switchMode": "off", "switchIntervalSec": 300,
        "opacity": 0.5, "blur": 0, "fit": "crop"
    }))
}

fn import_launch_thumbnail(app: &tauri::AppHandle) -> Result<Value, String> {
    let picked = pick_images(app, true);
    if picked.is_empty() {
        return Ok(Value::Null);
    }
    let image = import_managed_image(app, &PathBuf::from(&picked[0]), "launch-thumbnails")?;
    patch_launch_thumbnail(app, json!({ "image": image, "fit": "crop" }))
}

fn reset_launch_thumbnail(app: &tauri::AppHandle) -> Result<Value, String> {
    patch_launch_thumbnail(app, json!({ "image": "", "fit": "crop" }))
}

/// 统一入口
pub fn invoke(app: &tauri::AppHandle, channel: &str, args: &[Value]) -> Option<Result<Value, String>> {
    match channel {
        "appearance:resetTheme" => Some(reset_theme(app)),
        "appearance:exportTheme" => Some(export_theme(app)),
        "appearance:importTheme" => Some(import_theme(
            app,
            args.first().and_then(|v| v.as_str()).unwrap_or(""),
            args.get(1).and_then(|v| v.as_bool()).unwrap_or(false),
        )),
        "appearance:draftRead" => Some(Ok(draft_read(app))),
        "appearance:draftSave" => Some(draft_save(app, &args.first().cloned().unwrap_or(Value::Null))),
        "appearance:draftDiscard" => Some(draft_discard(app)),
        "appearance:draftApply" => Some(draft_apply(app, &args.first().cloned().unwrap_or(Value::Null))),
        "appearance:importBackground" => Some(import_background(app, false)),
        "appearance:importBackgroundMulti" => Some(import_background(app, true)),
        "appearance:resetBackground" => Some(reset_background(app)),
        "appearance:saveFaceImage" => Some(save_face_image(app, args)),
        "appearance:faceKey" => Some(face_key(app, args)),
        "appearance:resetFaceImage" => Some(reset_face_image(app, args)),
        "appearance:importLaunchThumbnail" => Some(import_launch_thumbnail(app)),
        "appearance:resetLaunchThumbnail" => Some(reset_launch_thumbnail(app)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_bg() -> Value {
        json!({ "mode": "none", "color": "#1b2437", "image": "", "opacity": 0.5, "blur": 0, "fit": "crop" })
    }

    /// 回归：默认背景没有 images 键，导入时必须新增而不是走 Map 索引（旧写法直接 panic）。
    #[test]
    fn import_into_default_does_not_panic_and_replaces() {
        let bg = background_after_import(&json!({ "background": default_bg() }), vec!["a.png".into()], false);
        assert_eq!(bg["mode"], "image");
        assert_eq!(bg["image"], "a.png");
        assert_eq!(bg["images"], json!(["a.png"]));
        assert_eq!(bg["switchMode"], "off");
        // 原有字段必须原样保留（save 会整份替换 background）
        assert_eq!(bg["color"], "#1b2437");
        assert_eq!(bg["opacity"], 0.5);
        assert_eq!(bg["fit"], "crop");
    }

    #[test]
    fn single_import_replaces_existing_list() {
        let current = json!({ "background": {
            "mode": "image", "color": "#000000", "image": "old.png",
            "images": ["old.png", "older.png"], "switchMode": "random",
            "opacity": 0.3, "blur": 4, "fit": "fit"
        }});
        let bg = background_after_import(&current, vec!["new.png".into()], false);
        assert_eq!(bg["images"], json!(["new.png"]));
        assert_eq!(bg["image"], "new.png");
        assert_eq!(bg["switchMode"], "off");
        // 单张替换不该动显示参数
        assert_eq!(bg["blur"], 4);
        assert_eq!(bg["fit"], "fit");
    }

    #[test]
    fn multi_import_appends_and_defaults_to_order() {
        let current = json!({ "background": default_bg() });
        let bg = background_after_import(
            &current,
            vec!["a.png".into(), "b.png".into()],
            true,
        );
        assert_eq!(bg["images"], json!(["a.png", "b.png"]));
        assert_eq!(bg["switchMode"], "order");

        let again = background_after_import(&json!({ "background": bg }), vec!["c.png".into()], true);
        assert_eq!(again["images"], json!(["a.png", "b.png", "c.png"]));
    }

    /// 用户显式选了"固定"时，多张导入不得擅自打开轮换。
    #[test]
    fn multi_import_keeps_explicit_off() {
        let current = json!({ "background": { "mode": "image", "images": ["a.png"], "switchMode": "off" } });
        let bg = background_after_import(&current, vec!["b.png".into()], true);
        assert_eq!(bg["switchMode"], "off");
        assert_eq!(bg["images"], json!(["a.png", "b.png"]));
    }

    #[test]
    fn import_caps_list_and_keeps_newest() {
        let many: Vec<String> = (0..25).map(|i| format!("{i}.png")).collect();
        let bg = background_after_import(&json!({ "background": default_bg() }), many, true);
        let list = bg["images"].as_array().unwrap();
        assert_eq!(list.len(), MAX_BACKGROUND_IMAGES);
        assert_eq!(list.last().unwrap(), "24.png");
        assert_eq!(list[0], "5.png");
        assert_eq!(bg["image"], "5.png");
    }

    #[test]
    fn import_handles_missing_background_object() {
        // 设置文件损坏 / 旧版本缺字段时也不能崩
        let bg = background_after_import(&json!({}), vec!["a.png".into()], false);
        assert_eq!(bg["images"], json!(["a.png"]));
    }
}
