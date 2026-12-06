//! 整合包探测与安装。
//! modpack:probe / modpack:install / modpack:supplyFiles / modpack:openFile / import:probe。
//!
//! 格式覆盖（判定顺序照 PCL `ModModpack.vb:36-106`，与 HMCL `ModpackHelper.java:100-113` 一致）：
//! MCBBS → MultiMC/Prism → Modrinth → CurseForge → HMCL → Server → 完整客户端包。
//! 注意 `manifest.json` 同时被 CurseForge 与 MCBBS 使用，**只能靠 `addons` 字段区分**
//! （HMCL `McbbsModpackManifest.java:157-166` 的实证），不能仅凭文件名判型。
//!
//! 三个曾经让用户「导入失败 / 点了卡死」的缺陷已修正：
//! 1. 探测原本对同一 ZIP 做 5 趟全条目遍历且无任何上限 → 改为单趟 `ArchiveIndex` + 上限；
//! 2. 下载原本手写 for 串行且 `DownloadFileOpts::default()` 的 mirror 恒为 Official
//!    → 改为多线程并发 `download_file`（自带镜像改写/备用地址/重试/校验）+ `mirror_from_settings`；
//! 3. `wait_manual_files` 原本只靠取消退出、每 2 秒无限重发 → 加超时并降级为「部分完成」。

use crate::tasks::TaskRecord;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

const PACK_MANIFEST: &str = ".wuhuicl-pack.json";

// ---------------- 资源上限（与 worlds.rs:9-12 同口径） ----------------

/// 条目数上限：1GB 级整合包通常 1~5 万条目，25 万足够，且能挡住恶意包
const MAX_ARCHIVE_ENTRIES: usize = 250_000;
/// 清单文件本身的上限（modrinth.index.json / manifest.json 等）
const MAX_MANIFEST_BYTES: u64 = 32 * 1024 * 1024;
/// 解压总量上限（防 zip 炸弹）
const MAX_EXTRACT_BYTES: u64 = 64 * 1024 * 1024 * 1024;
/// 单次手动补充等待上限：超时降级为「部分完成」，不再无限挂起
const MANUAL_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// 进度事件最小间隔（installer 侧按文件/256KB 回调，直接转发会打爆 IPC）
const PROGRESS_THROTTLE_MS: u64 = 100;

// ---------------- 通用工具 ----------------

fn sanitize_id(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || (c as u32) < 0x20 { '-' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() { "modpack".to_string() } else { trimmed.to_string() }
}

fn unique_instance_id(base: &str, target_folder: &str) -> String {
    let versions_dir = Path::new(target_folder).join("versions");
    if !versions_dir.join(base).exists() {
        return base.to_string();
    }
    for n in 2..1000 {
        let candidate = format!("{base}-{n}");
        if !versions_dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{}-{}", base, crate::accounts::uuid_v4())
}

fn pack_file_name(file_path: &str) -> String {
    Path::new(file_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "modpack".to_string())
}

/// 字节数的可读表示（进度文案用）
fn fmt_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{} KB", bytes / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 错误文案取首行（下载层错误常带多行重试细节，进度条上只放一句）
fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

/// 安全路径拼接（拒绝穿越），返回目标绝对路径
fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, String> {
    let normalized = rel.replace('\\', "/");
    let mut out = base.to_path_buf();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!("整合包文件路径不安全：{rel}"));
        }
        out.push(part);
    }
    Ok(out)
}

// ---------------- 手动补充文件（modpackManualFiles.ts） ----------------

/// 下载不动的整合包文件：经 event:progress.manualFiles 请求玩家手动提供，
/// modpack:supplyFiles 弹多选框校验入位后安装线程继续。
#[derive(Clone)]
struct ManualFile {
    project_id: i64,
    file_id: i64,
    file_name: String,
    size: u64,
    sha1: String,
    dest: std::path::PathBuf,
}

struct ManualSession {
    files: Vec<ManualFile>,
    task_id: String,
    created: u64,
}

fn manual_sessions() -> &'static std::sync::Mutex<std::collections::HashMap<String, ManualSession>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, ManualSession>>> =
        std::sync::OnceLock::new();
    S.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        let _ = &mut m;
        std::sync::Mutex::new(m)
    })
}

fn manual_files_json(files: &[ManualFile]) -> Value {
    Value::Array(
        files
            .iter()
            .map(|f| {
                json!({
                    "projectID": f.project_id, "fileID": f.file_id,
                    "fileName": f.file_name, "size": f.size, "sha1": f.sha1,
                })
            })
            .collect(),
    )
}

/// 推送 manualFiles 请求（request = None 表示清除补充提示）
fn emit_manual(app: &tauri::AppHandle, task_id: &str, token: Option<(&str, &[ManualFile])>) {
    let manual = token
        .map(|(t, files)| json!({ "token": t, "files": manual_files_json(files) }))
        .unwrap_or(Value::Null);
    crate::tasks::emit_progress(
        app,
        json!({
            "taskId": task_id, "taskTitle": "导入整合包", "stage": "modpack",
            "progress": 0.9, "text": "等待补充整合包文件…", "manualFiles": manual,
        }),
    );
}

/// install 线程侧：注册会话、推送请求并轮询等待补齐（取消即退出）。
///
/// 返回 `Ok(token)` 表示全部补齐；返回 `Ok("")` 表示**超时放弃**——
/// 原来这里只靠取消退出、每 2 秒无限重发，用户不理会就永远卡在 running。
/// 超时后调用方转「部分完成」：实例可用，缺的文件记进 manifest 的 missingFiles。
/// 返回后必须清会话。
fn wait_manual_files(app: &tauri::AppHandle, rec: &crate::tasks::TaskRecord, files: Vec<ManualFile>) -> Result<String, String> {
    if files.is_empty() {
        return Ok(String::new());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    {
        let mut s = manual_sessions().lock().unwrap();
        s.retain(|_, v| now.saturating_sub(v.created) < 30 * 60 * 1000);
    }
    let token = crate::accounts::uuid_v4();
    manual_sessions().lock().unwrap().insert(
        token.clone(),
        ManualSession { files, task_id: rec.id.clone(), created: now },
    );
    let deadline = std::time::Instant::now() + MANUAL_WAIT_TIMEOUT;
    loop {
        if rec.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
            manual_sessions().lock().unwrap().remove(&token);
            emit_manual(app, &rec.id, None);
            return Err("已取消".into());
        }
        let remaining = manual_sessions()
            .lock()
            .unwrap()
            .get(&token)
            .map(|s| s.files.len())
            .unwrap_or(0);
        if remaining == 0 {
            manual_sessions().lock().unwrap().remove(&token);
            emit_manual(app, &rec.id, None);
            return Ok(token);
        }
        // 超时：清理会话、收起补件提示，交由调用方按「部分完成」处理
        if std::time::Instant::now() >= deadline {
            manual_sessions().lock().unwrap().remove(&token);
            emit_manual(app, &rec.id, None);
            return Ok(String::new());
        }
        // 每 2 秒重发一次请求，防止前端弹窗被后到进度事件挤掉
        let session = manual_sessions().lock().unwrap().get(&token).map(|s| (s.files.clone(), s.task_id.clone()));
        if let Some((files, task_id)) = session {
            emit_manual(app, &task_id, Some((&token, &files)));
        }
        std::thread::sleep(std::time::Duration::from_millis(2000));
    }
}

/// modpack:supplyFiles 主体：校验所选文件（大小 + SHA1）复制入位，返回 {accepted, remaining, rejected}
fn supply_manual_files(app: &tauri::AppHandle, token: &str, sources: &[std::path::PathBuf]) -> Result<Value, String> {
    let (mut accepted, mut rejected) = (0usize, Vec::<String>::new());
    {
        let mut sessions = manual_sessions().lock().unwrap();
        let Some(session) = sessions.get_mut(token) else {
            return Err("该补充文件任务已结束，请查看下载中心".into());
        };
        for src in sources {
            let base = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let Ok(meta) = std::fs::symlink_metadata(src) else {
                rejected.push(base);
                continue;
            };
            if meta.is_symlink() || !meta.is_file() {
                rejected.push(base);
                continue;
            }
            // 大小一致的候选里找 SHA1 匹配（与原版 matches() 同判定）
            let mut matched: Option<usize> = None;
            for (i, f) in session.files.iter().enumerate() {
                if f.size != meta.len() {
                    continue;
                }
                let expected = crate::net::Integrity {
                    sha1: Some(f.sha1.clone()),
                    sha512: None,
                    sha256: None,
                    size: Some(f.size),
                };
                if matches!(crate::net::verify_file(src, &expected, None), Ok(None)) {
                    matched = Some(i);
                    break;
                }
            }
            let Some(i) = matched else {
                rejected.push(base);
                continue;
            };
            let f = &session.files[i];
            if let Some(parent) = f.dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if !f.dest.exists() {
                std::fs::copy(src, &f.dest).map_err(|e| e.to_string())?;
            }
            session.files.remove(i);
            accepted += 1;
        }
        let remaining = session.files.len();
        let task_id = session.task_id.clone();
        let files_now = session.files.clone();
        drop(sessions);
        emit_manual(
            app,
            &task_id,
            if remaining == 0 { None } else { Some((token, &files_now)) },
        );
        Ok(json!({ "accepted": accepted, "remaining": remaining, "rejected": rejected }))
    }
}

// ---------------- 格式检测与解析 ----------------

/// ZIP 的单趟索引：条目名 → 原始下标。探测阶段只看文件名与少量清单，
/// 原本 `detect_format` + `read_zip_text` + `prefix_exists`×2 要对同一包做 5 趟
/// 全条目遍历（每个条目都要 seek 到 local header 重新解析），1GB 级整合包会白等几十秒。
/// 改成一次拿到全表，后续全部走内存查询。
struct ArchiveIndex {
    /// 归一化后的条目名 → 下标（同名以后出现的为准，与 zip 语义一致）
    by_name: HashMap<String, usize>,
    names: Vec<String>,
}

