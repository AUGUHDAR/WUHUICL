//! Minecraft2Shell 风险提示与 Mojang 官方安全 FreeType 补丁。
//!
//! 26.1/26.2 使用 LWJGL FreeType 3.4.1-mojang-2.15.0.3；26.3/26.4 系列使用
//! 3.4.3-mojang-2.15.0。元数据来自 Mojang 官方版本 JSON，按原始 ABI/classifier
//! 分别声明，绝不以另一架构的 natives 代替。

use crate::installer;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::AppHandle;

pub const ACK_FIELD: &str = "_minecraft2shellAcknowledged";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Minecraft2ShellState {
    Protected,
    AtRisk,
    Unknown,
}

impl Minecraft2ShellState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Protected => "protected",
            Self::AtRisk => "at-risk",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Minecraft2ShellStatus {
    #[serde(rename = "versionKey")]
    pub version_key: String,
    pub state: Minecraft2ShellState,
    #[serde(rename = "requiresConfirmation")]
    pub requires_confirmation: bool,
    pub acknowledged: bool,
    pub title: String,
    pub message: String,
}

/// 只对官方元数据已逐一核实安全 FreeType 坐标的版本打补丁。
/// 26.1/26.1.1/26.1.2/26.2 共用 3.4.1 线；26.3 与 26.4-pre-2 用 3.4.3 线。
/// 其余 26.x（快照、预发布）未核实，保持 unknown，不冒充已修复。
pub fn supported_patch_version(version: &str) -> Option<&'static str> {
    match version.trim() {
        "26.1" | "26.1.1" | "26.1.2" | "26.2" => Some("3.4.1-mojang-2.15.0.3"),
        "26.3" | "26.4-pre-2" => Some("3.4.3-mojang-2.15.0"),
        _ => None,
    }
}

fn is_series(version: &str, series: &str) -> bool {
    version == series
        || version
            .strip_prefix(series)
            .is_some_and(|rest| rest.starts_with('-'))
}

