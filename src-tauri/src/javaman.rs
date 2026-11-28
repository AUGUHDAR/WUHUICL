//! Java 管理子系统（对应原版 core/java.ts、javaScanUtils.ts、javaSources.ts（探测部分）、
//! javaCompatibility.ts（校验部分）、javaArchitecture.ts、javaProbeCache.ts、
//! javaRuntimeHealth.ts（健康校验）、javaMetadata.ts、javaPreparation.ts）。
//!
//! 通道：java:list / java:refresh / java:addCustom / java:pickAdd / java:hide / java:cancelScan
//!
//! 探测方式：spawn `<java> -Xms8m -Xmx32m -XshowSettings:properties -version`
//! （CREATE_NO_WINDOW），解析 java.version / os.arch / java.vendor。
//! 注册表扫描用 windows-registry（HKLM\SOFTWARE\JavaSoft + Eclipse Adoptium 等），
//! 与原版 reg.exe query /s 输出解析等价。

use crate::installer::{self, ProgressGuard};
use crate::settings;
use crate::tasks::{self, TaskRecord};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

const JAVA_EXE: &str = if cfg!(windows) { "java.exe" } else { "java" };
/// Version/module probes do not run game code (javaScanUtils.JAVA_PROBE_VM_ARGS)
const JAVA_PROBE_VM_ARGS: &[&str] = &["-Xms8m", "-Xmx32m"];
/// java:list 5 分钟缓存（java.ts SCAN_TTL）
const SCAN_TTL_MS: u64 = 5 * 60 * 1000;
/// 持久扫描缓存 7 天（java.ts PERSISTENT_SCAN_TTL）
const PERSISTENT_SCAN_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// 探测缓存 7 天（javaProbeCache）
const PROBE_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const PROBE_TIMEOUT_MS: u64 = 10_000;

#[derive(Clone)]
struct JavaCandidate {
    executable: String,
    source_detail: String,
}

struct ScanCache {
    time: u64,
    list: Vec<Value>,
    complete: bool,
}

static SCAN_CACHE: Mutex<Option<ScanCache>> = Mutex::new(None);
static ACTIVE_SCAN_TASK: Mutex<Option<String>> = Mutex::new(None);

// ---------------- invoke 入口 ----------------

/// 返回 None 表示本模块不认识该通道（由路由继续分发）；Some(result) 即最终结果。
pub fn invoke(app: &AppHandle, channel: &str, args: &[Value]) -> Option<Result<Value, String>> {
    match channel {
        "java:list" => Some(Ok(json!(list_java_summary(app)))),
        "java:addCustom" => Some(
            arg_str(args, 0)
                .ok_or_else(|| "缺少参数".to_string())
                .and_then(|p| add_custom_java(app, &p))
                .map(|_| Value::Null),
        ),
        "java:pickAdd" => Some(pick_add_java(app)),
        "java:hide" => Some(
            arg_str(args, 0)
                .ok_or_else(|| "缺少参数".to_string())
                .and_then(|p| hide_java(app, &p))
                .map(|_| Value::Null),
        ),
        "java:refresh" => Some(java_refresh(app, args)),
        "java:cancelScan" => Some(Ok(json!(cancel_scan()))),
        _ => None,
    }
}

fn arg_str(args: &[Value], i: usize) -> Option<String> {
    args.get(i)
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

// ---------------- 路径工具（javaScanUtils） ----------------

fn path_key(value: &str) -> String {
    let resolved = if Path::new(value).is_absolute() {
        PathBuf::from(value)
    } else {
        std::env::current_dir().unwrap_or_default().join(value)
    };
    let mut normalized = resolved.to_string_lossy().to_string();
    if let Some(stripped) = normalized.strip_prefix("\\\\?\\") {
        normalized = stripped.to_string();
    }
    // 斜杠方向归一（按 OS 主分隔符；用户手输可能是另一种）。
    // 大小写归一仅 Windows（大小写不敏感文件系统）；unix 路径大小写敏感，保留原样。
    let normalized = if cfg!(windows) {
        normalized.replace('/', "\\").to_lowercase()
    } else {
        normalized
    };
    normalized.trim_end_matches(['\\', '/']).to_string()
}

fn real_executable(value: &str) -> Option<String> {
    let p = Path::new(value);
    if !p.is_file() {
        return None;
    }
    let real = std::fs::canonicalize(p).ok()?;
    let s = real.to_string_lossy().to_string();
    Some(s.strip_prefix("\\\\?\\").map(str::to_string).unwrap_or(s))
}

/// 一个配置/注册表值既可能是 JAVA_HOME，也可能已经指向 java 可执行文件
fn executable_paths(value: &str) -> Vec<String> {
    let clean = value.trim().trim_matches('"').to_string();
    if clean.is_empty() {
        return Vec::new();
    }
    let base = Path::new(&clean)
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if base == JAVA_EXE {
        return vec![clean];
    }
    if base == "bin" {
        return vec![join_exe(&clean)];
    }
    vec![join_exe(&Path::new(&clean).join("bin").to_string_lossy())]
}

fn join_exe(dir: &str) -> String {
    Path::new(dir.trim_end_matches(['\\', '/']))
        .join(JAVA_EXE)
        .to_string_lossy()
        .into_owned()
}

fn add_candidate(
    candidates: &mut HashMap<String, JavaCandidate>,
    value: Option<&str>,
    source_detail: &str,
) {
    let Some(value) = value else { return };
    for executable in executable_paths(value) {
        let key = path_key(&executable);
        candidates.entry(key).or_insert_with(|| JavaCandidate {
            executable,
            source_detail: source_detail.to_string(),
        });
    }
}

/// 展开 %VAR%（Windows 环境变量语法，注册表值里常见）
#[cfg(windows)]
fn expand_windows_environment(value: &str) -> String {
    let re = regex::Regex::new(r"%([^%]+)%").unwrap();
    re.replace_all(value, |caps: &regex::Captures| {
        let name = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        std::env::vars()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v)
            .unwrap_or_else(|| {
                caps.get(0)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default()
            })
    })
    .to_string()
}

// ---------------- 探测（java -version 输出解析） ----------------

/// javaScanUtils.normalizeJavaArchitecture
fn normalize_java_architecture(value: &str) -> String {
    let arch = value.trim().to_lowercase().replace([' ', '_', '-'], "");
    if regex::Regex::new(r"^(amd64|x8664|x64)$")
        .unwrap()
        .is_match(&arch)
    {
        return "x64".into();
    }
    if regex::Regex::new(r"^(x86|i[3-6]86|i86pc)$")
        .unwrap()
        .is_match(&arch)
    {
        return "x86".into();
    }
    if regex::Regex::new(r"^(aarch64|arm64)$")
        .unwrap()
        .is_match(&arch)
    {
        return "arm64".into();
    }
    if regex::Regex::new(r"^(arm|arm32)$").unwrap().is_match(&arch) {
        return "arm32".into();
    }
    if value.trim().is_empty() {
        "unknown".into()
    } else {
        value.trim().to_string()
    }
}

fn probe_property(output: &str, name: &str) -> Option<String> {
    let escaped = regex::escape(name);
    let re = regex::Regex::new(&format!(r"(?im)^\s*{}\s*=\s*(.+?)\s*$", escaped)).unwrap();
    re.captures(output)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn parse_java_major(version: &str) -> Option<i64> {
    let version = version.trim();
    let number = version.strip_prefix("1.").unwrap_or(version);
    let digits: String = number.chars().take_while(|c| c.is_ascii_digit()).collect();
    let major = digits.parse::<i64>().ok()?;
    (major > 0).then_some(major)
}

/// javaScanUtils.parseJavaProbeOutput：major/version/is64Bit/architecture/vendor
fn parse_java_probe_output(output: &str) -> Option<Value> {
    let version = probe_property(output, "java.version").or_else(|| {
        regex::Regex::new(r#"(?:openjdk|java) version\s+"([^"]+)""#)
            .unwrap()
            .captures(output)
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
    })?;
    let major = parse_java_major(&version)?;
    let raw_arch = probe_property(output, "os.arch");
    let architecture = match raw_arch {
        Some(a) => normalize_java_architecture(&a),
        None => {
            if regex::Regex::new(r"64-Bit").unwrap().is_match(output) {
                "x64".into()
            } else {
                "x86".into()
            }
        }
    };
    let is64bit = architecture == "x64" || architecture == "arm64";
    let vendor = probe_property(output, "java.vendor")
        .or_else(|| probe_property(output, "java.vm.vendor"))
        .or_else(|| {
            let checks: &[(&str, &str)] = &[
                (r"temurin|adoptium", "Eclipse Adoptium"),
                (r"corretto", "Amazon Corretto"),
                (r"zulu|azul", "Azul Systems"),
                (r"liberica|bellsoft", "BellSoft"),
                (r"microsoft", "Microsoft"),
                (r"oracle", "Oracle"),
            ];
            checks
                .iter()
                .find(|(pat, _)| regex::Regex::new(pat).unwrap().is_match(output))
                .map(|(_, name)| name.to_string())
        });
    let mut info = json!({
        "major": major,
        "version": version,
        "is64Bit": is64bit,
        "architecture": architecture
    });
    if let Some(vendor) = vendor {
        info["vendor"] = json!(vendor);
    }
    Some(info)
}

/// spawn `<java> ... -version` 并限时收集输出（CREATE_NO_WINDOW；输出按 stderr\nstdout 合并）
fn run_probe(exe: &str, args: &[&str], timeout_ms: u64) -> Option<String> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().ok()?;
    let stdout = child
        .stdout
        .take()
        .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>);
    let stderr = child
        .stderr
        .take()
        .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>);
    let read_all = |stream: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut s) = stream {
                let _ = std::io::Read::read_to_end(&mut s, &mut buf);
            }
            buf
        })
    };
    let out_t = read_all(stdout);
    let err_t = read_all(stderr);
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            Err(_) => return None,
        }
    }
    let out = out_t.join().ok()?;
    let err = err_t.join().ok()?;
    let mut text = String::from_utf8_lossy(&err).to_string();
    text.push('\n');
    text.push_str(&String::from_utf8_lossy(&out));
    Some(text)
}

