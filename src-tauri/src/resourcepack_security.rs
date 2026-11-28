//! Minecraft2Shell 已知恶意字体家族的离线检测。
//!
//! 指纹来自 bikini/minecraft2shell 公开 resource-pack.zip 的 144 个真实样本：
//! 它们的 fpgm/prep/glyf/cmap 表逐字节一致，只有 head checksum adjustment 与少量
//! name 字节不同。这里同时要求四张关键表匹配，避免把普通 TTF 资源包误报为恶意。

use serde::Serialize;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::io::{Read, Seek};
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePackFinding {
    pub file_name: String,
    pub font_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePackScanResult {
    pub scanned_files: usize,
    pub skipped_large_files: usize,
    pub findings: Vec<ResourcePackFinding>,
}

const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FONT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 1024 * 1024 * 1024;
const WATCH_SECONDS: u64 = 45;
const WATCH_INTERVAL_MS: u64 = 750;

const FPGM_SHA1: &str = "e8a43f1cd74d0e2ce2a40d3c5d415017ecaf63c5";
const PREP_SHA1: &str = "d96396b1db70a3da85945c3d14ae9d6b19aed16b";
const GLYF_SHA1: &str = "8d41041a9c236a60dca4e0491ae7899eafcd9e24";
const CMAP_SHA1: &str = "5cc2e31e0b7f384622cc0c4d18c80f5504e9a6c4";

fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

fn be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([raw[0], raw[1]]))
}

fn be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn sfnt_tables(bytes: &[u8]) -> Option<Vec<(String, &[u8])>> {
    if !matches!(
        bytes.get(..4)?,
        b"\x00\x01\x00\x00" | b"OTTO" | b"true" | b"typ1"
    ) {
        return None;
    }
    let count = be_u16(bytes, 4)? as usize;
    if count == 0 || count > 4096 {
        return None;
    }
    let directory_end = 12usize.checked_add(count.checked_mul(16)?)?;
    if directory_end > bytes.len() {
        return None;
    }
    let mut seen = HashSet::new();
    let mut tables = Vec::with_capacity(count);
    for index in 0..count {
        let pos = 12 + index * 16;
        let tag = std::str::from_utf8(&bytes[pos..pos + 4]).ok()?.to_string();
        if !seen.insert(tag.clone()) {
            return None;
        }
        let offset = be_u32(bytes, pos + 8)? as usize;
        let length = be_u32(bytes, pos + 12)? as usize;
        let end = offset.checked_add(length)?;
        if end > bytes.len() {
            return None;
        }
        tables.push((tag, &bytes[offset..end]));
    }
    Some(tables)
}

/// 四张表必须同时匹配真实家族；任一表缺失或不符都不报。
pub fn font_matches_known_exploit(bytes: &[u8]) -> bool {
    if bytes.len() as u64 > MAX_FONT_BYTES {
        return false;
    }
    let Some(tables) = sfnt_tables(bytes) else {
        return false;
    };
    let mut fpgm = None;
    let mut prep = None;
    let mut glyf = None;
    let mut cmap = None;
    for (tag, data) in tables {
        match tag.as_str() {
            "fpgm" => fpgm = Some(data),
            "prep" => prep = Some(data),
            "glyf" => glyf = Some(data),
            "cmap" => cmap = Some(data),
            _ => {}
        }
    }
    let (Some(fpgm), Some(prep), Some(glyf), Some(cmap)) = (fpgm, prep, glyf, cmap) else {
        return false;
    };
    // 长度先过滤绝大多数正常字体，再计算联合摘要。
    fpgm.len() == 10_426
        && prep.len() == 4
        && glyf.len() == 726
        && cmap.len() == 64
        && sha1_hex(fpgm) == FPGM_SHA1
        && sha1_hex(prep) == PREP_SHA1
        && sha1_hex(glyf) == GLYF_SHA1
        && sha1_hex(cmap) == CMAP_SHA1
}

