//! 服务器管理（对应原版 core/servers.ts 主线）：列表持久化 + SLP 状态探测 +
//! servers.dat 同步 + 启动准备。servers:list/add/remove/edit/favorite/ping/
//! bind/syncFromDat/prepareLaunch。

use crate::nbt::{self, NbtValue};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn servers_file(app: &tauri::AppHandle) -> PathBuf {
    crate::settings::user_data_dir(app).join("servers.json")
}

fn load(app: &tauri::AppHandle) -> Vec<Value> {
    std::fs::read(servers_file(app))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn save(app: &tauri::AppHandle, list: &[Value]) {
    let file = servers_file(app);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(list) {
        let _ = std::fs::write(file, bytes);
    }
}

/// 规范化地址：host:port（IPv6 host 带方括号），默认端口省略（对应 normalizeAddress）
fn normalize_address(address: &str) -> (String, String, Option<u16>) {
    let (host, port, explicit) = if address.starts_with('[') {
        match address.find(']') {
            Some(end) => {
                let host = address[1..end].to_string();
                let port = address[end + 1..]
                    .trim_start_matches(':')
                    .parse::<u16>()
                    .ok();
                (host, port, port.is_some())
            }
            None => (address.trim().to_string(), None, false),
        }
    } else if address.matches(':').count() == 1 {
        let (h, p) = address.split_once(':').unwrap();
        (h.to_string(), p.parse::<u16>().ok(), true)
    } else {
        (address.trim().to_string(), None, false)
    };
    let port = port.unwrap_or(25565);
    let normalized = if explicit && port != 25565 {
        if host.contains(':') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        }
    } else {
        host.clone()
    };
    (normalized, host, Some(port))
}

// ---------------- SLP 状态探测（pingServer 1:1） ----------------

fn write_var_int(out: &mut Vec<u8>, value: i32) {
    // 按 MC 协议把 i32 当 u32 编码(最多 5 字节)。旧实现对负数(如 handshake 的 protocol=-1)
    // 算术右移永远非 0 → 无限 push → 缓冲翻倍到 4GB → OOM 崩溃(实测)。
    let mut v = value as u32;
    loop {
        let mut byte = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
}

fn packet(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    write_var_int(&mut body, id);
    body.extend_from_slice(payload);
    let mut out = Vec::new();
    write_var_int(&mut out, body.len() as i32);
    out.extend_from_slice(&body);
    out
}

fn read_var_int(stream: &mut impl Read, cap: usize) -> Result<i32, String> {
    // i64 累加：旧实现 `<< (shift*7)` 在 shift=28 时于 i32 上环绕成负数，
    // 长度检查被绕过 → take(天文数字) → read_to_end 缓冲翻倍到 4GB → OOM 崩溃
    let mut len: i64 = 0;
    let mut byte = [0u8; 1];
    for shift in 0..5 {
        stream
            .read_exact(&mut byte)
            .map_err(|_| "连接中断".to_string())?;
        len |= ((byte[0] & 0x7f) as i64) << (shift * 7);
        if byte[0] & 0x80 == 0 {
            if len < 0 || len > cap as i64 {
                return Err("响应过大".into());
            }
            return Ok(len as i32);
        }
    }
    Err("响应格式无效".into())
}

/// MOTD 去 JSON 化（描述可为 string / 数组 / 组件树）
fn motd_text(desc: &Value) -> String {
    match desc {
        Value::String(s) => strip_codes(s),
        Value::Array(arr) => arr.iter().map(motd_text).collect::<Vec<_>>().join(""),
        Value::Object(o) => {
            // 必须 .get()：v["key"] 在对象缺 key 时会 panic（MOTD 组件树常没有 extra）
            let mut out = String::new();
            if let Some(t) = o.get("text").and_then(Value::as_str) {
                out.push_str(&strip_codes(t));
            }
            if let Some(extra) = o.get("extra").and_then(Value::as_array) {
                for e in extra {
                    out.push_str(&motd_text(e));
                }
            }
            out
        }
        _ => String::new(),
    }
}

fn strip_codes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// 地址是否显式写了端口（决定是否查询 SRV；与 normalize_address 的口径一致）
fn has_explicit_port(address: &str) -> bool {
    if let Some(rest) = address.strip_prefix('[') {
        return rest.find(']').map(|end| rest[end + 1..].starts_with(':')) == Some(true);
    }
    address.matches(':').count() == 1
}

/// _minecraft._tcp SRV 记录解析（原版 dns.resolveSrv：priority 最小、weight 最大者优先）。
/// Windows 走系统 DNS API；其它平台无现成同步 SRV 解析，降级为默认端口直连。
#[cfg(windows)]
fn resolve_srv(host: &str) -> Option<(String, u16)> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::NetworkManagement::Dns::{
        DnsFree, DnsFreeRecordList, DnsQuery_W, DNS_QUERY_STANDARD, DNS_RECORDW, DNS_TYPE_SRV,
    };
    let wide: Vec<u16> = format!("_minecraft._tcp.{host}\x00").encode_utf16().collect();
    let mut best: Option<(u16, u16, String, u16)> = None;
    unsafe {
        let mut results: *mut DNS_RECORDW = std::ptr::null_mut();
        // windows-sys 0.59 把结果参数误标为 DNS_RECORDA；DnsQuery_W 实际返回宽记录（布局
        // 兼容，指针宽度和 Srv 数据一致），这里按宽记录读名称
        let status = DnsQuery_W(
            wide.as_ptr(),
            DNS_TYPE_SRV,
            DNS_QUERY_STANDARD,
            std::ptr::null_mut(),
            &mut results as *mut *mut DNS_RECORDW as *mut *mut _,
            std::ptr::null_mut(),
        );
        if status != ERROR_SUCCESS || results.is_null() {
            return None;
        }
        let mut record = results;
        while !record.is_null() {
            let rec = &*record;
            if rec.wType == DNS_TYPE_SRV {
                let srv = rec.Data.Srv;
                let mut len = 0usize;
                while len < 256 && *srv.pNameTarget.wrapping_add(len) != 0 {
                    len += 1;
                }
                let name =
                    String::from_utf16_lossy(std::slice::from_raw_parts(srv.pNameTarget, len))
                        .trim_end_matches('.')
                        .to_string();
                if !name.is_empty() {
                    let key = (srv.wPriority, u16::MAX - srv.wWeight);
                    if best.as_ref().map_or(true, |b| key < (b.0, b.1)) {
                        best = Some((srv.wPriority, u16::MAX - srv.wWeight, name, srv.wPort));
                    }
                }
            }
            record = rec.pNext;
        }
        DnsFree(results as *const _, DnsFreeRecordList);
    }
    best.map(|(_, _, name, port)| (name, port))
}