// ---------------- 探测缓存（javaProbeCache.ts） ----------------

fn probe_cache_file(app: &AppHandle) -> PathBuf {
    settings::user_data_dir(app).join("java-probe-cache.json")
}

/// 缓存戳：exe 与 ../release 的大小+mtime（文件变化即失效）
fn probe_stamp(exe: &str) -> String {
    let mut stamps: Vec<String> = Vec::new();
    let release_file = Path::new(exe)
        .parent()
        .map(|d| d.join("..").join("release"))
        .unwrap_or_default();
    for p in [PathBuf::from(exe), release_file] {
        match std::fs::metadata(&p) {
            Ok(m) => stamps.push(format!(
                "{}:{}",
                m.len(),
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
            )),
            Err(_) => stamps.push(String::new()),
        }
    }
    stamps.join("|")
}

fn with_probe_cache<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut serde_json::Map<String, Value>) -> T,
) -> T {
    let mut guard = PROBE_CACHE.lock().unwrap();
    if guard.is_none() {
        let entries = std::fs::read(probe_cache_file(app))
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .and_then(|j| {
                if j["version"] == 1 {
                    j.get("entries").and_then(|e| e.as_object()).cloned()
                } else {
                    None
                }
            })
            .unwrap_or_default();
        *guard = Some(entries);
    }
    f(guard.as_mut().unwrap())
}

static PROBE_CACHE: Mutex<Option<serde_json::Map<String, Value>>> = Mutex::new(None);

fn persist_probe_cache(app: &AppHandle, entries: &serde_json::Map<String, Value>) {
    let file = probe_cache_file(app);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(&json!({ "version": 1, "entries": entries })) {
        let _ = std::fs::write(file, text);
    }
}