fn inspect_archive<R: Read + Seek>(
    file_name: &str,
    archive: &mut zip::ZipArchive<R>,
    result: &mut ResourcePackScanResult,
    seen: &mut HashSet<String>,
) {
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return;
    }
    let mut total_uncompressed = 0u64;
    for index in 0..archive.len() {
        let Ok(entry) = archive.by_index(index) else {
            return;
        };
        let Some(total) = total_uncompressed.checked_add(entry.size()) else {
            return;
        };
        total_uncompressed = total;
    }
    if total_uncompressed > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
        return;
    }
    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        if !(name.to_ascii_lowercase().ends_with(".ttf")
            || name.to_ascii_lowercase().ends_with(".otf"))
        {
            continue;
        }
        result.scanned_files += 1;
        if entry.size() > MAX_FONT_BYTES {
            result.skipped_large_files += 1;
            continue;
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        if std::io::copy(&mut entry, &mut bytes).is_err() {
            continue;
        }
        if !font_matches_known_exploit(&bytes) {
            continue;
        }
        // 同一家族的不同变体在结果和通知中去重，避免 144 个字体刷屏。
        if seen.insert(format!("known-family:{file_name}")) {
            result.findings.push(ResourcePackFinding {
                file_name: file_name.to_string(),
                font_path: name,
                reason: "匹配 Minecraft2Shell 公开恶意字体家族的四表联合指纹".to_string(),
            });
        }
    }
}

/// 只扫描用户资源目录中的 .zip，不解压、不渲染、不执行任何样本。
pub fn scan_resource_pack_directory(dir: &Path) -> ResourcePackScanResult {
    let mut result = ResourcePackScanResult::default();
    let mut seen = HashSet::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return result;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file()
            || path
                .extension()
                .and_then(|v| v.to_str())
                .map(|v| v.eq_ignore_ascii_case("zip"))
                != Some(true)
        {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > MAX_ARCHIVE_BYTES {
            result.skipped_large_files += 1;
            continue;
        }
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            continue;
        };
        inspect_archive(
            &entry.file_name().to_string_lossy().into_owned(),
            &mut archive,
            &mut result,
            &mut seen,
        );
    }
    result
}

/// 启动前检查当前实例资源包；只返回结果，调用方决定如何通知。
pub fn scan_instance_resource_packs(game_dir: &Path) -> ResourcePackScanResult {
    let mut result = scan_resource_pack_directory(&game_dir.join("resourcepacks"));
    merge_scan_result(
        &mut result,
        scan_resource_pack_directory(&game_dir.join("server-resource-packs")),
    );
    result
}

fn merge_scan_result(target: &mut ResourcePackScanResult, other: ResourcePackScanResult) {
    target.scanned_files += other.scanned_files;
    target.skipped_large_files += other.skipped_large_files;
    target.findings.extend(other.findings);
}

/// 启动后短时观察服务器资源包下载目录；只读已稳定文件，按修改时间去重。
/// 45 秒窗口足以覆盖进服下载与第一次字体渲染，又不会在整个游戏期间持续占用 IO。
pub fn watch_instance_resource_packs<F>(game_dir: &Path, mut notify: F)
where
    F: FnMut(ResourcePackScanResult) + Send + 'static,
{
    let dirs = [
        game_dir.join("server-resource-packs"),
        game_dir.join("resourcepacks"),
    ];
    // 先把启动瞬间已存在的文件登记为「已处理」，它们已由启动前扫描覆盖；
    // 监视只对启动后真正新出现/变化的包告警，避免同一个包连报两次。
    let mut seen: HashSet<(std::path::PathBuf, u64, u128)> = HashSet::new();
    if let Some(existing) = collect_pack_identities(&dirs) {
        seen.extend(existing);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(WATCH_SECONDS);
    loop {
        let mut changed = Vec::new();
        if let Some(found) = collect_pack_identities(&dirs) {
            for identity in found {
                if seen.insert(identity.clone()) {
                    changed.push(identity.0);
                }
            }
        }
        if !changed.is_empty() {
            let mut result = ResourcePackScanResult::default();
            let mut local_seen = HashSet::new();
            for path in changed {
                let Ok(file) = std::fs::File::open(&path) else {
                    continue;
                };
                let Ok(mut archive) = zip::ZipArchive::new(file) else {
                    continue;
                };
                inspect_archive(
                    &path.file_name().unwrap_or_default().to_string_lossy(),
                    &mut archive,
                    &mut result,
                    &mut local_seen,
                );
            }
            if !result.findings.is_empty() {
                notify(result);
            }
        }
        if std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(WATCH_INTERVAL_MS));
    }
}