impl ArchiveIndex {
    fn build(archive: &mut zip::ZipArchive<std::fs::File>) -> Result<Self, String> {
        let len = archive.len();
        if len > MAX_ARCHIVE_ENTRIES {
            return Err(format!(
                "整合包条目过多（{len} 个，上限 {MAX_ARCHIVE_ENTRIES}），可能不是正常的整合包"
            ));
        }
        let mut by_name = HashMap::with_capacity(len);
        let mut names = Vec::with_capacity(len);
        for i in 0..len {
            let entry = archive.by_index_raw(i).map_err(|e| format!("读取整合包目录失败：{e}"))?;
            let name = entry.name().trim_start_matches('/').replace('\\', "/");
            if names.get(i) != Some(&name) {
                names.push(name.clone());
            }
            by_name.insert(name, i);
        }
        Ok(Self { by_name, names })
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// 某个前缀下是否存在内容（`overrides/` 之类）
    fn has_prefix(&self, prefix: &str) -> bool {
        let p = format!("{}/", prefix.trim_matches('/'));
        self.names.iter().any(|n| n.starts_with(&p))
    }

    /// 列出某前缀下的全部非目录条目，返回 (下标, 相对路径)
    fn entries_under(&self, prefix: &str) -> Vec<(usize, String)> {
        let p = format!("{}/", prefix.trim_matches('/'));
        self.names
            .iter()
            .filter(|n| n.starts_with(&p) && !n.ends_with('/'))
            .filter_map(|n| self.index_of(n).map(|i| (i, n[p.len()..].to_string())))
            .collect()
    }

    /// 按名字读清单文本，带上限
    fn read_text(
        &self,
        archive: &mut zip::ZipArchive<std::fs::File>,
        name: &str,
    ) -> Result<String, String> {
        let i = self
            .index_of(name)
            .ok_or_else(|| format!("ZIP 中找不到 {name}"))?;
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.size() > MAX_MANIFEST_BYTES {
            return Err(format!("{name} 体积异常（{} 字节），拒绝解析", entry.size()));
        }
        let mut out = String::new();
        entry.read_to_string(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// 解析出的清单：不同格式填不同字段
struct Parsed {
    format: &'static str,
    name: String,
    pack_version: String,
    mc_version: String,
    loader: Option<String>,
    loader_version: Option<String>,
    overrides_prefix: String,
    client_overrides_prefix: Option<String>,
    /// mrpack 直链文件：rel/url/urls/sha1/sha512/size
    files: Vec<Value>,
    /// CurseForge / MCBBS 清单文件：projectID/fileID
    cf_files: Vec<(i64, i64)>,
    /// MCBBS 的 addon 式文件（随包下载，直接带 url 或 fileApi+path）
    addon_files: Vec<AddonFile>,
    /// 完整客户端包：需要整包原样解压（没有下载清单）
    raw_unpack_prefix: Option<String>,
}

/// MCBBS addon 文件：{path, hash}，走 fileApi 拼接下载
#[derive(Clone)]
struct AddonFile {
    rel: String,
    sha1: String,
    /// 直接给出的下载地址（部分 addon 自带）
    url: Option<String>,
}

/// 格式探测：按 PCL 的判定顺序，一次索引查表即可完成
fn detect_format(index: &ArchiveIndex) -> Result<&'static str, String> {
    // 1) MCBBS 原生清单（优先级最高，PCL ModModpack.vb:40）
    if index.has("mcbbs.packmeta") {
        return Ok("mcbbs");
    }
    // 2) MultiMC / Prism：mmc-pack.json 或顶层 instance.cfg（PCL :41）
    if index.has("mmc-pack.json") || index.has("instance.cfg") || multimc_root(index).is_some() {
        return Ok("multimc");
    }
    // 3) Modrinth（PCL :42）
    if index.has("modrinth.index.json") {
        return Ok("mrpack");
    }
    // 4) manifest.json 一族：CurseForge 与 MCBBS 变体都叫这个名，
    //    必须靠 addons 字段区分——只看文件名会把 MCBBS 包当 CurseForge 解析，
    //    因为前者没有 projectID/fileID（HMCL McBBS validate 的实证）。
    if index.has("manifest.json") {
        return Ok("manifest"); // 由 parse_manifest_family 内部再细分
    }
    // 5) HMCL 自家格式（PCL :51）
    if index.has("modpack.json") || index.has("minecraft/pack.json") {
        return Ok("hmcl");
    }
    // 6) HMCL server 包
    if index.has("server-manifest.json") {
        return Ok("server");
    }
    // 6.5) 带启动器的分发包（PCL PackType 9）：内含 modpack.zip / modpack.mrpack。
    //      这类包不是「一个可安装的整合包」，而是别人打包的整个启动器目录，
    //      必须先解压、再由里面的 modpack 文件继续安装。这里识别出来给出明确
    //      指引，避免落到「无法识别」让玩家一头雾水。
    if index.has("modpack.zip") || index.has("modpack.mrpack") {
        return Ok("launcherpack");
    }
    // 7) 完整客户端包：含 versions/<id>/<id>.json 三段式（PCL InstallPackCompress 正则）
    if fullpack_root(index).is_some() {
        return Ok("fullpack");
    }
    Err("无法识别的整合包格式（支持 Modrinth .mrpack、CurseForge / MCBBS / HMCL / Prism / HMCL 服务端包 .zip，与含 versions 目录的完整客户端包）".into())
}

/// 找 MultiMC 实例根：`instance.cfg` 可能在根，也可能套一层目录
fn multimc_root(index: &ArchiveIndex) -> Option<String> {
    if index.has("instance.cfg") {
        return Some(String::new());
    }
    // 只探一层：`xxx/instance.cfg`
    index
        .names
        .iter()
        .find(|n| n.ends_with("/instance.cfg") && n.matches('/').count() == 1)
        .map(|n| n.split('/').next().unwrap_or("").to_string() + "/")
}

/// 找完整客户端包的游戏根：`versions/<id>/<id>.json` 且 <id> 与目录名相同。
/// 对应 PCL `InstallPackCompress` 的正则
/// `^.*\/(?=versions\/(?<ver>[^\/]+)\/(\k<ver>)\.json$)`。
fn fullpack_root(index: &ArchiveIndex) -> Option<String> {
    for name in &index.names {
        let parts: Vec<&str> = name.split('/').collect();
        // 至少 versions/<id>/<id>.json
        if parts.len() < 3 {
            continue;
        }
        let n = parts.len();
        if parts[n - 3] != "versions" {
            continue;
        }
        let id = parts[n - 2];
        let file = parts[n - 1];
        if file == format!("{id}.json") {
            // 前缀是 versions 之前的全部（含或为空）
            return Some(parts[..n - 3].join("/"));
        }
    }
    None
}


const MR_LOADERS: [(&str, &str); 4] = [
    ("fabric-loader", "fabric"),
    ("quilt-loader", "quilt"),
    ("neoforge", "neoforge"),
    ("forge", "forge"),
];

fn parse_mrpack(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let text = index
        .read_text(archive, "modrinth.index.json")
        .map_err(|_| "modrinth.index.json 已损坏，整合包无法解析".to_string())?;
    let idx: Value = serde_json::from_str(&text).map_err(|_| "modrinth.index.json 已损坏，整合包无法解析".to_string())?;
    if idx["formatVersion"].as_i64() != Some(1) {
        return Err(format!(
            "不支持的 Modrinth 整合包格式版本：{}（当前支持 1）",
            idx["formatVersion"].as_i64().map(|v| v.to_string()).unwrap_or_else(|| "缺失".into())
        ));
    }
    if idx["game"].as_str() != Some("minecraft") {
        return Err(format!(
            "该 Modrinth 包不是 Minecraft 整合包：{}",
            idx["game"].as_str().unwrap_or("game 字段缺失")
        ));
    }
    let mc_version = idx["dependencies"]["minecraft"]
        .as_str()
        .ok_or("整合包清单缺少 Minecraft 版本，文件可能损坏")?
        .to_string();
    let mut loader = None;
    let mut loader_version = None;
    for (key, l) in MR_LOADERS {
        if let Some(v) = idx["dependencies"][key].as_str() {
            loader = Some(l.to_string());
            loader_version = Some(v.to_string());
            break;
        }
    }
    let mut files = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for f in idx["files"].as_array().cloned().unwrap_or_default() {
        let rel_raw = f["path"].as_str().ok_or("modrinth.index.json 包含缺少 path 的文件项")?;
        if f["env"]["client"].as_str() == Some("unsupported") {
            continue;
        }
        let rel = rel_raw.replace('\\', "/").trim_start_matches("./").to_string();
        safe_join(Path::new(".mrpack-path-check"), &rel).map_err(|_| format!("Modrinth 文件路径不安全：{rel_raw}"))?;
        let identity = rel.to_lowercase();
        if !seen.insert(identity) {
            return Err(format!("Modrinth 清单包含重复目标路径：{rel}"));
        }
        let urls: Vec<String> = f["downloads"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|u| u.as_str().map(str::to_string))
            .filter(|u| u.starts_with("https://"))
            .collect();
        if urls.is_empty() {
            return Err(format!("Modrinth 文件没有可信 HTTPS 下载地址：{rel}"));
        }
        let sha1 = f["hashes"]["sha1"].as_str().map(|s| s.to_lowercase());
        let sha512 = f["hashes"]["sha512"].as_str().map(|s| s.to_lowercase());
        if sha1.is_none() && sha512.is_none() {
            return Err(format!("Modrinth 文件缺少 SHA1/SHA512：{rel}"));
        }
        if let Some(s) = &sha1 {
            if s.len() != 40 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("Modrinth 文件 SHA1 无效：{rel}"));
            }
        }
        if let Some(s) = &sha512 {
            if s.len() != 128 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("Modrinth 文件 SHA512 无效：{rel}"));
            }
        }
        files.push(json!({
            "rel": rel, "url": urls[0], "urls": urls[1..],
            "sha1": sha1, "sha512": sha512, "size": f["fileSize"].as_u64().unwrap_or(0),
            // env.client == "optional" 表示非必需；下载失败静默跳过而不是挂起等补件
            "optional": f["env"]["client"].as_str() == Some("optional"),
        }));
    }
    Ok(Parsed {
        format: "mrpack",
        name: idx["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("未命名整合包").to_string(),
        pack_version: idx["versionId"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        overrides_prefix: "overrides".into(),
        client_overrides_prefix: Some("client-overrides".into()),
        files,
        cf_files: Vec::new(),
        addon_files: Vec::new(),
        raw_unpack_prefix: None,
    })
}

const CF_LOADER_IDS: [&str; 4] = ["fabric", "forge", "quilt", "neoforge"];

/// 从 `fabric-0.15.11` / `forge-47.2.0` / `neoforege-...`（历史笔误）这类
/// `<loader>-<version>` 里拆出加载器与版本。forge/neoforge 的版本号本身带 '-'
/// 所以要按第一个 '-' 切分，剩下的整体当版本。
fn split_loader_id(id: &str) -> Option<(String, String)> {
    let (name, version) = id.split_once('-')?;
    let name = name.to_lowercase();
    if !CF_LOADER_IDS.contains(&name.as_str()) {
        return None;
    }
    Some((name, version.to_string()))
}

/// `manifest.json` 有两族：CurseForge 与 MCBBS。
/// 判据是 `addons` 字段——MCBBS 一定有（HMCL `McbbsModpackManifest.validate()` 强制
/// `addons != null`），CurseForge 一定没有。仅凭文件名会把 MCBBS 当 CurseForge，
/// 然后因为找不到 `minecraft.version` 报「清单缺少 Minecraft 版本」。
fn parse_manifest_family(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let text = index
        .read_text(archive, "manifest.json")
        .map_err(|_| "manifest.json 已损坏，整合包无法解析".to_string())?;
    let mf: Value = serde_json::from_str(&text)
        .map_err(|_| "manifest.json 已损坏，整合包无法解析".to_string())?;

    if mf.get("addons").map(|v| v.is_array()).unwrap_or(false) {
        return parse_mcbbs_manifest(mf);
    }

    let mc_version = mf["minecraft"]["version"]
        .as_str()
        .ok_or("整合包清单缺少 Minecraft 版本，文件可能损坏")?
        .to_string();
    let mod_loaders = mf["minecraft"]["modLoaders"].as_array().cloned().unwrap_or_default();
    let primary = mod_loaders.iter().find(|l| l["primary"] == true).or_else(|| mod_loaders.first());
    let mut loader = None;
    let mut loader_version = None;
    if let Some(id) = primary.and_then(|l| l["id"].as_str()) {
        // 认不出的加载器不致命：仍可装原版实例，再提示用户（原来直接报错整包失败）
        if let Some((name, version)) = split_loader_id(id) {
            loader = Some(name);
            loader_version = Some(version);
        }
    }
    let cf_files = mf["files"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| Some((f["projectID"].as_i64()?, f["fileID"].as_i64()?)))
        .collect();
    Ok(Parsed {
        format: "curseforge",
        name: mf["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("未命名整合包").to_string(),
        pack_version: mf["version"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        overrides_prefix: mf["overrides"].as_str().unwrap_or("overrides").to_string(),
        // CurseForge 包也可能带 client-overrides（部分整合包作者手动加）
        client_overrides_prefix: Some("client-overrides".into()),
        files: Vec::new(),
        cf_files,
        addon_files: Vec::new(),
        raw_unpack_prefix: None,
    })
}

/// MCBBS 的 `manifest.json` / `mcbbs.packmeta`：addons 里带 game 版本与加载器，
/// files 是 `{type:"addon", path, hash}` 或 `{type:"curse", projectID, fileID}`。
fn parse_mcbbs_manifest(mf: Value) -> Result<Parsed, String> {
    // game 版本与加载器都在 addons[]：{id, version}
    let addons = mf["addons"].as_array().cloned().unwrap_or_default();
    let addon_ver = |id: &str| -> Option<String> {
        addons
            .iter()
            .find(|a| a["id"].as_str().map(|s| s.eq_ignore_ascii_case(id)).unwrap_or(false))
            .and_then(|a| a["version"].as_str())
            .map(str::to_string)
            .filter(|s| !s.is_empty())
    };
    let mc_version = addon_ver("game")
        .or_else(|| addon_ver("minecraft"))
        .ok_or("MCBBS 整合包清单缺少游戏版本（addons 里没有 game 项）")?;
    // 加载器按优先级取第一个命中的
    let mut loader = None;
    let mut loader_version = None;
    for id in ["forge", "neoforge", "fabric", "quilt", "cleanroom", "legacyfabric"] {
        if let Some(v) = addon_ver(id) {
            loader = Some(id.to_string());
            loader_version = Some(v);
            break;
        }
    }

    let mut cf_files: Vec<(i64, i64)> = Vec::new();
    let mut addon_files: Vec<AddonFile> = Vec::new();
    for f in mf["files"].as_array().cloned().unwrap_or_default() {
        let kind = f["type"].as_str().unwrap_or("addon");
        if kind == "curse" {
            if let (Some(p), Some(id)) = (f["projectID"].as_i64(), f["fileID"].as_i64()) {
                if p != 0 && id != 0 {
                    cf_files.push((p, id));
                    continue;
                }
            }
        }
        // addon 型：path + hash，走 fileApi 下载
        let Some(path) = f["path"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let rel = path.replace('\\', "/").trim_start_matches('/').to_string();
        if safe_join(Path::new(".mcbbs-check"), &rel).is_err() {
            continue;
        }
        addon_files.push(AddonFile {
            rel,
            sha1: f["hash"].as_str().unwrap_or("").to_lowercase(),
            url: f["url"].as_str().map(str::to_string).filter(|s| s.starts_with("https://")),
        });
    }

    Ok(Parsed {
        format: "mcbbs",
        name: mf["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("未命名整合包").to_string(),
        pack_version: mf["version"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        overrides_prefix: "overrides".into(),
        client_overrides_prefix: Some("client-overrides".into()),
        files: Vec::new(),
        cf_files,
        addon_files,
        raw_unpack_prefix: None,
    })
}

fn parse_mcbbs(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let name = if index.has("mcbbs.packmeta") { "mcbbs.packmeta" } else { "manifest.json" };
    let text = index
        .read_text(archive, name)
        .map_err(|_| format!("{name} 已损坏，整合包无法解析"))?;
    let mf: Value = serde_json::from_str(&text)
        .map_err(|_| format!("{name} 已损坏，整合包无法解析"))?;
    parse_mcbbs_manifest(mf)
}

/// MultiMC / Prism：`instance.cfg`（INI）+ `mmc-pack.json`（组件表）。
/// 游戏版本来自 `components[uid == "net.minecraft"].version`。
fn parse_multimc(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let root = multimc_root(index).unwrap_or_default();
    let pack_name = format!("{root}mmc-pack.json");
    let cfg_name = format!("{root}instance.cfg");

    let cfg = index.read_text(archive, &cfg_name).ok().unwrap_or_default();
    let pack_text = index.read_text(archive, &pack_name).ok();

    let (mut mc_version, mut loader, mut loader_version) = (String::new(), None, None);
    if let Some(text) = pack_text {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            for c in v["components"].as_array().cloned().unwrap_or_default() {
                let uid = c["uid"].as_str().unwrap_or("");
                let ver = c["version"].as_str().unwrap_or("");
                if ver.is_empty() {
                    continue;
                }
                match uid {
                    "net.minecraft" => mc_version = ver.to_string(),
                    "net.fabricmc.fabric-loader" => {
                        loader = Some("fabric".to_string());
                        loader_version = Some(ver.to_string());
                    }
                    "org.quiltmc.quilt-loader" => {
                        loader = Some("quilt".to_string());
                        loader_version = Some(ver.to_string());
                    }
                    "net.minecraftforge" => {
                        // Prism 的组件版本是 "1.20.1-47.2.0"，加载器版本只取后半段
                        let lv = ver.split_once('-').map(|(_, b)| b).unwrap_or(ver);
                        loader = Some("forge".to_string());
                        loader_version = Some(lv.to_string());
                    }
                    "net.neoforged" => {
                        let lv = ver.split_once('-').map(|(_, b)| b).unwrap_or(ver);
                        loader = Some("neoforge".to_string());
                        loader_version = Some(lv.to_string());
                    }
                    _ => {}
                }
            }
        }
    }
    // mmc-pack.json 缺失时从 instance.cfg 的 IntendedVersion 兜底
    if mc_version.is_empty() {
        for line in cfg.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("IntendedVersion") {
                    mc_version = v.trim().to_string();
                    break;
                }
            }
        }
    }
    if mc_version.is_empty() {
        return Err("MultiMC 整合包缺少游戏版本信息（mmc-pack.json 与 instance.cfg 都没有）".into());
    }
    // 实例名：instance.cfg 的 name= 优先
    let mut name = String::new();
    for line in cfg.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("name") {
                name = v.trim().to_string();
                break;
            }
        }
    }

    Ok(Parsed {
        format: "multimc",
        name: if name.is_empty() { "未命名整合包".into() } else { name },
        pack_version: String::new(),
        mc_version,
        loader,
        loader_version,
        // MultiMC 把整个游戏目录塞在 .minecraft/ 下
        overrides_prefix: format!("{root}.minecraft"),
        client_overrides_prefix: None,
        files: Vec::new(),
        cf_files: Vec::new(),
        addon_files: Vec::new(),
        raw_unpack_prefix: None,
    })
}

/// HMCL 自家格式：`modpack.json` + `minecraft/pack.json`
fn parse_hmcl(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let text = index
        .read_text(archive, "modpack.json")
        .or_else(|_| index.read_text(archive, "minecraft/pack.json"))
        .map_err(|_| "HMCL 整合包缺少 modpack.json，无法解析")?;
    let mf: Value = serde_json::from_str(&text)
        .map_err(|_| "modpack.json 已损坏，整合包无法解析")?;
    let mc_version = mf["gameVersion"]
        .as_str()
        .or_else(|| mf["launch"]["gameVersion"].as_str())
        .ok_or("HMCL 整合包清单缺少游戏版本")?
        .to_string();
    let mut loader = None;
    let mut loader_version = None;
    if let Some(v) = mf["launch"]["forge"].as_str().filter(|s| !s.is_empty()) {
        loader = Some("forge".into());
        loader_version = Some(v.to_string());
    } else if let Some(v) = mf["launch"]["neoForge"].as_str().filter(|s| !s.is_empty()) {
        loader = Some("neoforge".into());
        loader_version = Some(v.to_string());
    } else if let Some(v) = mf["launch"]["fabricLoader"].as_str().filter(|s| !s.is_empty()) {
        loader = Some("fabric".into());
        loader_version = Some(v.to_string());
    } else if let Some(v) = mf["launch"]["quiltLoader"].as_str().filter(|s| !s.is_empty()) {
        loader = Some("quilt".into());
        loader_version = Some(v.to_string());
    }
    Ok(Parsed {
        format: "hmcl",
        name: mf["name"].as_str().or_else(|| mf["launch"]["name"].as_str())
            .map(str::trim).filter(|s| !s.is_empty()).unwrap_or("未命名整合包").to_string(),
        pack_version: mf["version"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        overrides_prefix: "overrides".into(),
        client_overrides_prefix: None,
        files: Vec::new(),
        cf_files: Vec::new(),
        addon_files: Vec::new(),
        raw_unpack_prefix: None,
    })
}

/// HMCL server 包：`server-manifest.json`，文件走 fileApi + overrides/<path>
fn parse_server(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let text = index
        .read_text(archive, "server-manifest.json")
        .map_err(|_| "server-manifest.json 已损坏，整合包无法解析")?;
    let mf: Value = serde_json::from_str(&text)
        .map_err(|_| "server-manifest.json 已损坏，整合包无法解析")?;
    let addons = mf["addons"].as_array().cloned().unwrap_or_default();
    let mc_version = addons
        .iter()
        .find(|a| a["id"].as_str() == Some("game"))
        .and_then(|a| a["version"].as_str())
        .ok_or("server 整合包缺少游戏版本")?
        .to_string();
    let mut loader = None;
    let mut loader_version = None;
    for (id, ln) in [("forge", "forge"), ("neoforge", "neoforge"), ("fabric", "fabric"), ("quilt", "quilt")] {
        if let Some(v) = addons.iter().find(|a| a["id"].as_str() == Some(id)).and_then(|a| a["version"].as_str()) {
            loader = Some(ln.to_string());
            loader_version = Some(v.to_string());
            break;
        }
    }
    let file_api = mf["fileApi"].as_str().unwrap_or("").trim_end_matches('/').to_string();
    let mut addon_files = Vec::new();
    for f in mf["files"].as_array().cloned().unwrap_or_default() {
        let rel = f["path"].as_str().unwrap_or("").replace('\\', "/");
        if rel.is_empty() || safe_join(Path::new(".server-check"), &rel).is_err() {
            continue;
        }
        // 优先用清单自带的 downloadURL，否则按 HMCL 口径拼 fileApi/overrides/<path>
        let url = f["downloadURL"].as_str().map(str::to_string).filter(|s| s.starts_with("https://")).or_else(|| {
            (!file_api.is_empty()).then(|| format!("{file_api}/overrides/{rel}"))
        });
        addon_files.push(AddonFile {
            rel,
            sha1: f["hash"].as_str().unwrap_or("").to_lowercase(),
            url,
        });
    }
    Ok(Parsed {
        format: "server",
        name: mf["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("服务器整合包").to_string(),
        pack_version: mf["version"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        overrides_prefix: "overrides".into(),
        client_overrides_prefix: None,
        files: Vec::new(),
        cf_files: Vec::new(),
        addon_files,
        raw_unpack_prefix: None,
    })
}

/// 完整客户端包：没有下载清单，整个包原样解压到实例目录。
/// 游戏版本/加载器从包内 `versions/<id>/<id>.json` 读。
fn parse_fullpack(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
) -> Result<Parsed, String> {
    let root = fullpack_root(index).ok_or("未能定位完整客户端包的游戏目录")?;
    // 找到 versions/<id>/<id>.json，读它的 id 与 inheritsFrom
    let mut ver_id = String::new();
    for name in &index.names {
        let rel = if root.is_empty() { name.clone() } else { name.strip_prefix(&format!("{root}/")).unwrap_or(name).to_string() };
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() == 3 && parts[0] == "versions" && parts[1] == parts[2].trim_end_matches(".json") {
            ver_id = parts[1].to_string();
            break;
        }
    }
    if ver_id.is_empty() {
        return Err("完整客户端包里找不到 versions/<版本>/<版本>.json".into());
    }
    let json_name = if root.is_empty() {
        format!("versions/{ver_id}/{ver_id}.json")
    } else {
        format!("{root}/versions/{ver_id}/{ver_id}.json")
    };
    let text = index.read_text(archive, &json_name).unwrap_or_default();
    let vj: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let mc_version = vj["inheritsFrom"].as_str().unwrap_or(&ver_id).to_string();
    Ok(Parsed {
        format: "fullpack",
        name: vj["id"].as_str().unwrap_or(&ver_id).to_string(),
        pack_version: String::new(),
        mc_version,
        loader: None,
        loader_version: None,
        overrides_prefix: if root.is_empty() { String::new() } else { root.clone() },
        client_overrides_prefix: None,
        files: Vec::new(),
        cf_files: Vec::new(),
        addon_files: Vec::new(),
        // 整个包（或 root 之下）原样解压，不区分 overrides
        raw_unpack_prefix: Some(root),
    })
}

fn open_zip(path: &str) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("整合包无法打开：{e}"))?;
    zip::ZipArchive::new(file).map_err(|e| format!("整合包无法打开：{e}"))
}

/// 打开并解析一个整合包：索引建一次，解析器按探测结果分发。
/// `probe_modpack` 与 `install_modpack` 共用，避免两处判定口径漂移。
fn parse_pack(path: &str) -> Result<(Parsed, ArchiveIndex, zip::ZipArchive<std::fs::File>), String> {
    let mut archive = open_zip(path)?;
    let index = ArchiveIndex::build(&mut archive)?;
    let format = detect_format(&index)?;
    let parsed = match format {
        "mrpack" => parse_mrpack(&mut archive, &index)?,
        "manifest" => parse_manifest_family(&mut archive, &index)?,
        "mcbbs" => parse_mcbbs(&mut archive, &index)?,
        "multimc" => parse_multimc(&mut archive, &index)?,
        "hmcl" => parse_hmcl(&mut archive, &index)?,
        "server" => parse_server(&mut archive, &index)?,
        "fullpack" => parse_fullpack(&mut archive, &index)?,
        "launcherpack" => {
            return Err(
                "这是一个「带启动器的整合包」：压缩包里是别人打包的整个启动器目录，\
                 里面还套着 modpack.zip / modpack.mrpack。\n\
                 请先把它解压到任意文件夹，再把解压出来的 modpack.zip 或 modpack.mrpack 拖进来安装。"
                    .into(),
            )
        }
        _ => return Err("无法识别的整合包格式".into()),
    };
    Ok((parsed, index, archive))
}

/// modpack:probe → ModpackInfo
pub fn probe_modpack(app: &tauri::AppHandle, file_path: &str) -> Result<Value, String> {
    let (parsed, index, _archive) = parse_pack(file_path)?;
    let file_name = pack_file_name(file_path);
    let download_bytes: u64 = if parsed.format == "mrpack" {
        parsed.files.iter().filter_map(|f| f["size"].as_u64()).sum()
    } else {
        0
    };
    let file_count = match parsed.format {
        "mrpack" => parsed.files.len(),
        "fullpack" => index.names.iter().filter(|n| !n.ends_with('/')).count(),
        _ => parsed.cf_files.len() + parsed.addon_files.len(),
    };
    Ok(json!({
        "format": parsed.format,
        "innerName": parsed.name,
        "fileName": file_name,
        "version": parsed.pack_version,
        "mcVersion": parsed.mc_version,
        "loader": parsed.loader,
        "loaderVersion": parsed.loader_version,
        "fileCount": file_count,
        "downloadBytes": download_bytes,
        "hasOverrides": !parsed.overrides_prefix.is_empty() && index.has_prefix(&parsed.overrides_prefix),
        "hasClientOverrides": parsed.client_overrides_prefix.as_ref().map(|p| index.has_prefix(p)).unwrap_or(false),
        // 原来是硬编码 []，导致前端冲突处理 UI 永不渲染（update/overwrite 分支不可达）
        "existingInstances": existing_instances(app, &parsed),
    }))
}

/// 扫描已装实例，找出与本包同名或同 pack 版本的项（供冲突处理 UI 使用）。
/// 只在探测阶段调用一次，读的是各实例的版本 json，开销可控。
fn existing_instances(app: &tauri::AppHandle, parsed: &Parsed) -> Value {
    let settings = crate::settings::get(app);
    let folders = settings["folders"].as_array().cloned().unwrap_or_default();
    let want_name = parsed.name.trim().to_lowercase();
    let mut out = Vec::new();
    for f in folders {
        let Some(folder) = f["path"].as_str() else { continue };
        let versions_dir = Path::new(folder).join("versions");
        let Ok(rd) = std::fs::read_dir(&versions_dir) else { continue };
        for e in rd.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let id = e.file_name().to_string_lossy().to_string();
            let json_path = e.path().join(format!("{id}.json"));
            let Ok(text) = std::fs::read_to_string(&json_path) else { continue };
            let Ok(vj) = serde_json::from_str::<Value>(&text) else { continue };
            let same_normalized = id.trim().to_lowercase() == want_name;
            let same_pack = vj["modpackName"].as_str().map(|n| n.trim().to_lowercase()) == Some(want_name.clone())
                && !want_name.is_empty();
            if same_normalized || same_pack {
                out.push(json!({
                    "id": id,
                    "folder": folder,
                    "sameNormalizedName": same_normalized,
                    "samePackVersion": same_pack,
                }));
            }
        }
    }
    Value::Array(out)
}

/// import:probe → ImportProbeResult（modpack / world / unknown 三分支；world 走 worlds.rs）
pub fn probe_import(app: &tauri::AppHandle, input_path: &str) -> Result<Value, String> {
    if !input_path.is_empty() && Path::new(input_path).extension().map(|e| e.to_string_lossy().to_lowercase()) == Some("zip".into()) {
        if let Ok(info) = crate::worlds::probe_world(input_path) {
            if !info.is_null() {
                return Ok(json!({ "kind": "world", "info": info }));
            }
        }
    }
    let ext = Path::new(input_path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "mrpack" || ext == "zip" {
        match probe_modpack(app, input_path) {
            Ok(info) => return Ok(json!({ "kind": "modpack", "info": info })),
            // 把真实原因带回前端：原来只返回 kind=unknown，用户看不到「为什么不认」
            Err(e) => return Ok(json!({ "kind": "unknown", "path": input_path, "message": e })),
        }
    }
    Ok(json!({ "kind": "unknown", "path": input_path }))
}

// ---------------- CurseForge 文件解析（下载 URL） ----------------

/// 批量解析 CurseForge 文件信息。
///
/// 原来每个文件单独打一次 `/mods/{id}/files/{fid}`——300 个模组就是 300 次串行 API
/// 调用，必然撞 CF 限流，然后整批落入手动补件、任务永久挂起。CF 的
/// 按 fileID 批量解析整合包里的 CurseForge 文件（**整合包安装的正确取法**）。
///
/// 老实现是 `GET /mods/{projectId}/files?pageSize=50`——只翻得到该项目最新一页，
/// 而整合包引用的常是几年前的老版本（JEI 单个项目就有 4194 个文件），于是
/// 「解析不到 → 转手动补件」，玩家看到的就是「需要补充 N 个文件，请自己选路径」。
/// AIO-10 实测：498 个 fileID 里 22 个碰上这个问题，其中 16 个是真找不到，
/// 另 6 个是作者禁止第三方直链（`downloadUrl` 为 null）。
///
/// 现在改为 PCL 同款 `POST /v1/mods/files`：一次 100 个 ID，498 个文件 5 次请求
/// 全部命中，且 `downloadUrl` 为 null 时用 CDN 约定地址兜底（实测 6/6 可下）。
///
/// 返回值区分三态，调用方据此给出不同提示：
/// - `found`：拿得到下载地址
/// - `blocked`：有文件记录但拿不到地址（CDN 兜底也失败），可提示后继续
/// - 不在任何集合里：文件已被作者删除
fn resolve_cf_files_by_ids(
    app: &tauri::AppHandle,
    pairs: &[(i64, i64)],
    on_progress: &mut dyn FnMut(usize, usize),
) -> HashMap<i64, Value> {
    let mut out: HashMap<i64, Value> = HashMap::new();
    // 去重保序，CF 只按 fileID 查
    let mut ids: Vec<i64> = Vec::with_capacity(pairs.len());
    let mut seen: HashSet<i64> = HashSet::new();
    for (_, file_id) in pairs {
        if seen.insert(*file_id) {
            ids.push(*file_id);
        }
    }
    let resolved = crate::community::cf_files_by_ids(app, &ids, on_progress);
    for (project_id, file_id) in pairs {
        if out.contains_key(file_id) {
            continue;
        }
        let Some(file) = resolved.get(file_id) else {
            // 作者已删除：留空，由调用方汇总提示
            continue;
        };
        // downloadUrl 为 null = 作者禁止第三方直链，用 ForgeCDN 约定地址兜底
        let url = file["downloadUrl"]
            .as_str()
            .map(str::to_string)
            .filter(|s| s.starts_with("https://"))
            .or_else(|| crate::community::cf_cdn_fallback_url(file));
        let Some(url) = url else {
            continue;
        };
        let sha1 = file["hashes"]
            .as_array()
            .and_then(|hs| {
                hs.iter()
                    .find(|h| h["algo"].as_i64() == Some(1))
                    .and_then(|h| h["value"].as_str())
            })
            .unwrap_or("")
            .to_lowercase();
        out.insert(
            *file_id,
            json!({
                "url": url,
                "fileName": file["fileName"].as_str().unwrap_or(""),
                "sha1": sha1,
                "size": file["fileLength"].as_u64().unwrap_or(0),
                "targetFolder": crate::community::cf_target_folder(file),
                "projectId": project_id,
            }),
        );
    }
    out
}

// ---------------- 安装 ----------------

/// 解压某个前缀下的全部文件到实例目录。
///
/// - `strip` 非空时按前缀剥离（overrides/ 语义）；为空时整包原样落地（fullpack 语义）。
/// - 原有的 `archive.len()` 全遍历换成索引查询：只有真正要写的条目才 seek。
/// - 累计写入字节受 `MAX_EXTRACT_BYTES` 约束，防 zip 炸弹。
fn extract_overrides(
    archive: &mut zip::ZipArchive<std::fs::File>,
    index: &ArchiveIndex,
    prefix: &str,
    inst_dir: &Path,
    rec: Option<&TaskRecord>,
    on_entry: &mut impl FnMut(usize, usize, &str),
) -> Result<Vec<String>, String> {
    // 空前缀 = 整包解压（fullpack）；否则剥掉 `prefix/`
    let entries: Vec<(usize, String)> = if prefix.trim_matches('/').is_empty() {
        index
            .names
            .iter()
            .filter(|n| !n.ends_with('/'))
            .filter_map(|n| index.index_of(n).map(|i| (i, n.clone())))
            .collect()
    } else {
        index.entries_under(prefix)
    };
    let total = entries.len();
    let mut written = Vec::with_capacity(total);
    let mut bytes_written: u64 = 0;
    for (count, (i, rel)) in entries.iter().enumerate() {
        if let Some(r) = rec {
            crate::tasks::wait_while_paused(r);
            if r.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("已取消".into());
            }
        }
        let target = safe_join(inst_dir, rel)?;
        if target.is_dir() {
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut entry = archive.by_index(*i).map_err(|e| e.to_string())?;
        let size = entry.size();
        bytes_written = bytes_written.saturating_add(size);
        if bytes_written > MAX_EXTRACT_BYTES {
            return Err("整合包解压后体积异常巨大，已中止（可能是异常压缩包）".into());
        }
        let mut out = Vec::with_capacity(size.min(8 * 1024 * 1024) as usize);
        entry.read_to_end(&mut out).map_err(|e| e.to_string())?;
        std::fs::write(&target, out).map_err(|e| e.to_string())?;
        on_entry(count + 1, total, rel);
        written.push(rel.clone());
    }
    Ok(written)
}

/// 安装整合包，返回实例版本 id（对应 installModpack / installModpackInFolder 主线）
pub fn install_modpack(
    app: &tauri::AppHandle,
    file_path: &str,
    opts: &Value,
    rec: &TaskRecord,
) -> Result<String, String> {
    install_modpack_with_sink(app, file_path, opts, rec, None)
}

/// `sink`：社区下载链路传入（stage/progress/text 转发进 ModpackInstallJob.emit_install，
/// 由社区侧做 overall 0.1+0.9x 映射）；本地导入传 None，行为与原先完全一致。
pub fn install_modpack_with_sink(
    app: &tauri::AppHandle,
    file_path: &str,
    opts: &Value,
    rec: &TaskRecord,
    sink: Option<&(dyn Fn(&str, f64, &str) + Send + Sync)>,
) -> Result<String, String> {
    let settings = crate::settings::get(app);
    let target_folder = opts["targetFolder"]
        .as_str()
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| settings["activeFolder"].as_str().unwrap_or_default().to_string());
    if target_folder.is_empty() {
        return Err("未配置游戏目录".into());
    }
    let started = std::time::Instant::now();
    let emit = |app: &tauri::AppHandle, task_id: &str, stage: &str, progress: f64, text: &str| {
        crate::tasks::emit_progress(app, json!({ "taskId": task_id, "taskTitle": "导入整合包", "stage": stage, "progress": progress, "text": text }));
        if let Some(sink) = sink {
            sink(stage, progress, text);
        }
    };

    let name_source = if opts["nameSource"] == "inner" { "inner" } else { "file" };
    let file_name = pack_file_name(file_path);
    emit(app, &rec.id, "modpack", 0.0, "解析整合包信息…");
    let (parsed, index, mut archive) = parse_pack(file_path)?;
    crate::tasks::wait_while_paused(rec);
    if rec.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("已取消".into());
    }
    let loader_text = parsed
        .loader
        .as_ref()
        .map(|l| format!(" + {} {}", l, parsed.loader_version.clone().unwrap_or_default()))
        .unwrap_or_default();
    emit(app, &rec.id, "modpack", 0.02, &format!("{}（MC {}{}）", parsed.name, parsed.mc_version, loader_text));

    // 实例命名与冲突
    let requested = sanitize_id(
        opts["instanceName"].as_str().map(str::trim).filter(|s| !s.is_empty())
            .unwrap_or(if name_source == "inner" { &parsed.name } else { &file_name }),
    );
    let action = opts["conflictAction"].as_str().unwrap_or("new").to_string();
    let id: String;
    if action == "update" || action == "overwrite" {
        if opts["confirmReplace"] != true {
            return Err(format!("{}现有实例前必须在确认页明确确认", if action == "update" { "更新" } else { "覆盖" }));
        }
        let existing = opts["existingId"].as_str().unwrap_or("").trim().to_string();
        id = sanitize_id(&existing);
        if existing.is_empty() || id != existing {
            return Err("需要选择有效的现有实例".into());
        }
    } else if action == "rename" {
        id = requested.clone();
        if Path::new(&target_folder).join("versions").join(&id).exists() {
            return Err(format!("实例名称已存在：{id}"));
        }
    } else {
        id = unique_instance_id(&requested, &target_folder);
    }
    let inst_dir = Path::new(&target_folder).join("versions").join(&id);

    let result = (|| -> Result<String, String> {
        // 1) 组装下载清单。三种来源：mrpack 直链、CurseForge projectID/fileID、
        //    MCBBS/server 的 addon（自带 url 或 fileApi 拼接）。
        //    相对路径 → (url, 备用 urls, sha1, sha512, size, 是否可选)
        struct Pending {
            rel: String,
            url: String,
            alts: Vec<String>,
            sha1: Option<String>,
            sha512: Option<String>,
            size: Option<u64>,
            optional: bool,
            /// CurseForge 身份（补件时给用户「文件页面」跳转用）
            cf: Option<(i64, i64)>,
        }
        let mut pending: Vec<Pending> = Vec::new();

        // 0) 先扫一遍包内自带文件。整合包的 overrides 里可能已经带着同名模组
        //    （AIO-10 的 overrides/mods 就有 cc-tweaked），这类文件不必联网下载。
        //    直接按「包内已有的相对路径」建集合，下载清单里同路径的先剔除。
        let bundled: HashSet<String> = {
            let mut set = HashSet::new();
            let prefixes: Vec<&str> = std::iter::once(parsed.overrides_prefix.as_str())
                .chain(parsed.client_overrides_prefix.as_deref())
                .filter(|p| !p.trim_matches('/').is_empty())
                .collect();
            for prefix in prefixes {
                for n in &index.names {
                    if let Some(rest) = n.strip_prefix(prefix.trim_end_matches('/')).and_then(|r| r.strip_prefix('/')) {
                        if !rest.is_empty() && !rest.ends_with('/') {
                            set.insert(rest.replace('\\', "/"));
                        }
                    }
                }
            }
            set
        };

        if parsed.format == "mrpack" {
            for f in &parsed.files {
                let rel = f["rel"].as_str().unwrap_or_default().to_string();
                safe_join(&inst_dir, &rel).map_err(|_| format!("整合包文件路径不安全：{rel}"))?;
                let sha1 = f["sha1"].as_str().map(str::to_string).filter(|s| !s.is_empty());
                let sha512 = f["sha512"].as_str().map(str::to_string).filter(|s| !s.is_empty());
                pending.push(Pending {
                    rel,
                    url: f["url"].as_str().unwrap_or_default().to_string(),
                    alts: f["urls"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|u| u.as_str().map(str::to_string))
                        .collect(),
                    sha1,
                    sha512,
                    size: f["size"].as_u64().filter(|n| *n > 0),
                    optional: f["optional"].as_bool().unwrap_or(false),
                    cf: None,
                });
            }
        }

        // CurseForge / MCBBS 的 curse 型文件：按 fileID 批量解析
        // （POST /v1/mods/files，一次 100 个；不再靠翻项目最新一页）
        let cf_pairs: Vec<(i64, i64)> = parsed.cf_files.clone();
        if !cf_pairs.is_empty() {
            emit(app, &rec.id, "modpack", 0.04, "解析 CurseForge 文件信息…");
            let resolved = resolve_cf_files_by_ids(app, &cf_pairs, &mut |done, total| {
                emit(
                    app,
                    &rec.id,
                    "modpack",
                    0.04 + 0.03 * done as f64 / total.max(1) as f64,
                    &format!("解析 CurseForge 文件 {done}/{total}"),
                );
            });
            // 解析不到的项收集起来，统一提示「原作者已删除」，而不是甩手动补件框
            let mut deleted_files: Vec<(i64, i64)> = Vec::new();
            for (project_id, file_id) in &cf_pairs {
                let Some(info) = resolved.get(file_id) else {
                    deleted_files.push((*project_id, *file_id));
                    continue;
                };
                let file_name = info["fileName"].as_str().unwrap_or_default();
                // 按 CF modules 判定目标目录：mods / resourcepacks / shaderpacks / saves
                let folder = info["targetFolder"].as_str().unwrap_or("mods");
                let rel = format!("{folder}/{file_name}");
                safe_join(&inst_dir, &rel).map_err(|_| format!("整合包文件路径不安全：{rel}"))?;
                pending.push(Pending {
                    rel,
                    url: info["url"].as_str().unwrap_or_default().to_string(),
                    alts: Vec::new(),
                    sha1: info["sha1"].as_str().map(str::to_string).filter(|s| !s.is_empty()),
                    sha512: None,
                    size: info["size"].as_u64().filter(|n| *n > 0),
                    optional: false,
                    cf: Some((*project_id, *file_id)),
                });
            }
            // 有文件已被作者从 CurseForge 删除：提示后照常安装其余部分
            // （对应 PCL 的「未找到该整合包所需的以下内容…是否继续安装？」）
            if !deleted_files.is_empty() {
                let names: Vec<String> = deleted_files
                    .iter()
                    .map(|(p, f)| format!("项目 {p} / 文件 {f}"))
                    .collect();
                emit(
                    app,
                    &rec.id,
                    "modpack",
                    0.07,
                    &format!(
                        "{} 个文件已被原作者删除，将跳过：{}",
                        deleted_files.len(),
                        names.join("、")
                    ),
                );
                println!(
                    "[modpacks] 作者已删除的 CurseForge 文件（跳过）：{}",
                    names.join(", ")
                );
            }
        }

        // MCBBS / server 的 addon 文件
        for addon in &parsed.addon_files {
            safe_join(&inst_dir, &addon.rel)?;
            match &addon.url {
                Some(u) => pending.push(Pending {
                    rel: addon.rel.clone(),
                    url: u.clone(),
                    alts: Vec::new(),
                    sha1: Some(addon.sha1.clone()).filter(|s| !s.is_empty()),
                    sha512: None,
                    size: None,
                    optional: false,
                    cf: None,
                }),
                // 没有地址的 addon 只能靠包内（overrides 已含）或手动补
                None => pending.push(Pending {
                    rel: addon.rel.clone(),
                    url: String::new(),
                    alts: Vec::new(),
                    sha1: Some(addon.sha1.clone()).filter(|s| !s.is_empty()),
                    sha512: None,
                    size: None,
                    optional: false,
                    cf: None,
                }),
            }
        }

        // 1.5) 包内已有的文件不再联网下载。整合包作者常把某些模组直接打进
        //      overrides（AIO-10 的 cc-tweaked 就是），照下会重复且浪费时间。
        //      这些文件在后面的 overrides 解压阶段照样落地，内容一致。
        let bundled_count = pending.iter().filter(|p| bundled.contains(&p.rel)).count();
        if bundled_count > 0 {
            pending.retain(|p| !bundled.contains(&p.rel));
            emit(
                app,
                &rec.id,
                "modpack",
                0.065,
                &format!("整合包内已附带 {bundled_count} 个文件，无需下载"),
            );
        }
        // 包内已有、但清单要求的路径不同时（例如包里有 jar 却没写进清单），
        // 也在这里提示一次，方便排查「为什么少了一个模组」。
        let covered: HashSet<&str> = pending.iter().map(|p| p.rel.as_str()).collect();
        if let Some(missing) = bundled.iter().find(|b| b.starts_with("mods/") && !covered.contains(b.as_str())) {
            println!("[modpacks] 包内自带但清单未声明的模组（将照常解压）：{missing}");
        }

        // 1.6) 可选文件：不自动装，交给玩家在安装前勾选（PCL 同口径）。
        //      `opts.optionalFiles` 是玩家勾选的相对路径数组；未提供时一律不装，
        //      与「optional 表示非必需」的作者意图一致。
        let chosen_optional: HashSet<String> = opts["optionalFiles"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let optional_all: Vec<String> = pending
            .iter()
            .filter(|p| p.optional)
            .map(|p| p.rel.clone())
            .collect();
        if !optional_all.is_empty() {
            let keep: Vec<String> = optional_all
                .iter()
                .filter(|rel| chosen_optional.contains(*rel))
                .cloned()
                .collect();
            let skipped = optional_all.len() - keep.len();
            pending.retain(|p| !p.optional || chosen_optional.contains(&p.rel));
            emit(
                app,
                &rec.id,
                "modpack",
                0.068,
                &format!(
                    "可选文件：安装 {} 个，跳过 {} 个",
                    keep.len(),
                    skipped
                ),
            );
        }

        // 2) 基础运行时安装（版本 json/jar/libraries/加载器）
        emit(app, &rec.id, "modpack", 0.07, "准备游戏环境…");
        // installer 侧事件原本不带 taskId，`store.ts:250` 会直接丢弃 → 任务中心卡在 5%。
        // 这里统一补上 taskId/taskTitle，并按 100ms 节流（installer 按文件/256KB 回调，
        // 直接转发一个整合包能打出上万次 IPC 事件）。
        let last_emit = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let rec_id = rec.id.clone();
        let installed_id = crate::installer::install_vanilla_public(
            app,
            Some(rec),
            &parsed.mc_version,
            &target_folder,
            Some(&id),
            parsed.loader.as_deref(),
            parsed.loader_version.as_deref(),
            |event: &Value| {
                let now = std::time::Instant::now();
                let elapsed_ok = {
                    let last = last_emit.lock().unwrap();
                    now.duration_since(*last).as_millis() >= PROGRESS_THROTTLE_MS as u128
                };
                let overall = event["overall"]
                    .as_f64()
                    .unwrap_or_else(|| event["progress"].as_f64().unwrap_or(0.0));
                // 加载器阶段占 7%~42%
                let mapped = 0.07 + overall * 0.35;
                // 节流：除非已经到最后一步，否则 100ms 内只放行一次
                if !elapsed_ok && overall < 1.0 {
                    return;
                }
                *last_emit.lock().unwrap() = now;
                let mut e = event.clone();
                e["taskId"] = json!(rec_id);
                e["taskTitle"] = json!("导入整合包");
                e["overall"] = json!(mapped);
                crate::tasks::emit_progress(app, e);
            },
        )?;
        if installed_id != id {
            return Err("整合包运行配置未安装到目标实例".into());
        }

        // 3) 并行下载整合包文件。
        //    原来这里是 for 串行 + DownloadFileOpts::default()（mirror 恒为 Official），
        //    既不会并行、也不走 BMCLAPI/mcimirror 回退。现在多线程并发调 download_file，
        //    它自带镜像改写、备用地址、重试与哈希校验；失败的文件才转手动补件。
        let mirror = crate::download::mirror_from_settings(app);
        let total = pending.len();
        let mut manual: Vec<ManualFile> = Vec::new();
        let mut manual_opt_skipped = 0usize;
        if total > 0 {
            emit(app, &rec.id, "modpack", 0.42, "下载整合包文件…");
            let items: Vec<crate::installer::DownloadItem> = pending
                .iter()
                .filter(|p| !p.url.is_empty())
                .map(|p| crate::installer::DownloadItem {
                    label: p.rel.clone(),
                    url: p.url.clone(),
                    dest: inst_dir.join(p.rel.replace('\\', "/")),
                    sha1: p.sha1.clone(),
                    size: p.size,
                    reuse_files: Vec::new(),
                    reuse_dirs: Vec::new(),
                })
                .collect();
            let download_total = items.len();
            if download_total > 0 {
                let rec_ref = std::sync::Arc::new(crate::tasks::TaskRecord {
                    id: rec.id.clone(),
                    title: rec.title.clone(),
                    kind: rec.kind,
                    cancelled: rec.cancelled.clone(),
                    paused: rec.paused.clone(),
                    status: std::sync::Mutex::new(*rec.status.lock().unwrap()),
                });
                // 失败项收集：(rel, 错误)，由主线程在 scope 结束后统一处理
                let failures: std::sync::Mutex<Vec<(String, String)>> =
                    std::sync::Mutex::new(Vec::new());
                let done_count = std::sync::atomic::AtomicUsize::new(0);
                let bytes_done = std::sync::atomic::AtomicU64::new(0);
                let bytes_total: u64 = items.iter().filter_map(|i| i.size).sum();
                let threads = crate::settings::get(app)["downloadThreads"]
                    .as_u64()
                    .unwrap_or(16)
                    .clamp(1, 64) as usize;
                let queue: std::sync::Mutex<Vec<&crate::installer::DownloadItem>> =
                    std::sync::Mutex::new(items.iter().collect());
                let last_emit = std::sync::Mutex::new(std::time::Instant::now());
                std::thread::scope(|scope| {
                    for _ in 0..threads.min(items.len()) {
                        scope.spawn(|| loop {
                            let item = {
                                let mut q = queue.lock().unwrap();
                                match q.pop() {
                                    Some(v) => v,
                                    None => break,
                                }
                            };
                            if rec.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                                break;
                            }
                            crate::tasks::wait_while_paused(rec);
                            if let Some(parent) = item.dest.parent() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                            // 目标已存在且校验通过（例如同一包重复文件）直接跳过
                            if item.dest.exists() {
                                if let Some(sha1) = item.sha1.as_deref() {
                                    let expected = crate::net::Integrity {
                                        sha1: Some(sha1.to_string()),
                                        sha512: None,
                                        sha256: None,
                                        size: item.size,
                                    };
                                    if matches!(
                                        crate::net::verify_file(
                                            &item.dest,
                                            &expected,
                                            Some(rec.cancelled.as_ref())
                                        ),
                                        Ok(None)
                                    ) {
                                        done_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                        continue;
                                    }
                                }
                            }
                            // 找到对应的 pending 以拿到备用地址 / sha512
                            let (alts, sha512, sha1): (Vec<String>, Option<String>, Option<String>) = {
                                let p = pending.iter().find(|p| p.rel == item.label);
                                match p {
                                    Some(p) => (p.alts.clone(), p.sha512.clone(), p.sha1.clone()),
                                    None => (Vec::new(), None, item.sha1.clone()),
                                }
                            };
                            let opts = crate::download::DownloadFileOpts {
                                sha1: sha1.as_deref(),
                                sha512: sha512.as_deref(),
                                sha256: None,
                                size: item.size,
                                alternatives: &alts,
                                reuse_dirs: &[],
                                reuse_files: &[],
                                // 关键修复：原来恒为 Official，整合包永远走官方源
                                mirror,
                                max_attempts: 0,
                                source_pool: None,
                                progress: None,
                                on_wait: None,
                            };
                            let result = crate::download::download_file(
                                app,
                                &rec_ref,
                                &item.url,
                                &item.dest,
                                &opts,
                            );
                            let d = done_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                            bytes_done
                                .fetch_add(item.size.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
                            // 100ms 节流：每个文件完成都 emit 一次会打出上千次 IPC
                            let should_emit = {
                                let mut last = last_emit.lock().unwrap();
                                let ok = last.elapsed().as_millis() >= PROGRESS_THROTTLE_MS as u128;
                                if ok {
                                    *last = std::time::Instant::now();
                                }
                                ok || d == download_total
                            };
                            if should_emit {
                                let bytes_done =
                                    bytes_done.load(std::sync::atomic::Ordering::Relaxed);
                                let size_text = if bytes_total > 0 {
                                    format!("，{} / {}", fmt_bytes(bytes_done), fmt_bytes(bytes_total))
                                } else {
                                    String::new()
                                };
                                emit(
                                    app,
                                    &rec.id,
                                    "modpack",
                                    0.42 + 0.45 * (d as f64 / download_total.max(1) as f64),
                                    &format!("下载整合包文件 {d}/{download_total}{size_text}"),
                                );
                            }
                            if let Err(e) = result {
                                failures.lock().unwrap().push((item.label.clone(), e));
                            }
                        });
                    }
                });
                if rec.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("已取消".into());
                }
                // 失败的文件降级为手动补件；可选文件直接跳过
                for (rel, err) in failures.into_inner().unwrap_or_default() {
                    let p = pending.iter().find(|p| p.rel == rel);
                    let name = std::path::Path::new(&rel)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if p.map(|p| p.optional).unwrap_or(false) {
                        manual_opt_skipped += 1;
                        continue;
                    }
                    emit(
                        app,
                        &rec.id,
                        "modpack",
                        0.87,
                        &format!("「{name}」自动下载失败：{}", first_line(&err)),
                    );
                    manual.push(ManualFile {
                        project_id: p.and_then(|p| p.cf).map(|c| c.0).unwrap_or(0),
                        file_id: p.and_then(|p| p.cf).map(|c| c.1).unwrap_or(0),
                        file_name: name,
                        size: p.and_then(|p| p.size).unwrap_or(0),
                        sha1: p.and_then(|p| p.sha1.clone()).unwrap_or_default(),
                        dest: inst_dir.join(rel.replace('\\', "/")),
                    });
                }
            }
            // 没有可用 URL 的项（CurseForge 解析失败 / addon 无地址）直接进补件列表
            for p in pending.iter().filter(|p| p.url.is_empty()) {
                let name = std::path::Path::new(&p.rel)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                manual.push(ManualFile {
                    project_id: p.cf.map(|c| c.0).unwrap_or(0),
                    file_id: p.cf.map(|c| c.1).unwrap_or(0),
                    file_name: name,
                    size: p.size.unwrap_or(0),
                    sha1: p.sha1.clone().unwrap_or_default(),
                    dest: inst_dir.join(p.rel.replace('\\', "/")),
                });
            }
        }

        // 3.5) 手动补充：挂起等待补齐，但**有超时**——原来只靠取消退出，
        //      用户不理会就每 2 秒无限重发、任务永久 running。
        if !manual.is_empty() {
            emit(
                app,
                &rec.id,
                "modpack",
                0.93,
                &format!("{} 个文件需要手动补充", manual.len()),
            );
            let supplied = wait_manual_files(app, rec, manual.clone())?;
            // 超时/放弃时 supplied 为空串，转「部分完成」而不是整包失败
            if supplied.is_empty() {
                emit(
                    app,
                    &rec.id,
                    "modpack",
                    0.97,
                    &format!("{} 个文件未补齐，实例仍可使用", manual.len()),
                );
            } else {
                // 事后复核（防会话竞态）：补齐的文件必须真实落位且校验通过
                for f in &manual {
                    if !f.dest.exists() {
                        continue;
                    }
                    let expected = crate::net::Integrity {
                        sha1: Some(f.sha1.clone()),
                        sha512: None,
                        sha256: None,
                        size: Some(f.size),
                    };
                    if let Some(reason) =
                        crate::net::verify_file(&f.dest, &expected, Some(rec.cancelled.as_ref()))?
                    {
                        emit(
                            app,
                            &rec.id,
                            "modpack",
                            0.97,
                            &format!("手动补充的文件校验未通过（{}：{}）", f.file_name, reason),
                        );
                    }
                }
            }
        }
        if manual_opt_skipped > 0 {
            println!("[modpacks] 跳过 {manual_opt_skipped} 个可选文件（下载失败）");
        }

        // 4) 实例 json：pack 元数据 + 自包含化
        let json_path = inst_dir.join(format!("{id}.json"));
        let mut instance_json = crate::installer::read_version_json_from(&json_path)?;
        if let Some(obj) = instance_json.as_object_mut() {
            // insert 而非 obj["k"]=：Map IndexMut 对缺失键会 panic("no entry found for key")，
            // 原版 version json 里 modpackName/_gameDir 通常都不存在。
            obj.insert("id".into(), json!(id));
            obj.insert("modpackName".into(), json!(parsed.name));
            obj.insert("modpackVersion".into(), json!(parsed.pack_version));
            obj.insert("_gameDir".into(), json!(true));
        }
        std::fs::write(&json_path, serde_json::to_string_pretty(&instance_json).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let _ = crate::installer::flatten_instance_public(&id, &target_folder);

        // 5) overrides 覆盖。
        //    完整客户端包（fullpack）走整包原样解压；其余按 overrides + client-overrides。
        emit(app, &rec.id, "modpack", 0.96, "解压覆盖文件…");
        let mut override_files: Vec<String>;
        if let Some(raw_prefix) = &parsed.raw_unpack_prefix {
            // fullpack 的 overrides_prefix 就是包内游戏根（可能为空）
            override_files = extract_overrides(
                &mut archive,
                &index,
                raw_prefix,
                &inst_dir,
                Some(rec),
                &mut |done, total, name| {
                    emit(
                        app,
                        &rec.id,
                        "modpack",
                        0.96 + 0.02 * done as f64 / total.max(1) as f64,
                        &format!("正在解压客户端包 {done}/{total} · {name}"),
                    );
                },
            )?;
        } else {
            override_files = extract_overrides(
                &mut archive,
                &index,
                &parsed.overrides_prefix,
                &inst_dir,
                Some(rec),
                &mut |done, total, name| {
                    emit(
                        app,
                        &rec.id,
                        "modpack",
                        0.96 + 0.015 * done as f64 / total.max(1) as f64,
                        &format!("正在写入整合包配置 {done}/{total} · {name}"),
                    );
                },
            )?;
            if let Some(client_prefix) = &parsed.client_overrides_prefix {
                let client_files = extract_overrides(
                    &mut archive,
                    &index,
                    client_prefix,
                    &inst_dir,
                    Some(rec),
                    &mut |_, _, _| {},
                )?;
                override_files.extend(client_files);
            }
        }

        // 6) manifest
        let mut managed: HashSet<String> = pending.iter().map(|p| p.rel.clone()).collect();
        managed.extend(override_files);
        let manifest = json!({
            "schemaVersion": 1,
            "format": parsed.format,
            "name": parsed.name,
            "version": parsed.pack_version,
            "managedFiles": managed.into_iter().collect::<Vec<_>>(),
            // 未补齐的文件留档：界面据此提示「还缺哪几个」
            "missingFiles": manual.iter().map(|f| f.file_name.clone()).collect::<Vec<_>>(),
            "installedAt": chrono::Utc::now().to_rfc3339()
        });
        std::fs::write(inst_dir.join(PACK_MANIFEST), serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;

        let done_text = if manual.is_empty() {
            format!("{} 安装完成", parsed.name)
        } else {
            format!("{} 已安装（{} 个文件待补充）", parsed.name, manual.len())
        };
        emit(app, &rec.id, "done", 1.0, &done_text);
        Ok(id)
    })();

    match result {
        Ok(id) => {
            println!("[modpacks] {} → {}（{:.1}s）", file_name, id, started.elapsed().as_secs_f32());
            Ok(id)
        }
        Err(e) => {
            // 新装失败整目录清理（update/overwrite 的备份恢复接入备份模块后补全）
            if action == "new" || action == "rename" {
                let _ = std::fs::remove_dir_all(&inst_dir);
            }
            Err(e)
        }
    }
}

/// 统一入口
/// 社区整合包下载完成后的后台安装（community.rs 的 ModpackInstallJob → install_modpack）。
/// 对应原版 community.ts `installModpack(tmpPath, installProgress, { signal, nameSource: 'inner', targetFolder })`：
/// 实例名取包内名、重名自动避让（conflictAction 默认 new）；结束（无论成败）交回 finish，
/// 由社区侧清理临时目录并推 event:taskDone / event:installDone。
pub fn install_modpack_job(job: crate::community::ModpackInstallJob) {
    let crate::community::ModpackInstallJob {
        app,
        task_id,
        pack_path,
        target_folder,
        emit_install,
        finish,
        ..
    } = job;
    let outcome = (|| -> Result<String, String> {
        let Some(rec) = crate::tasks::get_task(&task_id) else {
            return Err("任务已结束".into());
        };
        let sink = move |stage: &str, progress: f64, text: &str| {
            emit_install(&json!({ "stage": stage, "progress": progress, "text": text }));
        };
        let opts = json!({
            "nameSource": "inner",
            "targetFolder": target_folder.clone().unwrap_or_default(),
        });
        install_modpack_with_sink(&app, &pack_path.to_string_lossy(), &opts, &rec, Some(&sink))
    })();
    (finish)(outcome);
}

pub fn invoke(app: &tauri::AppHandle, channel: &str, args: &[Value]) -> Option<Result<Value, String>> {
    match channel {
        "modpack:probe" => Some(
            args.first()
                .and_then(|v| v.as_str())
                .ok_or_else(|| "缺少参数".to_string())
                .and_then(|p| probe_modpack(app, p)),
        ),
        "import:probe" => Some(
            args.first()
                .and_then(|v| v.as_str())
                .ok_or_else(|| "缺少参数".to_string())
                .and_then(|p| probe_import(app, p)),
        ),
        "modpack:install" => Some((|| {
            let file_path = args.first().and_then(|v| v.as_str()).ok_or("缺少参数")?.to_string();
            let opts = args.get(1).cloned().unwrap_or(json!({}));
            let rec = crate::tasks::register_task("导入整合包", "modpack");
            let app2 = app.clone();
            let file2 = file_path.clone();
            let rec2 = rec.clone();
            std::thread::spawn(move || {
                let result = install_modpack(&app2, &file2, &opts, &rec2);
                let version_id = result.as_ref().ok().cloned();
                let cancelled = result.as_ref().err().map(|e| e == "已取消").unwrap_or(false);
                crate::tasks::task_done(
                    &app2,
                    &rec2.id,
                    result.is_ok(),
                    result.as_ref().err().cloned(),
                    cancelled,
                    None,
                );
                // event:installDone（versionId = 新实例 id）
                crate::installer::emit_event(
                    &app2,
                    "event:installDone",
                    &json!({
                        "versionId": opts["targetVersionId"].as_str().unwrap_or(""),
                        "installedId": version_id,
                        "ok": result.is_ok(),
                        "error": result.as_ref().err(),
                        "taskId": rec2.id,
                        "cancelled": cancelled
                    }),
                );
            });
            Ok(Value::Null)
        })()),
        "modpack:supplyFiles" => Some((|| {
            let token = args.first().and_then(|v| v.as_str()).ok_or("缺少参数")?;
            let remaining = manual_sessions()
                .lock()
                .unwrap()
                .get(token)
                .map(|s| s.files.len())
                .ok_or_else(|| "该补充文件任务已结束，请查看下载中心".to_string())?;
            // 主进程侧多选框（对应原版 dialog.showOpenDialog multiSelections）
            use tauri_plugin_dialog::DialogExt;
            let picked = app
                .dialog()
                .file()
                .set_title(format!("补充整合包文件（剩余 {remaining} 个）"))
                .add_filter("模组文件", &["jar", "disabled"])
                .blocking_pick_files();
            let Some(paths) = picked else {
                return Ok(json!({ "accepted": 0, "remaining": remaining, "rejected": [] }));
            };
            let paths: Vec<std::path::PathBuf> = paths.into_iter().map(|p| std::path::PathBuf::from(p.to_string())).collect();
            if paths.is_empty() {
                return Ok(json!({ "accepted": 0, "remaining": remaining, "rejected": [] }));
            }
            supply_manual_files(app, token, &paths)
        })()),
        "modpack:openFile" => Some((|| {
            let _token = args.first().and_then(|v| v.as_str()).unwrap_or("");
            let file_id = args.get(1).and_then(|v| v.as_i64()).unwrap_or(0);
            use tauri_plugin_opener::OpenerExt;
            app.opener()
                .open_url(format!("https://www.curseforge.com/minecraft/mc-mods/files/{file_id}"), None::<&str>)
                .map_err(|e| e.to_string())?;
            Ok(Value::Null)
        })()),
        _ => None,
    }
}

/// 测试钩子：让导出侧用真实的导入解析器做闭环验证。
/// 返回 JSON 形态（不改 `Parsed` 的字段可见性，也不把内部结构暴露到公共 API）。
#[cfg(test)]
pub fn parse_mrpack_for_test(
    archive: &mut zip::ZipArchive<std::fs::File>,
) -> Result<serde_json::Value, String> {
    let index = ArchiveIndex::build(archive)?;
    let p = parse_mrpack(archive, &index)?;
    Ok(serde_json::json!({
        "format": p.format,
        "name": p.name,
        "mcVersion": p.mc_version,
        "loader": p.loader,
        "loaderVersion": p.loader_version,
        "files": p.files,
    }))
}

/// 测试钩子：按通用探测流程解析（供各格式 round-trip 测试用）。
#[cfg(test)]
pub fn parse_pack_for_test(path: &str) -> Result<serde_json::Value, String> {
    let (p, index, _a) = parse_pack(path)?;
    Ok(serde_json::json!({
        "format": p.format,
        "name": p.name,
        "version": p.pack_version,
        "mcVersion": p.mc_version,
        "loader": p.loader,
        "loaderVersion": p.loader_version,
        "files": p.files,
        "cfFiles": p.cf_files,
        "addonFiles": p.addon_files.iter().map(|a| serde_json::json!({
            "rel": a.rel, "sha1": a.sha1, "url": a.url
        })).collect::<Vec<_>>(),
        "entryCount": index.names.len(),
    }))
}