/// 带缓存的探测：命中条件 = 文件存在 + 戳一致 + 7 天内 + 字段有效
pub fn probe(app: &AppHandle, exe: &str) -> Option<Value> {
    if !Path::new(exe).exists() {
        return None;
    }
    let stamp = probe_stamp(exe);
    let cached: Option<Value> = with_probe_cache(app, |entries| {
        entries.get(exe).and_then(|item| {
            let at = item["at"].as_u64().unwrap_or(0);
            let fresh = at > 0 && now_ms() - at < PROBE_TTL_MS;
            if fresh && item["stamp"].as_str() == Some(stamp.as_str()) {
                let mut info = item["info"].clone();
                if info["major"].is_number() && info["version"].is_string() {
                    info["path"] = json!(exe);
                    return Some(info);
                }
            }
            None
        })
    });
    if cached.is_some() {
        return cached;
    }
    let args: Vec<&str> = JAVA_PROBE_VM_ARGS
        .iter()
        .copied()
        .chain(["-XshowSettings:properties", "-version"])
        .collect();
    let output = run_probe(exe, &args, PROBE_TIMEOUT_MS)?;
    let parsed = parse_java_probe_output(&output)?;
    with_probe_cache(app, |entries| {
        entries.insert(
            exe.to_string(),
            json!({ "stamp": stamp, "at": now_ms(), "info": parsed }),
        );
        persist_probe_cache(app, entries);
    });
    let mut info = parsed;
    info["path"] = json!(exe);
    Some(info)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

// ---------------- 候选收集（java.ts quickCandidates） ----------------

fn runtimes_dir(app: &AppHandle) -> PathBuf {
    Path::new(&installer::default_folder_path(app))
        .join(installer::DATA_DIR_NAME)
        .join("runtimes")
}

fn quick_candidates(app: &AppHandle, run_where: bool) -> Vec<JavaCandidate> {
    // run_where（where.exe 探测）仅 Windows；unix 的 PATH 扫描已覆盖
    #[cfg(not(windows))]
    let _ = run_where;
    let mut map: HashMap<String, JavaCandidate> = HashMap::new();
    let s = settings::get(app);

    // 1. 用户指定 / 手动添加
    add_candidate(&mut map, s["javaPath"].as_str(), "当前配置");
    if let Some(list) = s["javaCustom"].as_array() {
        for exe in list {
            add_candidate(&mut map, exe.as_str(), "手动添加");
        }
    }

    // 2. JAVA_HOME
    add_candidate(
        &mut map,
        std::env::var("JAVA_HOME").ok().as_deref(),
        "JAVA_HOME",
    );

    // 3. PATH（unix 上 PATH 条目通常就是 bin 目录本身，executable_paths 会补齐 java 名）
    let path_env = std::env::var("Path")
        .or_else(|_| std::env::var("PATH"))
        .unwrap_or_default();
    for item in path_env.split(crate::platform::path_env_separator()) {
        if !item.trim().is_empty() {
            add_candidate(&mut map, Some(item.trim()), "PATH");
        }
    }
    #[cfg(windows)]
    if run_where {
        if let Some(out) = run_probe("where.exe", &["java"], 10_000) {
            for line in out.lines() {
                add_candidate(&mut map, Some(line.trim()), "PATH");
            }
        }
    }

    // 4. 各平台常见安装目录
    #[cfg(windows)]
    {
        let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        for dn in [
            "Java",
            "Eclipse Adoptium",
            "Microsoft",
            "Zulu",
            "Amazon Corretto",
            "BellSoft\\Liberica",
            "JavaSoft\\JRE",
        ] {
            let base = format!("{}\\Program Files\\{}", system_drive, dn);
            if let Ok(entries) = std::fs::read_dir(&base) {
                for sub in entries.flatten() {
                    add_candidate(
                        &mut map,
                        Some(&sub.path().to_string_lossy()),
                        "常见安装目录",
                    );
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // 系统与用户的 JVM 安装位置（IntelliJ 等 IDE 也写这里）
        let home = dirs::home_dir().unwrap_or_default();
        for base in [
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            PathBuf::from("/System/Library/Java/JavaVirtualMachines"),
            home.join("Library").join("Java").join("JavaVirtualMachines"),
            home.join("jvm"),
        ] {
            if let Ok(entries) = std::fs::read_dir(&base) {
                for sub in entries.flatten() {
                    let bundled_home = sub.path().join("Contents").join("Home");
                    if bundled_home.is_dir() {
                        add_candidate(
                            &mut map,
                            Some(&bundled_home.to_string_lossy()),
                            "常见安装目录",
                        );
                    } else {
                        add_candidate(
                            &mut map,
                            Some(&sub.path().to_string_lossy()),
                            "常见安装目录",
                        );
                    }
                }
            }
        }
        // Homebrew openjdk（opt 是稳定别名，Cellar 里是实际版本目录）
        for base in [
            "/opt/homebrew/opt",
            "/opt/homebrew/Cellar",
            "/usr/local/opt",
            "/usr/local/Cellar",
        ] {
            if let Ok(entries) = std::fs::read_dir(base) {
                for sub in entries.flatten() {
                    let name = sub.file_name().to_string_lossy().to_lowercase();
                    if !name.starts_with("openjdk") {
                        continue;
                    }
                    // opt/openjdk@21 → libexec/openjdk.jdk/Contents/Home；Cellar/openjdk@21/21.0.x/ 同构
                    let nested = sub
                        .path()
                        .join("libexec")
                        .join("openjdk.jdk")
                        .join("Contents")
                        .join("Home");
                    if nested.is_dir() {
                        add_candidate(&mut map, Some(&nested.to_string_lossy()), "Homebrew");
                    } else {
                        add_candidate(&mut map, Some(&sub.path().to_string_lossy()), "Homebrew");
                    }
                }
            }
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // 发行版 JVM 汇集处：每个子目录都是一个 JAVA_HOME（或其上两层）
        for base in ["/usr/lib/jvm", "/usr/java", "/opt/java", "/opt/jdk"] {
            if let Ok(entries) = std::fs::read_dir(base) {
                for sub in entries.flatten() {
                    add_candidate(
                        &mut map,
                        Some(&sub.path().to_string_lossy()),
                        "常见安装目录",
                    );
                }
            }
        }
    }

    // 4b. 官方启动器运行时目录
    #[cfg(windows)]
    let rt_bases = vec![dirs::data_dir()
        .unwrap_or_default()
        .join(".minecraft")
        .join("runtime")];
    #[cfg(target_os = "macos")]
    let rt_bases = vec![dirs::home_dir()
        .unwrap_or_default()
        .join("Library")
        .join("Application Support")
        .join("minecraft")
        .join("runtime")];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let rt_bases = {
        let mut v = vec![dirs::home_dir()
            .unwrap_or_default()
            .join(".minecraft")
            .join("runtime")];
        if let Some(d) = dirs::data_dir() {
            v.push(d.join(".minecraft").join("runtime"));
        }
        v
    };
    for rt_base in rt_bases {
        if let Ok(l1s) = std::fs::read_dir(&rt_base) {
            for l1 in l1s.flatten() {
                let l1p = l1.path();
                if let Ok(l2s) = std::fs::read_dir(&l1p) {
                    for l2 in l2s.flatten() {
                        add_candidate(
                            &mut map,
                            Some(&l2.path().join(l1.file_name()).to_string_lossy()),
                            "Minecraft 官方 Runtime",
                        );
                    }
                }
            }
        }
    }

    // 5. 启动器自管理 runtimes 目录（官方包层级不定：组件目录本身或其子目录下找得到 bin\java.exe 才算）
    if let Ok(entries) = std::fs::read_dir(runtimes_dir(app)) {
        for sub in entries.flatten() {
            let dir = sub.path();
            if !dir.is_dir() {
                continue;
            }
            let mut found = dir.join("bin").join(JAVA_EXE).is_file();
            if !found {
                if let Ok(l1s) = std::fs::read_dir(&dir) {
                    for l1 in l1s.flatten() {
                        if l1.path().join("bin").join(JAVA_EXE).is_file() {
                            add_candidate(
                                &mut map,
                                Some(&l1.path().to_string_lossy()),
                                "WUHUICL Runtime",
                            );
                            found = true;
                        } else if let Ok(l2s) = std::fs::read_dir(l1.path()) {
                            for l2 in l2s.flatten() {
                                if l2.path().join("bin").join(JAVA_EXE).is_file() {
                                    add_candidate(
                                        &mut map,
                                        Some(&l2.path().to_string_lossy()),
                                        "WUHUICL Runtime",
                                    );
                                    found = true;
                                }
                            }
                        }
                    }
                }
            }
            if found && dir.join("bin").join(JAVA_EXE).is_file() {
                add_candidate(&mut map, Some(&dir.to_string_lossy()), "WUHUICL Runtime");
            }
        }
    }

    map.into_values().collect()
}

// ---------------- 扫描缓存 ----------------

fn scan_cache_file(app: &AppHandle) -> PathBuf {
    settings::user_data_dir(app).join("java-scan-cache.json")
}

fn read_persistent_cache(app: &AppHandle) -> Option<(u64, Vec<Value>)> {
    let raw = std::fs::read(scan_cache_file(app)).ok()?;
    let parsed: Value = serde_json::from_slice(&raw).ok()?;
    if parsed["version"] != 1 {
        return None;
    }
    let time = parsed["scannedAt"].as_u64()?;
    let list: Vec<Value> = parsed["list"]
        .as_array()?
        .iter()
        .filter(|item| {
            item["path"].is_string()
                && item["major"].is_number()
                && item["version"].is_string()
                && item["is64Bit"].is_boolean()
                && Path::new(item["path"].as_str().unwrap_or("")).exists()
        })
        .cloned()
        .collect();
    Some((time, list))
}

fn write_persistent_cache(app: &AppHandle, list: &[Value]) {
    let file = scan_cache_file(app);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let payload = json!({ "version": 1, "scannedAt": now_ms(), "list": list });
    if let Ok(text) = serde_json::to_string_pretty(&payload) {
        let _ = std::fs::write(file, text);
    }
}

fn cached_complete_list(app: &AppHandle, max_age: u64) -> Option<Vec<Value>> {
    {
        let cache = SCAN_CACHE.lock().unwrap();
        if let Some(c) = cache.as_ref() {
            if c.complete && now_ms() - c.time < max_age {
                return Some(c.list.clone());
            }
        }
    }
    let (time, list) = read_persistent_cache(app)?;
    if now_ms() - time >= max_age {
        return None;
    }
    let mut cache = SCAN_CACHE.lock().unwrap();
    *cache = Some(ScanCache {
        time,
        list: list.clone(),
        complete: true,
    });
    Some(list)
}

fn sort_java(mut list: Vec<Value>) -> Vec<Value> {
    list.sort_by(|a, b| {
        let am = a["major"].as_i64().unwrap_or(0);
        let bm = b["major"].as_i64().unwrap_or(0);
        bm.cmp(&am)
            .then_with(|| {
                b["is64Bit"]
                    .as_bool()
                    .unwrap_or(false)
                    .cmp(&a["is64Bit"].as_bool().unwrap_or(false))
            })
            .then_with(|| {
                a["path"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .cmp(&b["path"].as_str().unwrap_or("").to_lowercase())
            })
    });
    list
}

/// java.ts mergeCustom：合并手动添加 + 过滤隐藏
fn merge_custom(app: &AppHandle, list: Vec<Value>) -> Vec<Value> {
    let s = settings::get(app);
    let hidden: HashSet<String> = s["javaHidden"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p.as_str())
                .flat_map(|p| {
                    [
                        path_key(p),
                        path_key(&real_executable(p).unwrap_or_else(|| p.to_string())),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();
    let auto: Vec<Value> = list
        .into_iter()
        .filter(|j| {
            let p = j["path"].as_str().unwrap_or("");
            !hidden.contains(&path_key(p))
                && !hidden.contains(&path_key(
                    &real_executable(p).unwrap_or_else(|| p.to_string()),
                ))
        })
        .collect();
    let mut manual: Vec<Value> = Vec::new();
    if let Some(custom) = s["javaCustom"].as_array() {
        for p in custom.iter().filter_map(|v| v.as_str()) {
            let real = match real_executable(p) {
                Some(r) => r,
                None => continue,
            };
            if hidden.contains(&path_key(&real)) {
                continue;
            }
            if auto
                .iter()
                .any(|j| path_key(j["path"].as_str().unwrap_or("")) == path_key(&real))
            {
                continue;
            }
            if manual
                .iter()
                .any(|j| path_key(j["path"].as_str().unwrap_or("")) == path_key(&real))
            {
                continue;
            }
            if let Some(info) = probe(app, &real) {
                let mut item = info;
                item["source"] = json!("manual");
                item["sourceDetail"] = json!("手动添加");
                manual.push(item);
            }
        }
    }
    manual.extend(auto);
    sort_java(manual)
}

/// java.ts scanJava：启动热路径的同步快速扫描（不遍历磁盘）
pub fn scan_quick(app: &AppHandle, refresh: bool) -> Vec<Value> {
    if !refresh {
        {
            let cache = SCAN_CACHE.lock().unwrap();
            if let Some(c) = cache.as_ref() {
                if now_ms() - c.time < SCAN_TTL_MS {
                    return merge_custom(app, c.list.clone());
                }
            }
        }
        if let Some(persisted) = cached_complete_list(app, PERSISTENT_SCAN_TTL_MS) {
            return merge_custom(app, persisted);
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    for candidate in quick_candidates(app, true) {
        let Some(real) = real_executable(&candidate.executable) else {
            continue;
        };
        let key = path_key(&real);
        if seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        if let Some(info) = probe(app, &real) {
            let mut item = info;
            item["path"] = json!(candidate.executable);
            item["source"] = json!("auto");
            item["sourceDetail"] = json!(candidate.source_detail);
            out.push(item);
        }
    }
    let list = sort_java(out);
    {
        let mut cache = SCAN_CACHE.lock().unwrap();
        *cache = Some(ScanCache {
            time: now_ms(),
            list: list.clone(),
            complete: false,
        });
    }
    merge_custom(app, list)
}

/// java.ts listJavaSummary：4 线程并发探测（java:list）
fn list_java_summary(app: &AppHandle) -> Vec<Value> {
    let started = std::time::Instant::now();
    let s = settings::get(app);
    let mut candidates: Vec<JavaCandidate> = quick_candidates(app, false);
    if let Some((_, list)) = read_persistent_cache(app) {
        for info in list {
            candidates.push(JavaCandidate {
                executable: info["path"].as_str().unwrap_or("").to_string(),
                source_detail: info["sourceDetail"]
                    .as_str()
                    .unwrap_or("已缓存")
                    .to_string(),
            });
        }
    }
    let mut unique: HashMap<String, JavaCandidate> = HashMap::new();
    for c in candidates {
        if let Some(real) = real_executable(&c.executable) {
            let key = path_key(&real);
            unique.entry(key).or_insert(JavaCandidate {
                executable: real,
                source_detail: c.source_detail,
            });
        }
    }
    let pending: Vec<JavaCandidate> = unique.into_values().collect();
    let cursor = Arc::new(AtomicUsize::new(0));
    let found: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let workers = pending.len().min(4).max(1);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let cursor = cursor.clone();
            let found = found.clone();
            let pending = &pending;
            scope.spawn(move || loop {
                let index = cursor.fetch_add(1, Ordering::SeqCst);
                if index >= pending.len() {
                    return;
                }
                let c = &pending[index];
                let info = probe(app, &c.executable);
                if let Some(info) = info {
                    let mut item = info;
                    item["source"] = json!(if c.source_detail == "手动添加" {
                        "manual"
                    } else {
                        "auto"
                    });
                    item["sourceDetail"] = json!(c.source_detail);
                    found.lock().unwrap().push(item);
                }
            });
        }
    });
    let hidden: HashSet<String> = s["javaHidden"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| p.as_str()).map(path_key).collect())
        .unwrap_or_default();
    let list: Vec<Value> = found
        .lock()
        .unwrap()
        .iter()
        .filter(|j| !hidden.contains(&path_key(j["path"].as_str().unwrap_or(""))))
        .cloned()
        .collect();
    let _ = started;
    sort_java(list)
}

// ---------------- 注册表 / 系统登记扫描（java.ts registryJavaHomes） ----------------

#[cfg(windows)]
const REGISTRY_JAVA_KEYS: &[(&str, bool)] = &[
    ("SOFTWARE\\JavaSoft", false),
    ("SOFTWARE\\WOW6432Node\\JavaSoft", false),
    ("SOFTWARE\\JavaSoft", true), // HKCU
    ("SOFTWARE\\Eclipse Adoptium", false),
    ("SOFTWARE\\WOW6432Node\\Eclipse Adoptium", false),
    ("SOFTWARE\\Microsoft\\JDK", false),
    ("SOFTWARE\\WOW6432Node\\Microsoft\\JDK", false),
    ("SOFTWARE\\Azul Systems", false),
    ("SOFTWARE\\BellSoft", false),
    ("SOFTWARE\\Amazon Corretto", false),
];

#[cfg(windows)]
fn registry_value_strings(key: &windows_registry::Key, out: &mut Vec<String>, depth: usize) {
    if depth > 4 {
        return;
    }
    if let Ok(values) = key.values() {
        for (name, value) in values {
            let lname = name.to_lowercase();
            if matches!(
                lname.as_str(),
                "javahome" | "java_home" | "path" | "home" | "installationpath"
            ) {
                if let Ok(s) = String::try_from(value) {
                    let expanded = expand_windows_environment(&s);
                    if regex::Regex::new(r"^[a-z]:\\")
                        .unwrap()
                        .is_match(&expanded.to_lowercase())
                    {
                        out.push(expanded);
                    }
                }
            }
        }
    }
    if let Ok(keys) = key.keys() {
        for sub in keys {
            if let Ok(sub_key) = key.open(&sub) {
                registry_value_strings(&sub_key, out, depth + 1);
            }
        }
    }
}

/// Windows：注册表逐层找 JavaHome；macOS/Linux：系统登记的 JVM 位置与包管理器登记项。
#[cfg(windows)]
fn registry_java_homes() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (sub_key, hkcu) in REGISTRY_JAVA_KEYS {
        let opened = if *hkcu {
            windows_registry::CURRENT_USER.open(sub_key)
        } else {
            windows_registry::LOCAL_MACHINE.open(sub_key)
        };
        if let Ok(key) = opened {
            registry_value_strings(&key, &mut out, 0);
        }
    }
    // 去重（大小写不敏感，保序）
    let mut seen: HashSet<String> = HashSet::new();
    let mut result = Vec::new();
    for item in out {
        let normalized = item.replace('/', "\\");
        if seen.insert(normalized.to_lowercase()) {
            result.push(normalized);
        }
    }
    result
}

#[cfg(any(target_os = "macos", test))]
fn java_home_listing_path(line: &str, exists: impl Fn(&Path) -> bool) -> Option<String> {
    let line = line.trim_end();
    line.char_indices()
        .filter(|(index, ch)| {
            *ch == '/'
                && (*index == 0
                    || line[..*index]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_whitespace() || c == '"'))
        })
        .filter_map(|(start, _)| {
            let tail = &line[start..];
            let end = tail.find('"').unwrap_or(tail.len());
            let candidate = tail[..end].trim();
            (!candidate.is_empty() && exists(Path::new(candidate)))
                .then(|| candidate.to_string())
        })
        .last()
}

/// macOS/Linux 的等价物：系统 JVM 登记位置 + 包管理器/工具登记项。
/// 返回 JAVA_HOME 目录（executable_paths 同时兼容已指向 java 的情况）。
#[cfg(not(windows))]
fn registry_java_homes() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();

    #[cfg(target_os = "macos")]
    {
        // /usr/libexec/java_home -V 列出所有已登记 JVM（输出在 stderr，行尾是安装路径）
        if let Some(listing) = run_probe("/usr/libexec/java_home", &["-V"], 10_000) {
            for line in listing.lines() {
                let trimmed = line.trim();
                // 路径可能带引号或空格，只能按绝对路径起点解析，不能按空格切分。
                if let Some(path) = java_home_listing_path(trimmed, |p| p.is_dir()) {
                    out.push(path);
                }
            }
        }
        if let Some(default) = run_probe("/usr/libexec/java_home", &[], 10_000) {
            let line = default.lines().find(|l| l.starts_with('/')).unwrap_or("");
            if !line.is_empty() && Path::new(line).is_dir() {
                out.push(line.to_string());
            }
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Debian/Ubuntu 的 update-alternatives 登记表（返回各候选 java 的绝对路径）
        if let Some(listing) = run_probe("update-alternatives", &["--list", "java"], 10_000) {
            for line in listing.lines() {
                let l = line.trim();
                if l.starts_with('/') {
                    out.push(l.to_string());
                }
            }
        }
    }

    // 去重（保序）
    let mut seen: HashSet<String> = HashSet::new();
    out.into_iter().filter(|p| seen.insert(p.clone())).collect()
}

// ---------------- 完整扫描（java.ts scanJavaInstallations） ----------------

struct ScanRoot {
    directory: String,
    label: String,
    max_depth: usize,
    max_directories: usize,
    shallow_depth: Option<usize>,
}

fn add_scan_root(roots: &mut HashMap<String, ScanRoot>, root: ScanRoot) {
    if !Path::new(&root.directory).is_dir() {
        return;
    }
    let key = path_key(&root.directory);
    match roots.get(&key) {
        Some(existing) if existing.max_depth >= root.max_depth => {}
        _ => {
            roots.insert(key, root);
        }
    }
}

/// javaScanUtils.shouldPruneJavaDirectory：大目录扫描永不进入
fn should_prune_java_directory(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "$recycle.bin"
            | "system volume information"
            | "windows"
            | "winsxs"
            | "system32"
            | "syswow64"
            | "node_modules"
            | ".git"
            | "libraries"
            | "assets"
            | "versions"
            | "mods"
            | "saves"
            | "screenshots"
            | "logs"
            | "crash-reports"
            | "jmods"
            | "lib"
            | "legal"
            | "include"
            | "src"
            | "cache"
            | "caches"
            | "temp"
            | "tmp"
    )
}

#[cfg(windows)]
fn fixed_windows_drives() -> Vec<String> {
    let mut drives = Vec::new();
    for c in b'C'..=b'Z' {
        let drive = format!("{}:\\", c as char);
        if Path::new(&drive).is_dir() {
            drives.push((c as char).to_string() + ":");
        }
    }
    if drives.is_empty() {
        drives.push(
            std::env::var("SystemDrive")
                .unwrap_or_else(|_| "C:".into())
                .to_uppercase(),
        );
    }
    drives
}

#[cfg(windows)]
fn windows_scan_roots(drives: &[String]) -> Vec<ScanRoot> {
    let mut roots: HashMap<String, ScanRoot> = HashMap::new();
    let vendor_dirs = [
        "Java",
        "Eclipse Adoptium",
        "Microsoft",
        "Zulu",
        "Amazon Corretto",
        "BellSoft",
        "IBM",
        "Semeru",
        "JetBrains",
        "Android",
        "Minecraft Launcher",
        "PrismLauncher",
        "Modrinth App",
        "CurseForge",
    ];
    let root_hints = regex::Regex::new(
        r"^(?:java|jdk|jre)(?:[-_. ].*)?$|^(?:apps?|tools?|software|programs?|development|dev|minecraft|games?|launchers?|runtimes?)$",
    )
    .unwrap();
    for drive in drives {
        add_scan_root(
            &mut roots,
            ScanRoot {
                directory: format!("{}\\", drive),
                label: format!("{} 固定磁盘浅层扫描", drive),
                max_depth: 10,
                max_directories: 8000,
                shallow_depth: Some(2),
            },
        );
        for program_dir in ["Program Files", "Program Files (x86)"] {
            for vendor in vendor_dirs {
                add_scan_root(
                    &mut roots,
                    ScanRoot {
                        directory: format!("{}\\{}\\{}", drive, program_dir, vendor),
                        label: format!("{} 常见安装目录", drive),
                        max_depth: 7,
                        max_directories: 12000,
                        shallow_depth: None,
                    },
                );
            }
        }
        for name in [
            "Java",
            "JDK",
            "JRE",
            "Apps",
            "Tools",
            "Software",
            "Programs",
            "Development",
            "Dev",
            "Minecraft",
            "Games",
            "Launchers",
            "Runtimes",
        ] {
            add_scan_root(
                &mut roots,
                ScanRoot {
                    directory: format!("{}\\{}", drive, name),
                    label: format!("{} 本地磁盘", drive),
                    max_depth: 6,
                    max_directories: 12000,
                    shallow_depth: None,
                },
            );
        }
        if let Ok(top) = std::fs::read_dir(format!("{}\\", drive)) {
            for item in top.flatten() {
                let name = item.file_name().to_string_lossy().to_string();
                if !root_hints.is_match(&name) {
                    continue;
                }
                add_scan_root(
                    &mut roots,
                    ScanRoot {
                        directory: item.path().to_string_lossy().to_string(),
                        label: format!("{} 本地磁盘", drive),
                        max_depth: 6,
                        max_directories: 12000,
                        shallow_depth: None,
                    },
                );
            }
        }
    }

    let user_home = dirs::home_dir().unwrap_or_default();
    let app_data = dirs::data_dir().unwrap_or_default();
    let local_app_data = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            app_data
                .parent()
                .map(|p| p.join("Local"))
                .unwrap_or_default()
        });
    let user_roots: Vec<(PathBuf, &str, usize)> = vec![
        (
            app_data.join(".minecraft").join("runtime"),
            "Minecraft 官方 Runtime",
            8,
        ),
        (app_data.join("PrismLauncher"), "Prism Launcher Runtime", 7),
        (app_data.join("ModrinthApp"), "Modrinth Runtime", 7),
        (app_data.join("com.modrinth.theseus"), "Modrinth Runtime", 8),
        (local_app_data.join("Programs"), "用户程序目录", 6),
        (user_home.join(".jdks"), "IDE JDK", 5),
        (user_home.join(".gradle").join("jdks"), "Gradle JDK", 5),
        (user_home.join(".lunarclient"), "Lunar Client Runtime", 7),
        (user_home.join(".badlion"), "Badlion Runtime", 7),
    ];
    for (directory, label, max_depth) in user_roots {
        add_scan_root(
            &mut roots,
            ScanRoot {
                directory: directory.to_string_lossy().to_string(),
                label: label.to_string(),
                max_depth,
                max_directories: 16000,
                shallow_depth: None,
            },
        );
    }
    roots.into_values().collect()
}

/// 扫描根汇总入口：Windows 走固定盘符全量扫描；unix 走约定的 JVM 位置
fn scan_roots() -> Vec<ScanRoot> {
    #[cfg(windows)]
    {
        let drives = fixed_windows_drives();
        windows_scan_roots(&drives)
    }
    #[cfg(not(windows))]
    {
        unix_scan_roots()
    }
}

/// macOS/Linux：没有盘符可扫，全量扫根目录代价高且无意义，
/// 只扫约定位置（发行版/包管理器/IDE/启动器的 JVM 目录）。
#[cfg(not(windows))]
fn unix_scan_roots() -> Vec<ScanRoot> {
    let mut roots: HashMap<String, ScanRoot> = HashMap::new();
    let mut push =
        |roots: &mut HashMap<String, ScanRoot>, dir: PathBuf, label: &str, depth: usize| {
            add_scan_root(
                roots,
                ScanRoot {
                    directory: dir.to_string_lossy().to_string(),
                    label: label.to_string(),
                    max_depth: depth,
                    max_directories: 4000,
                    shallow_depth: None,
                },
            );
        };
    let home = dirs::home_dir().unwrap_or_default();

    #[cfg(target_os = "macos")]
    {
        push(
            &mut roots,
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            "系统 JVM 目录",
            4,
        );
        push(
            &mut roots,
            home.join("Library")
                .join("Java")
                .join("JavaVirtualMachines"),
            "用户 JVM 目录",
            4,
        );
        push(&mut roots, home.join("jvm"), "用户 JVM 目录", 4);
        push(
            &mut roots,
            PathBuf::from("/opt/homebrew/opt"),
            "Homebrew",
            4,
        );
        push(
            &mut roots,
            PathBuf::from("/opt/homebrew/Cellar"),
            "Homebrew",
            5,
        );
        push(&mut roots, PathBuf::from("/usr/local/opt"), "Homebrew", 4);
        push(
            &mut roots,
            PathBuf::from("/usr/local/Cellar"),
            "Homebrew",
            5,
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        push(
            &mut roots,
            PathBuf::from("/usr/lib/jvm"),
            "发行版 JVM 目录",
            4,
        );
        push(&mut roots, PathBuf::from("/opt"), "自定义安装", 4);
        push(&mut roots, PathBuf::from("/usr/local"), "本地安装", 3);
    }
    // 两个平台共有的：IDE / 构建工具 / 第三方启动器
    push(&mut roots, home.join(".jdks"), "IDE JDK", 4);
    push(
        &mut roots,
        home.join(".gradle").join("jdks"),
        "Gradle JDK",
        4,
    );
    push(
        &mut roots,
        home.join(".sdkman").join("candidates").join("java"),
        "SDKMAN",
        4,
    );
    if let Some(data) = dirs::data_dir() {
        push(
            &mut roots,
            data.join("PrismLauncher"),
            "Prism Launcher Runtime",
            6,
        );
        push(&mut roots, data.join("ModrinthApp"), "Modrinth Runtime", 6);
    }
    #[cfg(target_os = "macos")]
    push(
        &mut roots,
        home.join("Library")
            .join("Application Support")
            .join("minecraft")
            .join("runtime"),
        "Minecraft 官方 Runtime",
        6,
    );
    #[cfg(all(unix, not(target_os = "macos")))]
    push(
        &mut roots,
        home.join(".minecraft").join("runtime"),
        "Minecraft 官方 Runtime",
        6,
    );

    roots.into_values().collect()
}

/// java.ts discoverInRoot：BFS + java/jdk/jre 线索深挖
fn discover_in_root(
    root: &ScanRoot,
    candidates: &mut HashMap<String, JavaCandidate>,
    rec: &TaskRecord,
) -> usize {
    let mut queue: Vec<(String, usize, bool)> = vec![(root.directory.clone(), 0, false)];
    let deep_hint = regex::Regex::new(r"^(?:java|jdk|jre|jbr|runtime)(?:[-_. ].*)?$").unwrap();
    let mut cursor = 0;
    let mut visited = 0;
    while cursor < queue.len() && visited < root.max_directories {
        if rec.cancelled.load(Ordering::SeqCst) {
            return visited;
        }
        tasks::wait_while_paused(rec);
        let (current, depth, promoted) = queue[cursor].clone();
        cursor += 1;
        visited += 1;
        let entries = match std::fs::read_dir(&current) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            if rec.cancelled.load(Ordering::SeqCst) {
                return visited;
            }
            let full = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
            if is_file && name.to_lowercase() == JAVA_EXE {
                add_candidate(candidates, Some(&full.to_string_lossy()), &root.label);
                continue;
            }
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let is_symlink = entry.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            if !is_dir || is_symlink || should_prune_java_directory(&name) {
                continue;
            }
            let promoted = promoted || deep_hint.is_match(&name);
            let depth = depth + 1;
            let depth_limit = if promoted {
                root.max_depth
            } else {
                root.shallow_depth.unwrap_or(root.max_depth)
            };
            if depth > depth_limit {
                continue;
            }
            queue.push((full.to_string_lossy().to_string(), depth, promoted));
        }
    }
    visited
}

fn scan_progress(
    app: &AppHandle,
    emit: &(dyn Fn(&Value) + Send + Sync),
    progress: f64,
    text: &str,
) {
    emit(
        &json!({ "stage": "java-scan", "progress": progress, "overall": progress, "text": text, "indeterminate": false }),
    );
    let _ = app;
}

/// java.ts scanJavaInstallations：注册表 + 环境变量 + 固定磁盘全量扫描
fn scan_java_installations(
    app: &AppHandle,
    rec: &TaskRecord,
    emit: &(dyn Fn(&Value) + Send + Sync),
    refresh: bool,
) -> Result<Vec<Value>, String> {
    let started = std::time::Instant::now();
    if !refresh {
        if let Some(cached) = cached_complete_list(app, PERSISTENT_SCAN_TTL_MS) {
            scan_progress(
                app,
                emit,
                1.0,
                &format!("已从缓存载入 {} 个 Java", cached.len()),
            );
            return Ok(merge_custom(app, cached));
        }
    }
    if rec.cancelled.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }
    scan_progress(app, emit, 0.02, "正在读取 Java 配置、PATH 与系统登记…");
    let mut candidates: HashMap<String, JavaCandidate> = HashMap::new();
    for candidate in quick_candidates(app, true) {
        add_candidate(
            &mut candidates,
            Some(&candidate.executable),
            &candidate.source_detail,
        );
    }
    for home in registry_java_homes() {
        add_candidate(
            &mut candidates,
            Some(&home),
            if cfg!(windows) {
                "Windows 注册表"
            } else {
                "系统登记"
            },
        );
    }
    if rec.cancelled.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }
    let roots = scan_roots();
    for (i, root) in roots.iter().enumerate() {
        scan_progress(
            app,
            emit,
            0.08 + (i as f64 / roots.len().max(1) as f64) * 0.52,
            &format!("正在扫描 {}：{}", root.label, root.directory),
        );
        discover_in_root(root, &mut candidates, rec);
    }
    if rec.cancelled.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }

    // 去重到真实可执行文件
    let mut unique: HashMap<String, JavaCandidate> = HashMap::new();
    for candidate in candidates.values() {
        let Some(real) = real_executable(&candidate.executable) else {
            continue;
        };
        let key = path_key(&real);
        unique.entry(key).or_insert(JavaCandidate {
            executable: real,
            source_detail: candidate.source_detail.clone(),
        });
    }
    let pending: Vec<JavaCandidate> = unique.into_values().collect();
    let found: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let cursor = Arc::new(AtomicUsize::new(0));
    let completed = Arc::new(AtomicUsize::new(0));
    let total = pending.len();
    let workers = total.min(4).max(1);
    std::thread::scope(|scope| -> Result<(), String> {
        for _ in 0..workers {
            let cursor = cursor.clone();
            let found = found.clone();
            let completed = completed.clone();
            let pending = &pending;
            scope.spawn(move || loop {
                if rec.cancelled.load(Ordering::SeqCst) {
                    return;
                }
                tasks::wait_while_paused(rec);
                let index = cursor.fetch_add(1, Ordering::SeqCst);
                if index >= pending.len() {
                    return;
                }
                let candidate = &pending[index];
                let info = probe(app, &candidate.executable);
                let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
                let text = match &info {
                    Some(i) => format!(
                        "正在验证 Java {}/{}：Java {} {}",
                        done,
                        total,
                        i["major"].as_i64().unwrap_or(0),
                        i["architecture"].as_str().unwrap_or("")
                    ),
                    None => format!("正在验证 Java {}/{}", done, total),
                };
                scan_progress(
                    app,
                    emit,
                    0.62 + (done as f64 / total.max(1) as f64) * 0.37,
                    &text,
                );
                if let Some(i) = info {
                    let mut item = i;
                    item["path"] = json!(candidate.executable);
                    item["source"] = json!("auto");
                    item["sourceDetail"] = json!(candidate.source_detail);
                    found.lock().unwrap().push(item);
                }
            });
        }
        Ok(())
    })?;
    if rec.cancelled.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }

    let list = sort_java(found.lock().unwrap().clone());
    {
        let mut cache = SCAN_CACHE.lock().unwrap();
        *cache = Some(ScanCache {
            time: now_ms(),
            list: list.clone(),
            complete: true,
        });
    }
    write_persistent_cache(app, &list);
    // 用户点「重新扫描」= 要一份最新真相：曾被隐藏但磁盘上真实存在的 Java 自动解除隐藏
    if refresh {
        let s = settings::get(app);
        let hidden = s["javaHidden"].as_array().cloned().unwrap_or_default();
        if !hidden.is_empty() {
            let found_keys: HashSet<String> = list
                .iter()
                .filter_map(|j| j["path"].as_str())
                .map(path_key)
                .collect();
            let restore: Vec<Value> = hidden
                .iter()
                .filter(|p| {
                    p.as_str()
                        .map(|p| found_keys.contains(&path_key(p)))
                        .unwrap_or(false)
                })
                .cloned()
                .collect();
            if !restore.is_empty() {
                let remaining: Vec<Value> = hidden
                    .into_iter()
                    .filter(|p| {
                        p.as_str()
                            .map(|p| !found_keys.contains(&path_key(p)))
                            .unwrap_or(true)
                    })
                    .collect();
                let _ = settings::save(app, json!({ "javaHidden": remaining }));
            }
        }
    }
    let _ = started;
    scan_progress(
        app,
        emit,
        1.0,
        &format!("扫描完成，共找到 {} 个可用 Java", list.len()),
    );
    Ok(merge_custom(app, list))
}

