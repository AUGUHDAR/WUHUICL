//! 杂项子系统集合（对应原版 core/ 的 keybindings / exitHistory / mascots /
//! plugins 文件级实现）。这些通道全部是 userData 下的 JSON 存取，语义 1:1。
//! 游戏内配置 UI 已于 2026-11-14 砍除：keys:setDefault/reset、gameOptions:get/set、
//! defaultPacks:* 通道随之删除；default_keys 读取与 sync_keys_to_game_dir 保留
//! （launch 启动链仍用）；gameoptions.rs 机制静默保留，功能重做时一并处理。

use serde_json::{json, Value};
use std::path::PathBuf;

// ---------------- 默认按键（keybindings.ts） ----------------

const BIND_RE_OK: fn(&str) -> bool =
    |v| v.starts_with("key.keyboard.") || v.starts_with("key.mouse.");

// 对应原版 shared/keybindings.ts 的 VANILLA_KEYBINDS（id 与 defaultBind 逐条照抄，顺序同原版）
const VANILLA_KEYBINDS: &[(&str, &str)] = &[
    ("key_key.forward", "key.keyboard.w"),
    ("key_key.back", "key.keyboard.s"),
    ("key_key.left", "key.keyboard.a"),
    ("key_key.right", "key.keyboard.d"),
    ("key_key.jump", "key.keyboard.space"),
    ("key_key.sneak", "key.keyboard.left.shift"),
    ("key_key.sprint", "key.keyboard.left.control"),
    ("key_key.attack", "key.mouse.left"),
    ("key_key.use", "key.mouse.right"),
    ("key_key.pickItem", "key.mouse.middle"),
    ("key_key.inventory", "key.keyboard.e"),
    ("key_key.drop", "key.keyboard.q"),
    ("key_key.swapOffhand", "key.keyboard.f"),
    ("key_key.hotbar.1", "key.keyboard.1"),
    ("key_key.hotbar.2", "key.keyboard.2"),
    ("key_key.hotbar.3", "key.keyboard.3"),
    ("key_key.hotbar.4", "key.keyboard.4"),
    ("key_key.hotbar.5", "key.keyboard.5"),
    ("key_key.hotbar.6", "key.keyboard.6"),
    ("key_key.hotbar.7", "key.keyboard.7"),
    ("key_key.hotbar.8", "key.keyboard.8"),
    ("key_key.hotbar.9", "key.keyboard.9"),
    ("key_key.togglePerspective", "key.keyboard.f5"),
    ("key_key.smoothCamera", "key.keyboard.unknown"),
    ("key_key.zoom", "key.keyboard.c"),
    ("key_key.chat", "key.keyboard.t"),
    ("key_key.command", "key.keyboard.slash"),
    ("key_key.socialInteractions", "key.keyboard.p"),
    ("key_key.advancements", "key.keyboard.l"),
    ("key_key.screenshot", "key.keyboard.f2"),
    ("key_key.fullscreen", "key.keyboard.f11"),
    ("key_key.narrator", "key.keyboard.b"),
    ("key_key.playerlist", "key.keyboard.tab"),
    ("key_key.saveToolbarActivator", "key.keyboard.unknown"),
    ("key_key.loadToolbarActivator", "key.keyboard.unknown"),
    ("key_key.spectatorOutlines", "key.keyboard.unknown"),
];

fn default_keys_file(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("default-keys.json")
}

fn read_stored_keys(app: &tauri::AppHandle) -> Value {
    std::fs::read(default_keys_file(app))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .unwrap_or(json!({}))
}

fn default_keys(app: &tauri::AppHandle) -> Value {
    let stored = read_stored_keys(app);
    let mut out = serde_json::Map::new();
    for (id, def) in VANILLA_KEYBINDS {
        let v = stored[*id]
            .as_str()
            .filter(|s| BIND_RE_OK(s))
            .unwrap_or(def);
        out.insert(id.to_string(), json!(v));
    }
    Value::Object(out)
}