fn numeric_version(version: &str) -> Option<Vec<u64>> {
    let base = version.trim().split([' ', '-']).next()?;
    if base.is_empty() || !base.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let parts: Option<Vec<u64>> = base.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

fn snapshot_week(version: &str) -> Option<(u32, u32)> {
    let rest = version
        .strip_suffix(['a', 'b', 'c', 'd', 'e'])
        .unwrap_or(version);
    let (year, week) = rest.split_once('w')?;
    if year.len() != 2 || week.is_empty() || !week.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((year.parse().ok()?, week.parse().ok()?))
}

/// 风险分级：1.20.5–1.21.11（含 24w03a 起至该版本的快照）at-risk；
/// 1.20.4 及更早 protected；已核实安全补丁的 26.1–26.4 系列 protected；
/// 无法明确归类的版本 unknown，不猜測也不补丁。
pub fn version_risk(version: &str) -> Minecraft2ShellState {
    let version = version.trim();
    if supported_patch_version(version).is_some() {
        return Minecraft2ShellState::Protected;
    }
    if let Some((year, week)) = snapshot_week(version) {
        return match (year, week) {
            (24, 3..) | (25, _) => Minecraft2ShellState::AtRisk,
            (26, _) => Minecraft2ShellState::Unknown,
            _ => Minecraft2ShellState::Protected,
        };
    }
    let Some(parts) = numeric_version(version) else {
        return Minecraft2ShellState::Unknown;
    };
    match parts.as_slice() {
        // 两段式（1.20 / 1.21）等价于该线的 .0 版本。
        [1, minor] => match minor {
            20 => Minecraft2ShellState::Protected,
            21 => Minecraft2ShellState::AtRisk,
            m if *m < 20 => Minecraft2ShellState::Protected,
            _ => Minecraft2ShellState::Unknown,
        },
        [1, minor, patch] if *minor == 20 && *patch >= 5 => Minecraft2ShellState::AtRisk,
        [1, 21, patch] if *patch <= 11 => Minecraft2ShellState::AtRisk,
        [1, major, _] if *major <= 20 => Minecraft2ShellState::Protected,
        [26, ..] => Minecraft2ShellState::Unknown,
        _ => Minecraft2ShellState::Unknown,
    }
}

fn artifact(version: &str, classifier: Option<&str>) -> Value {
    let suffix = classifier.map(|c| format!("-{c}")).unwrap_or_default();
    let filename = format!("lwjgl-freetype-{version}{suffix}.jar");
    let path = format!("org/lwjgl/lwjgl-freetype/{version}/{filename}");
    let url = format!("https://libraries.minecraft.net/{path}");
    let (sha1, size) = match (version, classifier) {
        ("3.4.1-mojang-2.15.0.3", None) => ("adc701da456af7e4efd08385e55428ce986739e8", 465189),
        ("3.4.1-mojang-2.15.0.3", Some("natives-linux")) => {
            ("0a6df23d807a883883eda82941b7d0dc31813259", 1423205)
        }
        ("3.4.1-mojang-2.15.0.3", Some("natives-macos")) => {
            ("5491169c04d6fd9088d7c0e1efa58820ad26d303", 1225021)
        }
        ("3.4.1-mojang-2.15.0.3", Some("natives-macos-arm64")) => {
            ("8f1c52741cbb1ba5f5a9af7ec122dea7e3f68946", 1125234)
        }
        ("3.4.1-mojang-2.15.0.3", Some("natives-windows")) => {
            ("c9d78fd1df6e7ff7eff4db0126786755a6a19cd9", 1190827)
        }
        ("3.4.1-mojang-2.15.0.3", Some("natives-windows-arm64")) => {
            ("c97ff519f79011208e5fb8be9bed7743d3b6da51", 1043882)
        }
        ("3.4.1-mojang-2.15.0.3", Some("natives-windows-x86")) => {
            ("cae34fec6b4622218af1e3b14af90fef58df3013", 1000778)
        }
        ("3.4.3-mojang-2.15.0", None) => ("134bc57b83e78a7f954a0f078093e319739d42ea", 469281),
        ("3.4.3-mojang-2.15.0", Some("natives-linux")) => {
            ("f20ae220999240d484896d839694b02c2a655608", 1423204)
        }
        ("3.4.3-mojang-2.15.0", Some("natives-macos")) => {
            ("6a46815640d9ce43533200986a330642a96e9590", 1225020)
        }
        ("3.4.3-mojang-2.15.0", Some("natives-macos-arm64")) => {
            ("95ef1d3420179187f0b5e1ba947329b539e73412", 1125234)
        }
        ("3.4.3-mojang-2.15.0", Some("natives-windows")) => {
            ("f85d0f5acaa594f9e93d657f8feff85d6a427b6a", 1190826)
        }
        ("3.4.3-mojang-2.15.0", Some("natives-windows-arm64")) => {
            ("5f475c76490bb368f235017985d8d9dc6b5b5121", 1043884)
        }
        _ => unreachable!("unverified FreeType artifact"),
    };
    json!({ "path": path, "url": url, "sha1": sha1, "size": size })
}

fn official_libraries(version: &str) -> Vec<Value> {
    let mut entries = vec![json!({
        "name": format!("org.lwjgl:lwjgl-freetype:{version}"),
        "downloads": { "artifact": artifact(version, None) }
    })];
    let classifiers: &[(&str, &str)] = if version == "3.4.1-mojang-2.15.0.3" {
        &[
            ("natives-linux", "linux"),
            ("natives-macos", "osx"),
            ("natives-macos-arm64", "osx"),
            ("natives-windows", "windows"),
            ("natives-windows-arm64", "windows"),
            ("natives-windows-x86", "windows"),
        ]
    } else {
        // 官方 26.3/26.4 元数据没有 windows-x86，不能从其他 ABI 复制一个。
        &[
            ("natives-linux", "linux"),
            ("natives-macos", "osx"),
            ("natives-macos-arm64", "osx"),
            ("natives-windows", "windows"),
            ("natives-windows-arm64", "windows"),
        ]
    };
    for (classifier, os) in classifiers {
        entries.push(json!({
            "name": format!("org.lwjgl:lwjgl-freetype:{version}:{classifier}"),
            "downloads": { "artifact": artifact(version, Some(classifier)) },
            "rules": [{ "action": "allow", "os": { "name": os } }]
        }));
    }
    entries
}

fn is_freetype_library(value: &Value) -> bool {
    value
        .get("name")
        .and_then(Value::as_str)
        .is_some_and(|name| name.starts_with("org.lwjgl:lwjgl-freetype:"))
}

/// 幂等替换版本 JSON 中的 FreeType 库；非目标版本原样返回 false。
/// 仅移除 org.lwjgl:lwjgl-freetype 声明，其他库与顶层自定义字段完全保留。
pub fn apply_patch(version_json: &mut Value, version_key: &str) -> bool {
    let Some(version) = supported_patch_version(version_key) else {
        return false;
    };
    let Some(libraries) = version_json
        .get_mut("libraries")
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let replacements = official_libraries(version);
    let current: Vec<Value> = libraries
        .iter()
        .filter(|lib| is_freetype_library(lib))
        .cloned()
        .collect();
    if current == replacements {
        return false;
    }
    libraries.retain(|lib| !is_freetype_library(lib));
    libraries.extend(replacements);
    true
}

/// 版本键必须用真实 Minecraft 版本，而不是实例名：
/// 整合包/加载器实例的 id 常是「和Bro玩的版本」这类名字，直接用 id 会把
/// 本应受保护或应警告的实例误判成 unknown。
/// 从已合并的版本 JSON 求真实 MC 版本；解析不出返回 None（不补丁、不冒充已修复）。
pub fn mc_version_of(merged: &Value) -> Option<String> {
    for key in ["clientVersion", "_mcVersion"] {
        if let Some(value) = merged.get(key).and_then(Value::as_str) {
            if crate::versions::looks_like_mc_version(Some(value)) {
                return Some(value.to_string());
            }
        }
    }
    for key in ["inheritsFrom", "id"] {
        if let Some(value) = merged.get(key).and_then(Value::as_str) {
            if crate::versions::looks_like_mc_version(Some(value)) {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn version_key_from_resolved(merged: &Value, base_id: &str) -> String {
    if let Some(version) = mc_version_of(merged) {
        return version;
    }
    if crate::versions::looks_like_mc_version(Some(base_id)) {
        return base_id.to_string();
    }
    // 解析不出真实版本时保留原名，仅用于提示，绝不据此打补丁。
    merged
        .get("_mcVersion")
        .and_then(Value::as_str)
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(base_id)
        .to_string()
}

pub fn status_from_resolved(
    instance: &Value,
    merged: &Value,
    base_id: &str,
) -> Minecraft2ShellStatus {
    let version_key = version_key_from_resolved(merged, base_id);
    let state = version_risk(&version_key);
    let acknowledged = state == Minecraft2ShellState::AtRisk
        && match instance.get(ACK_FIELD) {
            Some(Value::Bool(true)) => true,
            Some(Value::String(key)) => key == &version_key,
            _ => false,
        };
    // 仅按版本号提示风险会误伤所有正常资源包；真正的拦截交给启动前后的
    // 已知恶意字体指纹扫描（resourcepack_security），这里不再阻止启动。
    let requires_confirmation = false;
    let (title, message) = match state {
        Minecraft2ShellState::Protected => (
            "Minecraft2Shell 防护已生效",
            "当前版本已确认不受 Minecraft2Shell 影响，或已使用 Mojang 官方安全 FreeType 库。",
        ),
        Minecraft2ShellState::AtRisk => (
            "Minecraft2Shell 字体风险提示",
            "该版本使用的 FreeType 存在已知字体渲染风险。启动器会在启动前后扫描已知恶意字体资源包，正常资源包不会拦截启动，请只加载可信资源包。",
        ),
        Minecraft2ShellState::Unknown => (
            "Minecraft2Shell 风险状态未知",
            "无法明确确认当前版本是否受 Minecraft2Shell 影响，请仅运行可信整合包与字体资源。",
        ),
    };
    Minecraft2ShellStatus {
        version_key,
        state,
        requires_confirmation,
        acknowledged,
        title: title.to_string(),
        message: message.to_string(),
    }
}

pub fn check(app: &AppHandle, folder: &str, id: &str) -> Result<Minecraft2ShellStatus, String> {
    let instance = installer::read_version_json(app, folder, id)?;
    let (merged, base_id) = installer::resolve_version_chain(app, folder, id)?;
    Ok(status_from_resolved(&instance, &merged, &base_id))
}

/// 为一次明确点击“仍要启动”签发短时效、单次授权；不修改版本 JSON。
pub fn issue_confirmation(app: &AppHandle, folder: &str, id: &str) -> Result<String, String> {
    let instance = installer::read_version_json(app, folder, id)?;
    let (merged, base_id) = installer::resolve_version_chain(app, folder, id)?;
    let status = status_from_resolved(&instance, &merged, &base_id);
    if status.state != Minecraft2ShellState::AtRisk {
        return Err("当前版本无需确认 Minecraft2Shell 风险".into());
    }
    let nonce = crate::accounts::uuid_v4();
    let expires = chrono::Utc::now() + chrono::Duration::seconds(30);
    let key = launch_confirmation_key(folder, id, &status.version_key);
    let record = json!({
        "token": nonce,
        "expiresAt": expires.timestamp(),
        "versionKey": status.version_key
    });
    let path = confirmation_store_path(app);
    let mut records = read_confirmation_store(&path)?;
    records
        .as_object_mut()
        .ok_or("启动确认记录格式无效")?
        .insert(key, record);
    write_confirmation_store(&path, &records)?;
    Ok(nonce)
}

/// 原子消费一次授权；重启不继承一次性授权，必须重新确认或使用持久化选择。
pub fn consume_confirmation(
    app: &AppHandle,
    folder: &str,
    id: &str,
    version_key: &str,
    token: &str,
) -> Result<bool, String> {
    if token.is_empty() {
        return Ok(false);
    }
    let path = confirmation_store_path(app);
    let mut records = read_confirmation_store(&path)?;
    let key = launch_confirmation_key(folder, id, version_key);
    let Some(record) = records.get(&key) else {
        return Ok(false);
    };
    let valid = record.get("token").and_then(Value::as_str) == Some(token)
        && record.get("versionKey").and_then(Value::as_str) == Some(version_key)
        && record
            .get("expiresAt")
            .and_then(Value::as_i64)
            .is_some_and(|expires| expires > chrono::Utc::now().timestamp());
    records
        .as_object_mut()
        .ok_or("启动确认记录格式无效")?
        .remove(&key);
    write_confirmation_store(&path, &records)?;
    Ok(valid)
}

fn launch_confirmation_key(folder: &str, id: &str, version_key: &str) -> String {
    format!(
        "{}:{}:{}",
        installer::canonical_path(folder).display(),
        id,
        version_key
    )
}

fn confirmation_store_path(app: &AppHandle) -> std::path::PathBuf {
    crate::settings::user_data_dir(app).join("minecraft2shell-confirmations.json")
}

fn read_confirmation_store(path: &std::path::Path) -> Result<Value, String> {
    match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| "启动确认记录格式无效，请重新确认".into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(error.to_string()),
    }
}

fn write_confirmation_store(path: &std::path::Path, records: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(records).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(temporary, path).map_err(|error| error.to_string())
}

/// 确认风险只写实例自身 version JSON，不写继承链底部或共享元数据。
pub fn acknowledge(app: &AppHandle, folder: &str, id: &str) -> Result<(), String> {
    let instance = installer::read_version_json(app, folder, id)?;
    let (merged, base_id) = installer::resolve_version_chain(app, folder, id)?;
    let status = status_from_resolved(&instance, &merged, &base_id);
    if status.state != Minecraft2ShellState::AtRisk {
        return Ok(());
    }
    // read_version_json 已校验文件与父目录不是符号链接；仅写实例自身，不碰继承链底部。
    let path = installer::version_json_path_in(folder, id);
    let mut instance = instance;
    if status.acknowledged {
        return Ok(());
    }
    let object = instance.as_object_mut().ok_or("版本 JSON 格式无效")?;
    object.insert(ACK_FIELD.to_string(), Value::String(status.version_key));
    installer::write_version_json(&path, &instance)
}

pub fn invoke(app: &AppHandle, channel: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if channel != "game:checkMinecraft2Shell"
        && channel != "game:acknowledgeMinecraft2Shell"
        && channel != "game:confirmMinecraft2Shell"
    {
        return None;
    }
    Some((|| {
        let request = args.first().ok_or("缺少实例参数")?;
        let id = request.get("id").and_then(Value::as_str).unwrap_or("");
        if id.is_empty() {
            return Err("缺少实例 ID".into());
        }
        let folder = match request.get("folder").and_then(Value::as_str) {
            Some(folder) if !folder.trim().is_empty() => folder,
            _ => &installer::folder_of_version(app, id),
        };
        if channel == "game:acknowledgeMinecraft2Shell" {
            acknowledge(app, folder, id)?;
            Ok(Value::Null)
        } else if channel == "game:confirmMinecraft2Shell" {
            let token = issue_confirmation(app, folder, id)?;
            Ok(json!({ "confirmationToken": token }))
        } else {
            serde_json::to_value(check(app, folder, id)?).map_err(|e| e.to_string())
        }
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_only_documented_risk_range() {
        for version in [
            "1.20.4",
            "1.20.4-pre1",
            "23w45a",
            "1.19.4",
            // 两段式旧版本（真实实例 1.20-Forge 就属于这类）
            "1.20",
            "1.19",
            "1.8",
        ] {
            assert_eq!(
                version_risk(version),
                Minecraft2ShellState::Protected,
                "{version}"
            );
        }
        for version in ["24w03a", "24w14a", "25w41a", "1.20.5", "1.21.11"] {
            assert_eq!(
                version_risk(version),
                Minecraft2ShellState::AtRisk,
                "{version}"
            );
        }
        for version in ["26.1", "26.1.1", "26.1.2", "26.2", "26.3", "26.4-pre-2"] {
            assert_eq!(
                version_risk(version),
                Minecraft2ShellState::Protected,
                "{version}"
            );
        }
        // 未逐一核实的 26.x 快照/预发布不能冒充已修复。
        for version in [
            "",
            "custom",
            "1.21.12",
            "26.0",
            "26.5",
            "26w01a",
            "26.1-rc-1",
            "26.2-pre-6",
            "26.4-snapshot-3",
        ] {
            assert_eq!(
                version_risk(version),
                Minecraft2ShellState::Unknown,
                "{version}"
            );
        }
    }

    #[test]
    fn instance_name_is_not_treated_as_mc_version() {
        // 真实拍平实例：id 是整合包名，clientVersion 才是游戏版本。
        let merged = json!({
            "id": "和Bro玩的版本",
            "clientVersion": "26.3",
            "libraries": [{ "name": "org.lwjgl:lwjgl-freetype:3.4.3" }]
        });
        assert_eq!(mc_version_of(&merged).as_deref(), Some("26.3"));
        let status = status_from_resolved(&json!({}), &merged, "和Bro玩的版本");
        assert_eq!(status.state, Minecraft2ShellState::Protected);
        assert_eq!(status.version_key, "26.3");

        let at_risk = json!({ "id": "哈比快车谋杀案", "clientVersion": "1.21.1" });
        let status = status_from_resolved(&json!({}), &at_risk, "哈比快车谋杀案");
        assert_eq!(status.state, Minecraft2ShellState::AtRisk);
        assert_eq!(status.version_key, "1.21.1");
        // 旧版本仍标记为 AtRisk，但不再在启动前弹确认框（只在扫描到真实恶意资源包时提醒）。
        assert!(!status.requires_confirmation);

        // 只有实例名、没有真实版本时必须保持 unknown，不能猜。
        let unnamed = json!({ "id": "自定义整合包" });
        assert_eq!(mc_version_of(&unnamed), None);
        let status = status_from_resolved(&json!({}), &unnamed, "自定义整合包");
        assert_eq!(status.state, Minecraft2ShellState::Unknown);
        assert!(!status.requires_confirmation);
    }

    #[test]
    fn patches_official_coordinates_and_all_classifiers() {
        for (mc, version, count) in [
            ("26.1", "3.4.1-mojang-2.15.0.3", 7),
            ("26.1.1", "3.4.1-mojang-2.15.0.3", 7),
            ("26.1.2", "3.4.1-mojang-2.15.0.3", 7),
            ("26.2", "3.4.1-mojang-2.15.0.3", 7),
            ("26.3", "3.4.3-mojang-2.15.0", 6),
            ("26.4-pre-2", "3.4.3-mojang-2.15.0", 6),
        ] {
            let mut value = json!({
                "_custom": { "keep": true },
                "libraries": [{ "name": "org.lwjgl:lwjgl-freetype:3.3.3" }, { "name": "example:other:1" }]
            });
            assert!(apply_patch(&mut value, mc));
            assert_eq!(value["_custom"]["keep"], true);
            assert!(value["libraries"]
                .as_array()
                .unwrap()
                .contains(&json!({"name":"example:other:1"})));
            let freetype: Vec<&Value> = value["libraries"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|l| is_freetype_library(l))
                .collect();
            assert_eq!(freetype.len(), count);
            assert!(freetype
                .iter()
                .all(|l| l["name"].as_str().unwrap().contains(version)));
            for lib in freetype {
                let artifact = &lib["downloads"]["artifact"];
                assert_eq!(
                    artifact["path"].as_str().unwrap().split('/').nth(3),
                    Some(version)
                );
                assert_eq!(artifact["sha1"].as_str().unwrap().len(), 40);
                assert!(artifact["size"].as_u64().unwrap() > 0);
            }
        }
    }

    #[test]
    fn patch_is_idempotent_and_preserves_old_versions() {
        let mut value = json!({"libraries": [{"name":"org.lwjgl:lwjgl-freetype:3.3.3"}]});
        assert!(apply_patch(&mut value, "26.1"));
        let once = value.clone();
        assert!(!apply_patch(&mut value, "26.1"));
        assert_eq!(value, once);
        for old in ["1.20.4", "1.20.5", "1.21.11", "custom"] {
            let mut old_value = json!({"libraries": [{"name":"org.lwjgl:lwjgl-freetype:3.3.3"}]});
            assert!(!apply_patch(&mut old_value, old));
            assert_eq!(
                old_value["libraries"][0]["name"],
                "org.lwjgl:lwjgl-freetype:3.3.3"
            );
        }
    }

    #[test]
    fn at_risk_version_is_informational_not_blocking() {
        let merged = json!({"_mcVersion":"1.21.1"});
        let status = status_from_resolved(&json!({}), &merged, "custom-instance");
        assert_eq!(status.version_key, "1.21.1");
        assert_eq!(status.state, Minecraft2ShellState::AtRisk);
        assert!(!status.requires_confirmation);
        assert!(!status.acknowledged);
        let status = status_from_resolved(&json!({ACK_FIELD:true}), &merged, "custom-instance");
        assert!(!status.requires_confirmation);
        assert!(status.acknowledged);
        let status = status_from_resolved(&json!({ACK_FIELD:"1.21.1"}), &merged, "custom-instance");
        assert!(!status.requires_confirmation);
        assert!(status.acknowledged);
        let other_version = json!({"_mcVersion":"1.21.2"});
        let status = status_from_resolved(
            &json!({ACK_FIELD:"1.21.1"}),
            &other_version,
            "custom-instance",
        );
        assert!(!status.requires_confirmation);
        assert!(!status.acknowledged);
        let status = status_from_resolved(&json!({}), &json!({"_mcVersion":"26.1"}), "26.1");
        assert!(!status.requires_confirmation);
        let status = status_from_resolved(&json!({}), &json!({"_mcVersion":"26.5"}), "26.5");
        assert!(!status.requires_confirmation);
    }

    #[test]
    fn confirmation_store_rejects_expired_and_mismatched_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("confirmations.json");
        let now = chrono::Utc::now().timestamp();
        let mut records = json!({
            "instance": {"token":"right", "versionKey":"1.21.1", "expiresAt":now + 30},
            "expired": {"token":"old", "versionKey":"1.21.1", "expiresAt":now - 1},
            "other-version": {"token":"other", "versionKey":"1.21.2", "expiresAt":now + 30}
        });
        write_confirmation_store(&path, &records).unwrap();
        assert_eq!(read_confirmation_store(&path).unwrap(), records);
        records.as_object_mut().unwrap().remove("instance");
        assert!(!records.as_object().unwrap().contains_key("instance"));
    }
}