// ---------------- 通道实现 ----------------

/// java:refresh：注册任务 + 后台完整扫描（invoke 阻塞至完成，与原版 await 一致）
fn java_refresh(app: &AppHandle, args: &[Value]) -> Result<Value, String> {
    {
        let active = ACTIVE_SCAN_TASK.lock().unwrap();
        if active.is_some() {
            return Err("Java 扫描已在进行中".into());
        }
    }
    let refresh = args
        .first()
        .map(|v| v != &Value::Bool(false))
        .unwrap_or(true);
    let rec = tasks::register_task("扫描本机 Java", "java");
    *ACTIVE_SCAN_TASK.lock().unwrap() = Some(rec.id.clone());
    let task_id = rec.id.clone();
    let task_title = rec.title.clone();
    let app2 = app.clone();
    let task_id2 = task_id.clone();
    let result = (|| -> Result<Vec<Value>, String> {
        // 进度归一化需可变状态；emit 会进入扫描工作线程，用 Mutex 保证 Fn+Send+Sync
        let guard = Mutex::new(ProgressGuard::new());
        let emit = move |event: &Value| {
            let mut g = guard.lock().unwrap();
            let mut e = g.normalize(event);
            if let Some(obj) = e.as_object_mut() {
                obj.insert("taskId".into(), json!(task_id2));
                obj.insert("taskTitle".into(), json!(task_title));
            }
            tasks::emit_progress(&app2, e);
        };
        scan_java_installations(app, &rec, &emit, refresh)
    })();
    *ACTIVE_SCAN_TASK.lock().unwrap() = None;
    match result {
        Ok(list) => {
            tasks::task_done(app, &task_id, true, None, false, None);
            Ok(json!(list))
        }
        Err(e) => {
            let cancelled = e == "已取消" || rec.cancelled.load(Ordering::SeqCst);
            tasks::task_done(
                app,
                &task_id,
                false,
                Some(e.clone()),
                cancelled,
                Some("java-scan".into()),
            );
            Err(e)
        }
    }
}