/// 对应原版 keybindings.ts mergeKeysIntoOptions + syncKeysToGameDir：
/// 把默认键位写进实例 options.txt 的 key_* 项，其余行原样保留。返回是否有改动。
pub fn sync_keys_to_game_dir(app: &tauri::AppHandle, game_dir: &str) -> bool {
    let keys = default_keys(app);
    let file = std::path::Path::new(game_dir).join("options.txt");
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for line in before.split('\n') {
        let id = line.split(':').next().unwrap_or("");
        let value = keys[id].as_str().filter(|_| id.starts_with("key_"));
        match value {
            Some(v) if !seen.contains(id) => {
                seen.insert(id);
                out.push(format!("{id}:{v}"));
            }
            Some(_) => {} // 重复行直接丢弃（原版同语义）
            None => out.push(line.to_string()),
        }
    }
    for (id, def) in VANILLA_KEYBINDS {
        let current = keys[*id].as_str().unwrap_or(def);
        if !seen.contains(id) {
            out.push(format!("{id}:{current}"));
        }
    }
    let after = format!("{}\n", out.join("\n").trim_end_matches('\n'));
    if after == before {
        return false;
    }
    std::fs::write(&file, after).is_ok()
}

// ---------------- 默认游戏选项（defaultGameOptions.ts） ----------------


// ---------------- 退出历史（exitHistory.ts + exitJournal.ts） ----------------

fn exit_history_file(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("exit-history.json")
}

pub(crate) fn load_exit_history(app: &tauri::AppHandle) -> Vec<Value> {
    std::fs::read(exit_history_file(app))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn save_exit_history(app: &tauri::AppHandle, list: &[Value]) {
    let file = exit_history_file(app);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(list) {
        let _ = std::fs::write(file, bytes);
    }
}

// ---------------- 插件（plugins.ts：userData/plugins/<id>/） ----------------

fn plugins_root(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("plugins")
}

fn list_plugins(app: &tauri::AppHandle) -> Value {
    let root = plugins_root(app);
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for e in entries.flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let manifest_path = e.path().join("plugin.json");
            let Ok(raw) = std::fs::read(&manifest_path) else {
                continue;
            };
            let Ok(mut info) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            if let Some(obj) = info.as_object_mut() {
                obj.entry("id".to_string())
                    .or_insert_with(|| json!(e.file_name().to_string_lossy()));
                obj.insert("dir".to_string(), json!(e.path().to_string_lossy()));
            }
            out.push(info);
        }
    }
    Value::Array(out)
}

// ---------------- 通道分发 ----------------

pub fn invoke(
    app: &tauri::AppHandle,
    channel: &str,
    _args: &[Value],
) -> Option<Result<Value, String>> {
    match channel {

        // 退出历史
        "exitHistory:list" => Some(Ok(Value::Array(load_exit_history(app)))),
        "exitHistory:ack" => Some((|| {
            let mut list = load_exit_history(app);
            for item in list.iter_mut() {
                item["seen"] = json!(true);
            }
            save_exit_history(app, &list);
            Ok(Value::Array(list))
        })()),
        "exitHistory:clear" => Some((|| {
            save_exit_history(app, &[]);
            Ok(Value::Array(vec![]))
        })()),

        // 插件
        "plugins:list" => Some(Ok(list_plugins(app))),


        _ => None,
    }
}



/// EmptyWorkingSet 作用于启动器自身（最小化自整理用，伪句柄无需 OpenProcess）。非 Windows 恒 false。
#[cfg(windows)]
pub fn empty_self_working_set() -> bool {
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe { EmptyWorkingSet(GetCurrentProcess()) }.is_ok()
}

#[cfg(not(windows))]
pub fn empty_self_working_set() -> bool {
    false
}

// ---------------- 内存整理（对应原版 core/memoryOrganizer.ts） ----------------
// 用 PSAPI 的 EmptyWorkingSet 把各进程的工作集换出，回收待机内存；
// 跳过正在运行的游戏（换出会让游戏掉帧）与系统关键进程（dwm/csrss/lsass/…）。