#[cfg(not(windows))]
fn resolve_srv(host: &str) -> Option<(String, u16)> {
    let _ = host;
    None
}

/// servers:ping → ServerPingResult（永不 reject，离线返回固定文案，6s 超时）
pub fn ping_server(address: &str) -> Value {
    let offline = json!({
        "online": false, "players": "-",
        "motd": "无法连接（服务器离线或地址错误）", "version": "-", "latencyMs": 0,
        "favicon": ""
    });
    let (normalized, host, port) = normalize_address(address);
    let _ = normalized;
    let port = port.unwrap_or(25565);
    // Java 客户端对未显式写端口的域名会查询 _minecraft._tcp SRV；状态探测保持一致。
    // TCP 目标可由 SRV 改写，但握手仍保留玩家填写的原始主机与逻辑端口。
    let (mut connect_host, mut connect_port) = (host.clone(), port);
    if !has_explicit_port(address) && host.parse::<std::net::IpAddr>().is_err() {
        if let Some((srv_host, srv_port)) = resolve_srv(&host) {
            connect_host = srv_host;
            connect_port = srv_port;
        }
    }
    // 建连：整体 6s 超时（原版 sock.setTimeout(6000) 覆盖全流程）
    let connected = (format!("{connect_host}:{connect_port}"))
        .to_socket_addrs()
        .ok()
        .and_then(|addrs| {
            let fallback: Option<TcpStream> = None;
            for addr in addrs {
                match TcpStream::connect_timeout(&addr, Duration::from_secs(6)) {
                    Ok(stream) => return Some(stream),
                    Err(_) => continue,
                }
            }
            fallback
        });
    let Some(mut stream) = connected else {
        return offline;
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(6)));
    // 延迟只计协议往返：TCP 建连后发出 Status Request 起表，收到响应止。
    // DNS/SRV 解析与三次握手不计入，否则会混入数百毫秒伪延迟（对齐原版）。
    let start = Instant::now();
    // Handshake（next state=1）+ Status Request
    let mut hs = Vec::new();
    write_var_int(&mut hs, -1);
    let host_bytes = host.as_bytes();
    write_var_int(&mut hs, host_bytes.len() as i32);
    hs.extend_from_slice(host_bytes);
    hs.extend_from_slice(&port.to_be_bytes());
    write_var_int(&mut hs, 1);
    if stream.write_all(&packet(0x00, &hs)).is_err()
        || stream.write_all(&packet(0x00, &[])).is_err()
    {
        return offline;
    }
    // 响应：varint packetLen + packet(varint id=0 + varint jsonLen + json)
    // （旧移植版把包 id 读成 body 长度 → 0 字节缓冲 → JSON 必败 → 永远显示离线）
    if read_var_int(&mut stream, 1 << 22).is_err() {
        return offline;
    }
    if read_var_int(&mut stream, 8).is_err() {
        return offline;
    }
    let json_len = match read_var_int(&mut stream, 1 << 22) {
        Ok(len) => len as usize,
        Err(_) => return offline,
    };
    let mut buf = vec![0u8; json_len];
    if stream.read_exact(&mut buf).is_err() {
        return offline;
    }
    let rtt = std::cmp::max(1, start.elapsed().as_millis() as i64);
    let Ok(status) = serde_json::from_slice::<Value>(&buf) else {
        return offline;
    };
    let motd = motd_text(status.get("description").unwrap_or(&Value::Null));
    let motd = if motd.is_empty() {
        "这个服务器没有介绍".to_string()
    } else {
        motd
    };
    let player_of = |key: &str| {
        status
            .get("players")
            .and_then(|players| players.get(key))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    };
    json!({
        "online": true,
        "players": format!("{}/{}", player_of("online"), player_of("max")),
        "motd": motd,
        "version": status
            .get("version")
            .and_then(|version| version.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("未知"),
        // 服务器真实头像（SLP favicon，data:image/png;base64,...）
        "favicon": status.get("favicon").and_then(Value::as_str).unwrap_or(""),
        "latencyMs": rtt
    })
}