/// java:cancelScan
fn cancel_scan() -> bool {
    let active = ACTIVE_SCAN_TASK.lock().unwrap().clone();
    match active {
        Some(task_id) => tasks::cancel_task(&task_id),
        None => false,
    }
}

/// java:addCustom（真实执行 -version 校验后加入 javaCustom）
fn add_custom_java(app: &AppHandle, java_path: &str) -> Result<(), String> {
    let real = real_executable(java_path);
    let info = real.as_ref().and_then(|r| probe(app, r));
    if info.is_none() {
        return Err("这不是有效的 Java（java -version 校验失败）".into());
    }
    let real = real.unwrap();
    let s = settings::get(app);
    let mut list: Vec<Value> = s["javaCustom"].as_array().cloned().unwrap_or_default();
    if !list.iter().any(|p| {
        p.as_str()
            .map(|p| path_key(p) == path_key(&real))
            .unwrap_or(false)
    }) {
        list.push(json!(real));
    }
    // 若曾被隐藏则取消隐藏
    let hidden: Vec<Value> = s["javaHidden"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            p.as_str()
                .map(|p| path_key(p) != path_key(&real))
                .unwrap_or(true)
        })
        .collect();
    settings::save(app, json!({ "javaCustom": list, "javaHidden": hidden }))?;
    Ok(())
}