#[cfg(windows)]
mod mem_organize {
    use serde_json::{json, Value};
    use std::collections::BTreeMap;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::ProcessStatus::{EmptyWorkingSet, EnumProcesses};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    /// 系统目录（用于跳过 Windows 自身的进程）
    fn windows_dir() -> String {
        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string())
    }

    /// 对应 shouldSkipMemoryProcess：pid≤4、运行中游戏、系统关键进程、Windows 目录下的进程
    fn should_skip(pid: u32, executable: &str, protected: &[u32]) -> bool {
        let path = executable.replace('\\', "/").to_lowercase();
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        if pid <= 4 || protected.contains(&pid) || name.is_empty() {
            return true;
        }
        let critical = regex::Regex::new(
            r"^(javaw?|minecraft.*|dwm|csrss|lsass|smss|wininit|winlogon|services)\.exe$",
        )
        .map(|re| re.is_match(&name))
        .unwrap_or(false);
        if critical {
            return true;
        }
        let system = windows_dir().replace('\\', "/").to_lowercase();
        let system = system.trim_end_matches('/').to_string();
        !system.is_empty() && path.starts_with(&format!("{system}/"))
    }

    /// 取进程可执行文件全路径（失败返回 None）
    fn process_image(handle: HANDLE) -> Option<String> {
        let mut buf = vec![0u16; 32768];
        let mut size = buf.len() as u32;
        unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_FORMAT(0),
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .ok()?;
        }
        buf.truncate(size as usize);
        Some(String::from_utf16_lossy(&buf))
    }

    pub fn run() -> Result<Value, String> {
        let started = std::time::Instant::now();
        let before = crate::sysinfo::available_memory_mb();
        let mut processed = 0u64;
        let mut skipped = 0u64;
        let mut failures: BTreeMap<String, u64> = BTreeMap::new();
        let protected = crate::launch::running_game_pids();

        // EnumProcesses：进程清单可能变大，循环扩容直到装得下
        let mut buf = vec![0u32; 1024];
        let mut needed = 0u32;
        loop {
            unsafe {
                EnumProcesses(
                    buf.as_mut_ptr(),
                    (buf.len() * std::mem::size_of::<u32>()) as u32,
                    &mut needed,
                )
                .map_err(|e| format!("无法枚举进程：{e}"))?;
            }
            if (needed as usize) < buf.len() * std::mem::size_of::<u32>() {
                break;
            }
            if buf.len() >= 262_144 {
                return Err("进程清单超过上限".into());
            }
            buf.resize(buf.len() * 2, 0);
        }
        let count = needed as usize / std::mem::size_of::<u32>();

        for (i, pid) in buf[..count].iter().copied().enumerate() {
            if i % 8 == 0 {
                std::thread::yield_now();
            }
            if pid == 0 || pid <= 4 || protected.contains(&pid) {
                skipped += 1;
                continue;
            }
            // PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA，不提权
            let handle = match unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                    false,
                    pid,
                )
            } {
                Ok(h) => h,
                Err(_) => {
                    skipped += 1;
                    *failures
                        .entry("打开进程失败（权限不足）".to_string())
                        .or_insert(0) += 1;
                    continue;
                }
            };
            let Some(path) = process_image(handle) else {
                skipped += 1;
                *failures.entry("无法识别进程".to_string()).or_insert(0) += 1;
                unsafe {
                    let _ = CloseHandle(handle);
                }
                continue;
            };
            if should_skip(pid, &path, &protected) {
                skipped += 1;
                unsafe {
                    let _ = CloseHandle(handle);
                }
                continue;
            }
            let ok = unsafe { EmptyWorkingSet(handle) }.is_ok();
            unsafe {
                let _ = CloseHandle(handle);
            }
            if ok {
                processed += 1;
            } else {
                skipped += 1;
                *failures.entry("整理失败".to_string()).or_insert(0) += 1;
            }
        }

        // 换出后等一小段再测可用内存，否则读到的还是换出前的值
        std::thread::sleep(std::time::Duration::from_millis(300));
        let after = crate::sysinfo::available_memory_mb();
        Ok(json!({
            "applicable": true,
            "beforeMB": before,
            "afterMB": after,
            "processed": processed,
            "skipped": skipped,
            "failures": failures,
            "elapsedMs": started.elapsed().as_millis() as u64
        }))
    }
}

#[cfg(not(windows))]
mod mem_organize {
    use serde_json::{json, Value};
    pub fn run() -> Result<Value, String> {
        Ok(json!({
            "applicable": false,
            "beforeMB": 0, "afterMB": 0,
            "processed": 0, "skipped": 0,
            "failures": {}, "elapsedMs": 0
        }))
    }
}


/// 供启动流程调用（「启动前整理内存」开关）：对应原版 launch.ts 里的 organizeMemory()
pub fn run_memory_organize() -> Result<Value, String> {
    mem_organize::run()
}