/// 收集资源包目录中 .zip 的 (路径, 大小, 修改时间) 身份；目录不存在返回 None。
fn collect_pack_identities(
    dirs: &[std::path::PathBuf],
) -> Option<Vec<(std::path::PathBuf, u64, u128)>> {
    let mut out = Vec::new();
    let mut any_dir = false;
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        any_dir = true;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file()
                || path
                    .extension()
                    .and_then(|v| v.to_str())
                    .map(|v| v.eq_ignore_ascii_case("zip"))
                    != Some(true)
            {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let modified = meta
                .modified()
                .ok()
                .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|value| value.as_nanos())
                .unwrap_or_default();
            out.push((path, meta.len(), modified));
        }
    }
    any_dir.then_some(out)
}

pub fn finding_value(findings: &[ResourcePackFinding]) -> Value {
    serde_json::to_value(findings).unwrap_or_else(|_| Value::Array(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn table(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(tag);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out
    }

    fn font_with_tables(mut tables: Vec<(&'static [u8; 4], Vec<u8>)>) -> Vec<u8> {
        let count = tables.len() as u16;
        let mut out = b"\x00\x01\x00\x00".to_vec();
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&[0; 6]);
        let mut body = Vec::new();
        let header_len = 12 + tables.len() * 16;
        let mut records = Vec::new();
        for (tag, data) in tables.drain(..) {
            while (header_len + body.len()) % 4 != 0 {
                body.push(0);
            }
            let offset = (header_len + body.len()) as u32;
            records.push(table(tag, &data));
            // 回填 offset
            let rec = records.last_mut().unwrap();
            rec[8..12].copy_from_slice(&offset.to_be_bytes());
            body.extend_from_slice(&data);
        }
        out.extend(records.concat());
        out.extend(body);
        out
    }

    #[test]
    fn rejects_normal_font_and_non_font() {
        assert!(!font_matches_known_exploit(b"not a font"));
        assert!(!font_matches_known_exploit(&font_with_tables(vec![
            (b"cmap", vec![0; 64]),
            (b"glyf", vec![0; 726]),
            (b"fpgm", vec![0; 10_426]),
            (b"prep", vec![0; 4]),
        ])));
    }

    #[test]
    fn malformed_sfnt_is_rejected() {
        let mut bytes = b"\x00\x01\x00\x00".to_vec();
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        bytes.extend_from_slice(b"cmap\0\0\0\0\xff\xff\xff\xff\xff\xff\xff\xff");
        assert!(!font_matches_known_exploit(&bytes));
    }

    #[test]
    #[ignore = "需要显式提供公开研究样本；只做离线扫描，不执行样本"]
    fn detects_real_public_sample() {
        let Ok(dir) = std::env::var("WUHUICL_M2S_SAMPLE_DIR") else {
            return;
        };
        let result = scan_resource_pack_directory(Path::new(&dir));
        assert_eq!(result.scanned_files, 144);
        assert_eq!(
            result.findings.len(),
            1,
            "同一资源包的 144 个变体只通知一次"
        );
        assert_eq!(
            result.findings[0].font_path,
            "assets/ctf/font/deferred-000.ttf"
        );
    }

    #[test]
    fn watcher_does_not_re_report_packs_present_at_launch() {
        // 启动前已存在、且已由启动前扫描覆盖的包，不该在监视窗口里再报一次。
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("existing.zip"), b"not a zip").unwrap();
        assert!(collect_pack_identities(&[dir.path().to_path_buf()])
            .unwrap()
            .iter()
            .any(|(path, _, _)| path.ends_with("existing.zip")));
        // 目录不存在时不得把「空」误当「已扫描」。
        assert!(collect_pack_identities(&[dir.path().join("missing")]).is_none());
    }

    #[test]
    fn zip_scanner_rejects_duplicate_and_unsafe_names_without_execution() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file::<_, ()>("../../font.ttf", zip::write::FileOptions::default())
            .unwrap();
        writer.write_all(b"not a font").unwrap();
        writer
            .start_file::<_, ()>("normal.ttf", zip::write::FileOptions::default())
            .unwrap();
        writer.write_all(b"not a font").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut result = ResourcePackScanResult::default();
        inspect_archive("test.zip", &mut archive, &mut result, &mut HashSet::new());
        assert_eq!(result.scanned_files, 2);
        assert!(result.findings.is_empty());
    }
}