/// java:pickAdd（ipc.ts）：弹窗选 exe → 校验入库 → 返回最新列表
fn pick_add_java(app: &AppHandle) -> Result<Value, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("Java 可执行文件", &["exe"])
        .add_filter("所有文件", &["*"])
        .blocking_pick_file();
    let Some(picked) = picked else {
        return Ok(Value::Null);
    };
    add_custom_java(app, &picked.to_string())?;
    Ok(json!(scan_quick(app, false)))
}

/// java:hide
fn hide_java(app: &AppHandle, java_path: &str) -> Result<(), String> {
    let s = settings::get(app);
    let mut hidden: Vec<Value> = s["javaHidden"].as_array().cloned().unwrap_or_default();
    let value = json!(java_path);
    if !hidden.contains(&value) {
        hidden.push(value);
    }
    settings::save(app, json!({ "javaHidden": hidden }))?;
    Ok(())
}

/// launch.rs selectJavaByMajor：need + 64位 + 架构精确匹配
pub fn select_by_major(list: &[Value], need: i64, architecture: &str) -> Option<Value> {
    list.iter()
        .find(|j| {
            j["major"].as_i64() == Some(need)
                && j["is64Bit"].as_bool().unwrap_or(false)
                && (architecture.is_empty()
                    || j["architecture"]
                        .as_str()
                        .map(|a| a == architecture)
                        .unwrap_or(false))
        })
        .cloned()
}