// ---------------- servers.dat 同步 ----------------

/// 一个候选 = (servers.dat 路径, 实例 id?, 实例 folder?)；
/// folder 根的 servers.dat → 共享（无实例归属）；versions/<id>/servers.dat → 归属该实例。
fn servers_dat_candidates(
    app: &tauri::AppHandle,
    version_id: Option<&str>,
    folder: Option<&str>,
) -> Vec<(PathBuf, Option<String>, Option<String>)> {
    let settings = crate::settings::get(app);
    let mut out = Vec::new();
    let folders: Vec<String> = match folder {
        Some(f) if !f.is_empty() => vec![f.to_string()],
        _ => settings["folders"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|f| f["path"].as_str().map(str::to_string))
            .collect(),
    };
    for folder_path in folders {
        let base = PathBuf::from(&folder_path);
        // 共享 servers.dat（folder 根）
        let shared = base.join("servers.dat");
        if shared.exists() {
            out.push((
                shared,
                version_id.map(str::to_string),
                Some(folder_path.clone()),
            ));
        }
        // 隔离实例的 servers.dat：全实例扫描（指定 version_id 时只看该实例）
        let versions = base.join("versions");
        let Ok(entries) = std::fs::read_dir(&versions) else {
            continue;
        };
        let mut ids: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().to_string_lossy().into_owned().into())
            .collect();
        if let Some(vid) = version_id {
            ids.retain(|id| id == vid);
        }
        for id in ids {
            let dat = versions.join(&id).join("servers.dat");
            if dat.exists() {
                out.push((dat, Some(id), Some(folder_path.clone())));
            }
        }
    }
    out
}

/// servers:syncFromDat → ServerSyncResult（读 .dat 合并 launcher 记录）
pub fn sync_from_dat(
    app: &tauri::AppHandle,
    version_id: Option<&str>,
    folder: Option<&str>,
) -> Value {
    let mut list = load(app);
    let mut added = 0i64;
    let mut updated = 0i64;
    let mut errors: Vec<String> = Vec::new();
    for (dat, dat_version, dat_folder) in servers_dat_candidates(app, version_id, folder) {
        let Ok(raw) = std::fs::read(&dat) else {
            continue;
        };
        let Ok(root) = nbt::parse_nbt(&raw) else {
            errors.push(format!("{}：servers.dat 无法解析", dat.display()));
            continue;
        };
        let Some(servers) = nbt::get(&root, "servers").and_then(|v| match v {
            NbtValue::List(l) => Some(&l.values),
            _ => None,
        }) else {
            continue;
        };
        for entry in servers {
            let Some(comp) = nbt::as_compound(entry) else {
                continue;
            };
            let name = nbt::get(comp, "name")
                .and_then(nbt::as_str)
                .unwrap_or("")
                .to_string();
            let ip = nbt::get(comp, "ip")
                .and_then(nbt::as_str)
                .unwrap_or("")
                .to_string();
            if ip.is_empty() {
                continue;
            }
            let (normalized, host, port) = normalize_address(&ip);
            if let Some(existing) = list
                .iter_mut()
                .find(|e| e["normalizedAddress"] == json!(normalized))
            {
                existing["lastSeenAt"] = json!(chrono::Utc::now().to_rfc3339());
                // 实例级 servers.dat 里的记录归属该实例（未绑定过才补，不覆盖手动绑定）
                if let (Some(vid), true) = (&dat_version, existing["versionId"].as_str().is_none())
                {
                    existing["versionId"] = json!(vid);
                    existing["folder"] = json!(dat_folder.clone().unwrap_or_default());
                }
                updated += 1;
            } else {
                let mut item = json!({
                    "id": crate::accounts::uuid_v4(),
                    "name": name,
                    "address": ip,
                    "normalizedAddress": normalized,
                    "host": host,
                    "port": port,
                    "source": "minecraft",
                    "lastSeenAt": chrono::Utc::now().to_rfc3339()
                });
                if let Some(vid) = &dat_version {
                    item["versionId"] = json!(vid);
                    item["folder"] = json!(dat_folder.clone().unwrap_or_default());
                }
                list.push(item);
                added += 1;
            }
        }
    }
    save(app, &list);
    let targets = crate::versions::list_installed(&crate::settings::get(app), false);
    json!({ "list": list, "targets": targets, "added": added, "updated": updated, "errors": errors })
}

/// servers:prepareLaunch → ServerLaunchPreparation
fn prepare_launch(
    app: &tauri::AppHandle,
    id: &str,
    version_id: Option<&str>,
    folder: Option<&str>,
) -> Result<Value, String> {
    let list = load(app);
    let entry = list
        .iter()
        .find(|e| e["id"].as_str() == Some(id))
        .ok_or("服务器条目不存在")?;
    let resolved_version = version_id
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .or_else(|| entry["versionId"].as_str().map(str::to_string))
        .unwrap_or_default();
    if resolved_version.is_empty() {
        return Err("请先在右侧选择要启动的实例".into());
    }
    Ok(json!({
        "serverId": id,
        "versionId": resolved_version,
        "folder": folder.unwrap_or(""),
        "address": entry["address"],
        "minecraftVersion": entry["minecraftVersion"],
        "loader": entry["loader"],
        "loaderVersion": entry["loaderVersion"],
        "directJoin": true
    }))
}