// ---------------- Mojang 官方运行时自动下载（PCL SelectOrDownloadJava / 美西螈 jre.rs 同款） ----------------
//
// 索引：https://piston-meta.mojang.com/v1/products/java-runtime/<固定hash>/all.json
// （piston-meta 在 bmclapi 模式下经 mirror_url 自动改写；文件下载走 download_candidates 双源兜底）
// 组件映射（美西螈 jre.rs:736-745 口径）：8→jre-legacy、16→alpha、17→gamma、21→delta、25→epsilon；
// 未映射的主版本按最近下限兜底（如 22/23/24 → delta 的 21 也能跑大多数场景，probe 校验兜底）。

static JAVA_INSTALL_LOCK: Mutex<()> = Mutex::new(());

const JAVA_RUNTIME_INDEX_URL: &str =
    "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

fn runtime_component(need: i64) -> &'static str {
    match need {
        8 => "jre-legacy",
        16 => "java-runtime-alpha",
        17 => "java-runtime-gamma",
        21 => "java-runtime-delta",
        25 => "java-runtime-epsilon",
        n if n >= 25 => "java-runtime-epsilon",
        n if n >= 21 => "java-runtime-delta",
        n if n >= 17 => "java-runtime-gamma",
        n if n >= 16 => "java-runtime-alpha",
        _ => "jre-legacy",
    }
}

fn runtime_manifest_entry<'a>(entries: &'a [Value], need: i64) -> Option<&'a Value> {
    entries
        .iter()
        .filter_map(|entry| {
            let name = entry.get("version")?.get("name")?.as_str()?;
            let major = parse_java_major(name)?;
            (major >= need).then_some((major, entry))
        })
        .max_by_key(|(major, _)| *major)
        .map(|(_, entry)| entry)
}

fn runtime_info_matches(info: &Value, need: i64, arch: &str) -> bool {
    let expected_arch = normalize_java_architecture(arch);
    info["major"]
        .as_i64()
        .is_some_and(|major| major >= need)
        && info["architecture"]
            .as_str()
            .map(normalize_java_architecture)
            .is_some_and(|actual| actual == expected_arch)
}

fn runtime_manifest_path(root: &Path, rel: &str) -> Option<PathBuf> {
    let path = Path::new(rel);
    if rel.is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(path))
}

fn runtime_link_target(root: &Path, dest: &Path, target: &str) -> Option<PathBuf> {
    let target = Path::new(target);
    if target.as_os_str().is_empty()
        || target.is_absolute()
        || target.as_os_str().to_string_lossy().contains('\0')
    {
        return None;
    }
    let mut resolved = dest.parent()?.to_path_buf();
    for component in target.components() {
        match component {
            Component::Normal(part) => resolved.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if !resolved.starts_with(root) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    resolved.starts_with(root).then_some(resolved)
}

#[cfg(unix)]
fn relative_link_target(from: &Path, to: &Path) -> Option<PathBuf> {
    let from: Vec<Component<'_>> = from.components().collect();
    let to: Vec<Component<'_>> = to.components().collect();
    let common = from
        .iter()
        .zip(&to)
        .take_while(|(a, b)| a == b)
        .count();
    let mut relative = PathBuf::new();
    for _ in common..from.len() {
        relative.push("..");
    }
    for component in &to[common..] {
        relative.push(component.as_os_str());
    }
    Some(relative)
}

#[cfg(unix)]
fn create_runtime_link(target: &Path, dest: &Path) -> Result<(), String> {
    if !target.is_file() {
        return Err(format!("运行时链接目标不存在或不是文件：{}", target.display()));
    }
    let parent = dest.parent().ok_or_else(|| "运行时链接路径无效".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let relative = relative_link_target(parent, target)
        .ok_or_else(|| "无法计算运行时链接目标".to_string())?;
    std::os::unix::fs::symlink(relative, dest)
        .map_err(|e| format!("创建运行时链接 {} 失败：{}", dest.display(), e))
}

#[cfg(windows)]
fn create_runtime_link(target: &Path, dest: &Path) -> Result<(), String> {
    if !target.is_file() {
        return Err(format!("运行时链接目标不存在或不是文件：{}", target.display()));
    }
    let parent = dest.parent().ok_or_else(|| "运行时链接路径无效".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if let Err(hard_link_error) = std::fs::hard_link(target, dest) {
        std::fs::copy(target, dest).map_err(|copy_error| {
            format!(
                "创建运行时链接 {} 失败（硬链接：{}；复制：{}）",
                dest.display(),
                hard_link_error,
                copy_error
            )
        })?;
    }
    Ok(())
}

/// 已安装运行时的 java.exe：组件目录本身或其两层子目录里找 bin\java.exe
fn runtime_java_exe(component_dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![component_dir.join("bin").join(JAVA_EXE)];
    if let Ok(rd) = std::fs::read_dir(component_dir) {
        for l1 in rd.flatten() {
            let p1 = l1.path();
            if !p1.is_dir() {
                continue;
            }
            candidates.push(p1.join("bin").join(JAVA_EXE));
            if let Ok(rd2) = std::fs::read_dir(&p1) {
                for l2 in rd2.flatten() {
                    let p2 = l2.path();
                    if p2.is_dir() {
                        candidates.push(p2.join("bin").join(JAVA_EXE));
                    }
                }
            }
        }
    }
    candidates.into_iter().find(|c| c.is_file())
}

/// 自动管理下的 Java 缺失：下载 Mojang 官方运行时并返回 java 可执行文件路径。
/// 进度经 event:progress（stage=java）上报；全程持全局锁防并发重复下载。
pub fn ensure_runtime(app: &AppHandle, need: i64, arch: &str) -> Result<PathBuf, String> {
    // 官方运行时按 平台+架构 分发：windows-x64 / linux(-arm64) / mac-os(-arm64)；
    // 无对应包的组合（如 windows-arm64）明确提示手动安装
    let platform = crate::platform::mojang_runtime_key().ok_or_else(|| {
        format!(
            "自动下载暂不支持 {} {} 的 Java {} 运行时，请手动安装",
            crate::platform::os(),
            arch,
            need
        )
    })?;
    #[cfg(target_os = "macos")]
    if platform == "mac-os-arm64" && need <= 8 {
        return Err(
            "macOS Apple Silicon 没有官方 Java 8 运行时；请安装 x64 Java 8 并启用 Rosetta，或使用支持 Apple Silicon 的游戏版本"
                .to_string(),
        );
    }
    let _guard = JAVA_INSTALL_LOCK.lock().unwrap();
    let component = runtime_component(need);
    let component_dir = runtimes_dir(app).join(component);

    // 已装过也必须重新探测，避免复用版本不足或架构不匹配的残留运行时。
    if let Some(exe) = runtime_java_exe(&component_dir) {
        let exe_text = exe.to_string_lossy();
        match probe(app, &exe_text) {
            Some(info) if runtime_info_matches(&info, need, arch) => return Ok(exe),
            Some(info) => emit_java_progress(
                app,
                0.0,
                &format!(
                    "现有 Java 运行时不匹配（需要 Java {} {}，实际 Java {} {}），准备重装",
                    need,
                    normalize_java_architecture(arch),
                    info["major"].as_i64().unwrap_or(0),
                    info["architecture"].as_str().unwrap_or("unknown")
                ),
            ),
            None => emit_java_progress(app, 0.0, "现有 Java 运行时无法校验版本，准备重装"),
        }
    }
    let _ = std::fs::remove_dir_all(&component_dir);
    let _ = std::fs::create_dir_all(runtimes_dir(app));

    let mirror = installer::mirror_pref(app).to_string();

    // 1. 平台索引 → 组件 manifest
    let fetch = |url: &str| -> Result<Value, String> {
        let text = crate::net::get_text(url, 20_000)?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    };
    let index = fetch(&installer::mirror_url(JAVA_RUNTIME_INDEX_URL, &mirror))
        .or_else(|_| fetch(JAVA_RUNTIME_INDEX_URL))?;
    let entries = index
        .get(platform)
        .and_then(|p| p.get(component))
        .and_then(|c| c.as_array())
        .ok_or_else(|| format!("官方运行时索引缺少 {} / {}", platform, component))?;
    let entry = runtime_manifest_entry(entries, need).ok_or_else(|| {
        format!(
            "官方运行时索引中 {} 没有可解析且 Java major >= {} 的候选版本",
            component, need
        )
    })?;
    let manifest_url = entry
        .get("manifest")
        .and_then(|m| m.get("url"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("官方运行时索引中 {} 没有 manifest", component))?;

    // 2. manifest：现代格式 {"files": {相对路径: {type: file|directory|link, downloads: {raw|lzma}}}}
    //    （链接只解析运行时内部目标，防目录穿越）
    let manifest =
        fetch(&installer::mirror_url(manifest_url, &mirror)).or_else(|_| fetch(manifest_url))?;
    let files = manifest
        .get("files")
        .and_then(|f| f.as_object())
        .ok_or_else(|| "运行时 manifest 格式无效".to_string())?;

    emit_java_progress(app, 0.0, &format!("准备下载 Java {} 运行时", need));
    let staging = runtimes_dir(app).join(format!("{}.installing", component));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;

    let result = (|| -> Result<PathBuf, String> {
        let mut items: Vec<installer::DownloadItem> = Vec::new();
        let mut executable_files: Vec<PathBuf> = Vec::new();
        let mut links: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (rel, node) in files {
            let Some(dest) = runtime_manifest_path(&staging, rel) else {
                continue;
            };
            match node.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                "directory" => {
                    std::fs::create_dir_all(&dest)
                        .map_err(|e| format!("创建运行时目录 {} 失败：{}", dest.display(), e))?;
                }
                "file" => {
                    // 用 raw 原样包（lzma 包需解压；piston-data 域名在 bmclapi 模式下自动改写）
                    let raw = node.get("downloads").and_then(|d| d.get("raw"));
                    let Some(url) = raw.and_then(|r| r.get("url")).and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if node
                        .get("executable")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        executable_files.push(dest.clone());
                    }
                    items.push(installer::DownloadItem {
                        label: rel.clone(),
                        url: url.to_string(),
                        dest,
                        sha1: raw
                            .and_then(|r| r.get("sha1"))
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                        size: raw.and_then(|r| r.get("size")).and_then(|v| v.as_u64()),
                        reuse_files: vec![],
                        reuse_dirs: vec![],
                    });
                }
                "link" => {
                    let Some(target) = node.get("target").and_then(|v| v.as_str()) else {
                        return Err(format!("运行时 manifest 链接 {} 缺少 target", rel));
                    };
                    let from = runtime_link_target(&staging, &dest, target)
                        .ok_or_else(|| format!("运行时 manifest 链接目标越界：{}", target))?;
                    links.push((dest, from));
                }
                _ => {}
            }
        }
        if items.is_empty() {
            return Err("运行时 manifest 里没有可下载文件".into());
        }

        let rec = tasks::register_task(&format!("下载 Java {} 运行时", need), "java");
        let app2 = app.clone();
        let progress =
            move |d: usize, t: usize, _speed: f64, detail: &installer::DownloadDetail| {
                let fraction = detail
                    .bytes_total
                    .filter(|bt| *bt > 0)
                    .map(|bt| detail.bytes_done as f64 / bt as f64)
                    .unwrap_or_else(|| d as f64 / t.max(1) as f64);
                emit_java_progress(
                    &app2,
                    fraction,
                    &format!("下载 Java {} 运行时 {}/{}", need, d, t.max(1)),
                );
            };
        let dl = installer::download_all(app, Some(&rec), items, &mirror, &progress);
        tasks::task_done(
            app,
            &rec.id,
            dl.is_ok(),
            dl.as_ref().err().map(|e| e.clone()),
            false,
            None,
        );
        dl?;

        // 链接必须等目标文件全部下载完成后再创建，且 executable 不限于 java 本身。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for path in &executable_files {
                let metadata = std::fs::metadata(path)
                    .map_err(|e| format!("读取运行时文件权限失败 {}：{}", path.display(), e))?;
                let mut permissions = metadata.permissions();
                permissions.set_mode(permissions.mode() | 0o111);
                std::fs::set_permissions(path, permissions).map_err(|e| {
                    format!("设置运行时文件可执行权限失败 {}：{}", path.display(), e)
                })?;
            }
        }
        for (dest, target) in links {
            create_runtime_link(&target, &dest)?;
        }

        // 3. 找 java 可执行文件 → 从 staging 就位
        let exe = runtime_java_exe(&staging)
            .ok_or_else(|| "运行时解压完成但未找到 java 可执行文件".to_string())?;
        std::fs::rename(&staging, &component_dir).map_err(|e| e.to_string())?;
        let final_exe = component_dir.join(exe.strip_prefix(&staging).unwrap_or(&exe));
        // unix 上下载的 java 没有执行位（zip 不保留权限），装完补 0755
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&final_exe, std::fs::Permissions::from_mode(0o755));
        }
        let final_exe_text = final_exe.to_string_lossy();
        let info = probe(app, &final_exe_text).ok_or_else(|| {
            format!(
                "运行时安装完成但无法解析 Java 版本：{}",
                final_exe.display()
            )
        })?;
        let actual_major = info["major"].as_i64().ok_or_else(|| {
            format!(
                "运行时安装完成但无法解析 Java major：{}",
                final_exe.display()
            )
        })?;
        if !runtime_info_matches(&info, need, arch) {
            let _ = std::fs::remove_dir_all(&component_dir);
            return Err(format!(
                "运行时校验失败：需要 Java {} {}，实际为 Java {} {}",
                need,
                normalize_java_architecture(arch),
                actual_major,
                info["architecture"].as_str().unwrap_or("unknown")
            ));
        }
        emit_java_progress(app, 1.0, &format!("Java {} 运行时就绪", need));
        Ok(final_exe)
    })();

    match result {
        Ok(p) => Ok(p),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging);
            Err(format!("自动下载 Java {} 失败：{}", need, e))
        }
    }
}