/// 统一入口
pub fn invoke(
    app: &tauri::AppHandle,
    channel: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    match channel {
        "servers:list" => Some(Ok(Value::Array(load(app)))),
        "servers:add" => Some((|| {
            let name = args.first().and_then(|v| v.as_str()).unwrap_or("").trim();
            let address = args.get(1).and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() || address.is_empty() {
                return Err("名称和地址不能为空".into());
            }
            let mut list = load(app);
            let (normalized, host, port) = normalize_address(address);
            list.push(json!({
                "id": crate::accounts::uuid_v4(),
                "name": name,
                "address": address,
                "normalizedAddress": normalized,
                "host": host,
                "port": port,
                "source": "launcher"
            }));
            save(app, &list);
            Ok(Value::Array(list))
        })()),
        "servers:remove" => Some((|| {
            let id = args.first().and_then(|v| v.as_str()).ok_or("缺少 id")?;
            let mut list = load(app);
            list.retain(|e| e["id"].as_str() != Some(id));
            save(app, &list);
            Ok(Value::Array(list))
        })()),
        "servers:edit" => Some((|| {
            let id = args.first().and_then(|v| v.as_str()).ok_or("缺少 id")?;
            let name = args.get(1).and_then(|v| v.as_str()).unwrap_or("").trim();
            let address = args.get(2).and_then(|v| v.as_str()).unwrap_or("").trim();
            let mut list = load(app);
            let Some(entry) = list.iter_mut().find(|e| e["id"].as_str() == Some(id)) else {
                return Err("服务器条目不存在".into());
            };
            if !name.is_empty() {
                entry["name"] = json!(name);
            }
            if !address.is_empty() {
                let (normalized, host, port) = normalize_address(address);
                entry["address"] = json!(address);
                entry["normalizedAddress"] = json!(normalized);
                entry["host"] = json!(host);
                entry["port"] = json!(port);
            }
            save(app, &list);
            Ok(Value::Array(list))
        })()),
        "servers:favorite" => Some((|| {
            let id = args.first().and_then(|v| v.as_str()).ok_or("缺少 id")?;
            let favorite = args.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
            let mut list = load(app);
            if let Some(entry) = list.iter_mut().find(|e| e["id"].as_str() == Some(id)) {
                entry["favorite"] = json!(favorite);
            }
            save(app, &list);
            Ok(Value::Array(list))
        })()),
        "servers:ping" => Some(Ok(ping_server(
            args.first().and_then(|v| v.as_str()).unwrap_or(""),
        ))),
        "servers:bind" => Some((|| {
            let id = args.first().and_then(|v| v.as_str()).ok_or("缺少 id")?;
            let version_id = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
            let folder = args.get(2).and_then(|v| v.as_str());
            let mut list = load(app);
            let Some(entry) = list.iter_mut().find(|e| e["id"].as_str() == Some(id)) else {
                return Err("服务器条目不存在".into());
            };
            if version_id.is_empty() {
                entry.as_object_mut().map(|o| {
                    o.remove("versionId");
                    o.remove("folder");
                });
            } else {
                entry["versionId"] = json!(version_id);
                entry["folder"] = json!(folder.unwrap_or(""));
            }
            save(app, &list);
            Ok(Value::Array(list))
        })()),
        "servers:syncFromDat" => Some(Ok(sync_from_dat(
            app,
            args.first().and_then(|v| v.as_str()),
            args.get(1).and_then(|v| v.as_str()),
        ))),
        "servers:prepareLaunch" => Some(prepare_launch(
            app,
            args.first().and_then(|v| v.as_str()).unwrap_or(""),
            args.get(1).and_then(|v| v.as_str()),
            args.get(2).and_then(|v| v.as_str()),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_port_detection_matches_normalize() {
        assert!(has_explicit_port("mc.example.com:25565"));
        assert!(has_explicit_port("[::1]:25565"));
        assert!(!has_explicit_port("mc.example.com"));
        assert!(!has_explicit_port("[::1]"));
        assert!(has_explicit_port("host:1")); // 单冒号即视为显式端口
    }

    #[test]
    fn slp_response_parses_status_motd_and_favicon() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut read_packet = |stream: &mut TcpStream| -> Option<(i32, Vec<u8>)> {
                let len = read_var_int(stream, 1 << 22).ok()?;
                let mut buf = vec![0u8; len as usize];
                stream.read_exact(&mut buf).ok()?;
                Some((buf[0] as i32, buf[1..].to_vec()))
            };
            let _handshake = read_packet(&mut stream);
            let (id, payload) = read_packet(&mut stream)?;
            assert_eq!((id, payload.len()), (0, 0));
            let json = r#"{"players":{"online":3,"max":50},"description":{"text":"Hello §aWorld"},"version":{"name":"26.2"},"favicon":"data:image/png;base64,AAAA"}"#;
            let mut body = Vec::new();
            write_var_int(&mut body, json.len() as i32);
            body.extend_from_slice(json.as_bytes());
            stream.write_all(&packet(0x00, &body)).unwrap();
            Some(())
        });
        let result = ping_server(&format!("127.0.0.1:{port}"));
        server.join().unwrap();
        assert_eq!(
            result["online"],
            json!(true),
            "SLP 响应必须能解析（回归：包 id 曾被当作 body 长度）"
        );
        assert_eq!(result["players"], json!("3/50"));
        assert_eq!(result["motd"], json!("Hello World"));
        assert_eq!(result["version"], json!("26.2"));
        assert_eq!(result["favicon"], json!("data:image/png;base64,AAAA"));
        assert!(result["latencyMs"].as_i64().unwrap() >= 1);
    }

    #[test]
    fn slp_garbage_json_returns_offline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut read_packet = |stream: &mut TcpStream| -> Option<Vec<u8>> {
                let len = read_var_int(stream, 1 << 22).ok()?;
                let mut buf = vec![0u8; len as usize];
                stream.read_exact(&mut buf).ok()?;
                Some(buf)
            };
            let _ = read_packet(&mut stream)?;
            let _ = read_packet(&mut stream)?;
            let body = b"not-json";
            let mut framed = Vec::new();
            write_var_int(&mut framed, (body.len() + 1) as i32);
            framed.push(0x00);
            framed.extend_from_slice(body);
            stream.write_all(&framed).unwrap();
            Some(())
        });
        let result = ping_server(&format!("127.0.0.1:{port}"));
        server.join().unwrap();
        assert_eq!(result["online"], json!(false));
    }

    #[test]
    fn unreachable_address_returns_offline() {
        let result = ping_server("127.0.0.1:1");
        assert_eq!(result["online"], json!(false));
    }
}