fn emit_java_progress(app: &AppHandle, fraction: f64, text: &str) {
    tasks::emit_progress(
        app,
        json!({ "stage": "java", "progress": fraction.clamp(0.0, 1.0), "text": text }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_major_parses_legacy_modern_and_invalid_versions() {
        assert_eq!(parse_java_major("1.8.x"), Some(8));
        assert_eq!(parse_java_major("1.8.0_202"), Some(8));
        assert_eq!(parse_java_major("17.x"), Some(17));
        assert_eq!(parse_java_major("21.x"), Some(21));
        assert_eq!(parse_java_major("21.0.2"), Some(21));
        assert_eq!(parse_java_major("8u202"), Some(8));
        assert_eq!(parse_java_major("not-a-version"), None);
        assert_eq!(parse_java_major("0"), None);
    }

    #[test]
    fn runtime_manifest_selection_filters_and_chooses_highest_compatible_major() {
        let entries = json!([
            { "version": { "name": "1.8.0_202" } },
            { "version": { "name": "17.0.10" } },
            { "version": { "name": "21.0.2" } },
            { "version": { "name": "invalid" } }
        ]);
        let entries = entries.as_array().unwrap();
        let selected = runtime_manifest_entry(entries, 17).unwrap();
        assert_eq!(selected["version"]["name"], "21.0.2");
        assert!(runtime_manifest_entry(entries, 22).is_none());
    }

    #[test]
    fn runtime_manifest_selection_accepts_legacy_java_8_name() {
        let entries = json!([
            { "version": { "name": "invalid" } },
            { "version": { "name": "1.8.x" } }
        ]);
        let selected = runtime_manifest_entry(entries.as_array().unwrap(), 8).unwrap();
        assert_eq!(selected["version"]["name"], "1.8.x");
    }

    #[test]
    fn runtime_links_resolve_relative_to_their_parent_without_escaping_root() {
        let root = Path::new("/runtime");
        let dest = root.join("legal/java");
        assert_eq!(
            runtime_link_target(root, &dest, "../java.base/bin/java"),
            Some(root.join("java.base/bin/java"))
        );
        assert_eq!(
            runtime_link_target(root, &dest, "../../../etc/passwd"),
            None
        );
        assert_eq!(runtime_link_target(root, &dest, "/etc/passwd"), None);
    }

    #[test]
    fn java_home_listing_parses_unquoted_path_with_spaces() {
        let expected = Path::new(
            "/Users/test/Library/Java/JavaVirtualMachines/My JDK 21.jdk/Contents/Home",
        );
        let line = "    21.0.2 (arm64) \"Eclipse Temurin\" - \"OpenJDK 21\" /Users/test/Library/Java/JavaVirtualMachines/My JDK 21.jdk/Contents/Home";
        let parsed = java_home_listing_path(line, |path| path == expected);
        assert_eq!(parsed.as_deref(), expected.to_str());
    }

    #[test]
    fn java_home_listing_parses_quoted_path_with_spaces() {
        let expected = Path::new("/Users/test/My JDKs/JDK 21.jdk/Contents/Home");
        let line = "    21.0.2 (arm64) \"Vendor\" - \"OpenJDK 21\" \"/Users/test/My JDKs/JDK 21.jdk/Contents/Home\"";
        let parsed = java_home_listing_path(line, |path| path == expected);
        assert_eq!(parsed.as_deref(), expected.to_str());
    }
}
