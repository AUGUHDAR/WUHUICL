//! 整合包导出（5 种格式）。
//!
//! 这是「分享闭环」的另一半：能把本机实例打包成别人启动器可导入的格式。
//!
//! ## 支持的格式
//!
//! | format | 产出 | 谁能导入 |
//! |---|---|---|
//! | `mrpack`    | `modrinth.index.json` + `overrides/` | Modrinth 官方、PCL、HMCL、Prism、FCL |
//! | `curseforge`| `manifest.json` + `overrides/` | CurseForge App、PCL、HMCL、Prism、FCL |
//! | `multimc`   | `mmc-pack.json` + `instance.cfg` + `.minecraft/` | Prism / MultiMC / HMCL |
//! | `mcbbs`     | `mcbbs.packmeta` + `manifest.json` + `overrides/` | HMCL / PCL / FCL |
//! | `local`     | mrpack 但 `files[]` 为空，全部塞 overrides | 任何启动器，零联网 |
//!
//! ## 关键设计
//!
//! - **能被社区识别的 mod 走清单**（记下载地址 + 哈希），目标启动器自己重下；
//! - **识别不出的 mod 必须落进 overrides**，否则对方导入后少文件、起不来；
//! - `local` 格式就是 PCL 的「打包资源文件，以避免在导入时下载」
//!   （`PageInstanceExport.xaml.vb:287` 的 `DontCheckHostedAssets`）：全部原样打包，
//!   `files[]` 留空。给别人时最稳，代价是包大。
//!
//! 与导入侧的对称性：每种导出的产物都能被 `modpacks::parse_pack` 原样读回（见 tests）。

use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::tasks::TaskRecord;

/// 一个文件的导出归宿
#[derive(Debug, Clone)]
pub struct ExportFile {
    /// 相对游戏目录的路径（`mods/xxx.jar`），写进清单与 overrides
    pub rel: String,
    pub abs: PathBuf,
    pub size: u64,
    pub sha1: String,
    pub sha512: String,
    /// 已知的下载地址（识别不出时为空 → 进 overrides）
    pub urls: Vec<String>,
}

/// 导出前的扫描结果
#[derive(Debug)]
pub struct ExportScan {
    pub mc_version: String,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    /// 进清单的文件（社区可识别）
    pub listed: Vec<ExportFile>,
    /// 进 overrides 的文件（识别不出 / 非 mods 内容）
    pub overridden: Vec<ExportFile>,
}

// ---------------- 导出范围规则（PCL ExportOption 规则的简化版） ----------------

/// 一类可勾选的导出内容。PCL 用的是 VB `Like` + `!` 前缀排除 + 后者覆盖前者
/// （`PageInstanceExport.xaml.vb:505-516`）；这里收敛成"正/负 glob 列表"，语义一致：
/// **按顺序匹配，后写的覆盖先写的**。
pub struct ExportCategory {
    /// 稳定 id（前端与 IPC 共用）
    pub id: &'static str,
    /// 界面显示名
    pub label: &'static str,
    /// 默认是否勾选
    pub default_on: bool,
    /// 正向 glob（命中即纳入）
    pub include: &'static [&'static str],
    /// 排除 glob（在 include 之后应用，可覆盖前面的命中）
    pub exclude: &'static [&'static str],
}

/// 全部可勾选项。顺序即界面顺序（高频在前）。
pub const EXPORT_CATEGORIES: &[ExportCategory] = &[
    ExportCategory {
        id: "mods",
        label: "模组",
        default_on: true,
        include: &["mods/**", "coremods/**", "lib/**"],
        // 已禁用 / 旧版本备份不进包：对方不需要「被我禁用的」这层信息
        exclude: &["mods/**.disabled", "mods/**.old", "mods/.connector/**"],
    },
    ExportCategory {
        id: "config",
        label: "模组设置",
        default_on: true,
        include: &["config/**", "defaultconfigs/**"],
        // 存档绑定的 JEI 世界数据属于个人数据
        exclude: &["config/jei/world/**", "config/worldedit/**", "config/spark/**"],
    },
    ExportCategory {
        id: "scripts",
        label: "脚本与数据包",
        default_on: true,
        include: &["scripts/**", "kubejs/**", "openloader/**", "datapacks/**", "global_packs/**"],
        exclude: &["kubejs/probe/**", "kubejs/exported/**", "kubejs/jsconfig.json", "kubejs/README.txt"],
    },
    // 原来这两个目录完全没进包，导出后对方缺全部资源包/光影
    ExportCategory {
        id: "resourcepacks",
        label: "资源包",
        default_on: true,
        include: &["resourcepacks/**", "texturepacks/**"],
        exclude: &[],
    },
    ExportCategory {
        id: "shaderpacks",
        label: "光影包",
        default_on: true,
        include: &["shaderpacks/**"],
        exclude: &[],
    },
    ExportCategory {
        id: "options",
        label: "游戏设置",
        default_on: true,
        include: &["options.txt", "optionsof.txt", "optionsshaders.txt", "servers.dat"],
        exclude: &[],
    },
    // 玩家个人数据：默认不导出（存档/截图/地图/统计是「他玩过的痕迹」）
    ExportCategory {
        id: "saves",
        label: "单人存档",
        default_on: false,
        include: &["saves/**"],
        exclude: &[],
    },
    ExportCategory {
        id: "screenshots",
        label: "截图",
        default_on: false,
        include: &["screenshots/**"],
        exclude: &[],
    },
    ExportCategory {
        id: "mapdata",
        label: "地图数据",
        default_on: false,
        include: &["journeymap/**", "xaero/**", "XaeroWaypoints/**", "XaeroWorldMap/**"],
        exclude: &[],
    },
    ExportCategory {
        id: "replay",
        label: "录像与投影",
        default_on: false,
        include: &["replay_recordings/**", "replay_videos/**", "schematics/**"],
        exclude: &[],
    },
];

/// 始终排除（日志、崩溃残留、锁文件——PCL 也固定排除这些）
const ALWAYS_EXCLUDE: &[&str] = &[
    "*.log",
    "*.log.gz",
    "logs/**",
    "crash-reports/**",
    "*.dat_old",
    "*.BakaCoreInfo",
    "hmclversion.cfg",
    "log4j2.xml",
    ".wuhuicl-pack.json",
];

/// 极简 glob：`**` 跨目录，`*` 不跨 `/`，`?` 单字符。大小写不敏感。
/// 只覆盖规则表里用到的形态，不做完整 glob 语义（避免引入依赖）。
fn glob_match(pattern: &str, path: &str) -> bool {
    fn inner(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (None, _) => false,
            (Some(b'*'), _) => {
                // `**`：跨目录的任意串
                if p.get(1) == Some(&b'*') {
                    let rest = if p.get(2) == Some(&b'/') { &p[3..] } else { &p[2..] };
                    // **/ 可以匹配零层
                    if inner(rest, s) {
                        return true;
                    }
                    for i in 0..=s.len() {
                        if inner(rest, &s[i..]) {
                            return true;
                        }
                    }
                    false
                } else {
                    // `*`：不跨 `/`
                    for i in 0..=s.len() {
                        if inner(&p[1..], &s[i..]) {
                            return true;
                        }
                        if s.get(i) == Some(&b'/') {
                            break;
                        }
                    }
                    false
                }
            }
            (Some(b'?'), Some(c)) if *c != b'/' => inner(&p[1..], &s[1..]),
            (Some(pc), Some(sc)) => {
                if pc.eq_ignore_ascii_case(sc) {
                    inner(&p[1..], &s[1..])
                } else {
                    false
                }
            }
            (Some(_), None) => false,
        }
    }
    inner(pattern.as_bytes(), path.as_bytes())
}

/// 某相对路径是否应进包。`enabled` 是用户勾选的分类 id 集合。
pub fn should_export(rel: &str, enabled: &HashSet<String>) -> bool {
    let path = rel.replace('\\', "/");
    if ALWAYS_EXCLUDE.iter().any(|p| glob_match(p, &path)) {
        return false;
    }
    // 按分类顺序累积命中，后写覆盖前写（与 PCL 的 "later wins" 一致）
    let mut keep = false;
    for cat in EXPORT_CATEGORIES {
        let hit = cat.include.iter().any(|p| glob_match(p, &path));
        if hit {
            keep = enabled.contains(cat.id);
        }
        // 排除规则只在"本分类已命中"时生效，避免误伤其他分类
        if keep && cat.exclude.iter().any(|p| glob_match(p, &path)) {
            keep = false;
        }
    }
    keep
}

/// 默认勾选的分类 id 集合
pub fn default_categories() -> HashSet<String> {
    EXPORT_CATEGORIES
        .iter()
        .filter(|c| c.default_on)
        .map(|c| c.id.to_string())
        .collect()
}

fn sha512_hex(path: &Path) -> Result<String, String> {
    use sha2::Digest;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = sha2::Sha512::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// 扫一个实例，算出导出计划。
///
/// `identity_of(sha1) -> Option<urls>` 用来查「这个文件是不是能下回来的社区资源」；
/// 返回 None 就进 overrides。这样把「识别能力」留给调用方（复用 mods/community 的缓存），
/// 本模块只负责格式组装。
pub fn plan_export<F>(
    game_dir: &Path,
    mc_version: &str,
    loader: Option<&str>,
    loader_version: Option<&str>,
    categories: &HashSet<String>,
    mut identity_of: F,
) -> Result<ExportScan, String>
where
    F: FnMut(&str) -> Option<Vec<String>>,
{
    let mut listed: Vec<ExportFile> = Vec::new();
    let mut overridden: Vec<ExportFile> = Vec::new();

    // 递归收集符合规则的普通文件（不跟随符号链接，避免把外部目录拉进包）
    fn collect(
        root: &Path,
        cur: &Path,
        prefix: &str,
        categories: &HashSet<String>,
        out: &mut Vec<(String, PathBuf, u64)>,
    ) {
        let Ok(rd) = std::fs::read_dir(cur) else { return };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_string();
            let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            if ft.is_dir() {
                collect(root, &e.path(), &rel, categories, out);
            } else if ft.is_file() && should_export(&rel, categories) {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.push((rel, e.path(), size));
            }
            let _ = root;
        }
    }
    let mut files: Vec<(String, PathBuf, u64)> = Vec::new();
    collect(game_dir, game_dir, "", categories, &mut files);

    for (rel, abs, size) in files {
        // 只有 mods 类才去查社区身份；配置/资源包一律直接进 overrides
        let is_mod = rel.starts_with("mods/") || rel.starts_with("coremods/") || rel.starts_with("lib/");
        let (sha1, sha512, urls) = if is_mod {
            let sha1 = crate::installer::sha1_file_hex(&abs)?;
            let sha512 = sha512_hex(&abs)?;
            let urls = identity_of(&sha1).unwrap_or_default();
            (sha1, sha512, urls)
        } else {
            (String::new(), String::new(), Vec::new())
        };
        let file = ExportFile { rel, abs, size, sha1, sha512, urls };
        if !file.urls.is_empty() {
            listed.push(file);
        } else {
            overridden.push(file);
        }
    }
    Ok(ExportScan {
        mc_version: mc_version.to_string(),
        loader: loader.map(str::to_string),
        loader_version: loader_version.map(str::to_string),
        listed,
        overridden,
    })
}

// ---------------- ZIP 写入公共部分 ----------------

/// 写 zip 的公共上下文：记录已建目录、累计写入数、取消检查
struct ZipWriter2<'a> {
    zip: zip::ZipWriter<std::fs::File>,
    opts: zip::write::SimpleFileOptions,
    seen_dirs: HashSet<String>,
    written: usize,
    cancel: Option<&'a std::sync::atomic::AtomicBool>,
    on_progress: Option<&'a (dyn Fn(usize, usize) + Sync)>,
}

impl<'a> ZipWriter2<'a> {
    fn new(dest: &Path, total_hint: usize, cancel: Option<&'a std::sync::atomic::AtomicBool>, on_progress: Option<&'a (dyn Fn(usize, usize) + Sync)>) -> Result<Self, String> {
        let file = std::fs::File::create(dest).map_err(|e| format!("无法创建导出文件：{e}"))?;
        Ok(Self {
            zip: zip::ZipWriter::new(file),
            opts: zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
            seen_dirs: HashSet::new(),
            written: 0,
            cancel,
            on_progress: on_progress.map(|f| {
                let _ = total_hint;
                f
            }),
        })
    }

    fn check_cancel(&self) -> Result<(), String> {
        if let Some(c) = self.cancel {
            if c.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("已取消".into());
            }
        }
        Ok(())
    }

    fn write_text(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.check_cancel()?;
        self.zip
            .start_file(name, self.opts)
            .map_err(|e| e.to_string())?;
        self.zip
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())
    }

    /// 写一个物理文件到 zip 内 `inner` 路径
    fn write_file(&mut self, inner: &str, src: &Path, total: usize) -> Result<(), String> {
        self.check_cancel()?;
        // 目录骨架：zip 里目录条目不是必须的，但加上更贴近标准包
        if let Some(pos) = inner.rfind('/') {
            let dir = inner[..pos].to_string();
            if self.seen_dirs.insert(dir.clone()) {
                let _ = self.zip.add_directory(dir, self.opts);
            }
        }
        self.zip
            .start_file(inner, self.opts)
            .map_err(|e| e.to_string())?;
        let mut src_f = std::fs::File::open(src).map_err(|e| format!("读取 {} 失败：{e}", src.display()))?;
        std::io::copy(&mut src_f, &mut self.zip).map_err(|e| e.to_string())?;
        self.written += 1;
        if let Some(cb) = self.on_progress {
            cb(self.written, total);
        }
        Ok(())
    }

    fn finish(self) -> Result<usize, String> {
        self.zip.finish().map_err(|e| e.to_string())?;
        Ok(self.written)
    }
}

fn mr_loader_key(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" => Some("fabric-loader"),
        "quilt" => Some("quilt-loader"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// CurseForge 的 `modLoaders[].id`：`<loader>-<version>`。
///
/// 注意 neoforge 曾写成 `neoforege`（拼写错误），导致自己导出的包自己都导入不了
/// ——导入侧 `CF_LOADER_IDS` 认的是 `neoforge`。
pub fn cf_loader_id(loader: &str, version: &str) -> Option<String> {
    match loader {
        "forge" | "fabric" | "quilt" | "neoforge" => Some(format!("{loader}-{version}")),
        "cleanroom" => Some(format!("cleanroom-{version}")),
        _ => None,
    }
}

// ---------------- 各格式写出 ----------------

/// Modrinth `.mrpack` / 纯本地包（`pure_local` 时 `files[]` 留空）
pub fn write_mrpack(
    scan: &ExportScan,
    name: &str,
    version: &str,
    summary: Option<&str>,
    pure_local: bool,
    dest: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<Value, String> {
    let total = scan.overridden.len() + if pure_local { scan.listed.len() } else { 0 };
    let mut w = ZipWriter2::new(dest, total, cancel, on_progress)?;

    // 1) modrinth.index.json
    let mut deps = json!({ "minecraft": scan.mc_version });
    if let (Some(loader), Some(lv)) = (scan.loader.as_deref(), scan.loader_version.as_deref()) {
        if let Some(key) = mr_loader_key(loader) {
            deps[key] = json!(lv);
        }
    }
    // 纯本地包：files[] 空数组，全部进 overrides —— 对应 PCL 的
    // 「打包资源文件，以避免在导入时下载」（DontCheckHostedAssets）
    let files: Vec<Value> = if pure_local {
        Vec::new()
    } else {
        scan.listed
            .iter()
            .map(|f| {
                json!({
                    "path": f.rel,
                    "hashes": { "sha1": f.sha1, "sha512": f.sha512 },
                    "downloads": f.urls,
                    "fileSize": f.size,
                    "env": { "client": "required", "server": "optional" }
                })
            })
            .collect()
    };
    let index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": version,
        "name": name,
        "summary": summary.unwrap_or(""),
        "files": files,
        "dependencies": deps,
    });
    w.write_text(
        "modrinth.index.json",
        &serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?,
    )?;

    // 2) overrides/：识别不出的文件必须收进来
    for f in &scan.overridden {
        w.write_file(&format!("overrides/{}", f.rel.replace('\\', "/")), &f.abs, total)?;
    }
    // 纯本地包：能识别的也塞进 overrides
    if pure_local {
        for f in &scan.listed {
            w.write_file(&format!("overrides/{}", f.rel.replace('\\', "/")), &f.abs, total)?;
        }
    }
    let written = w.finish()?;
    Ok(json!({
        "format": if pure_local { "local" } else { "mrpack" },
        "listed": if pure_local { 0 } else { scan.listed.len() },
        "overrides": written - 1,
        "path": dest.to_string_lossy(),
    }))
}

/// CurseForge `.zip`（`manifest.json` + overrides/）
///
/// CF 格式的 `files` 只接受 **CurseForge 项目 id + 文件 id**，没有 URL 概念。
/// 所以只有「已知 CF 身份」的文件能进清单；其余一律进 overrides（比 mrpack 更严格）。
pub fn write_curseforge(
    scan: &ExportScan,
    name: &str,
    version: &str,
    cf_identity_of: impl Fn(&ExportFile) -> Option<(u64, u64)>,
    dest: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<Value, String> {
    let mut cf_files: Vec<Value> = Vec::new();
    let mut force_override: Vec<&ExportFile> = Vec::new();
    for f in &scan.listed {
        match cf_identity_of(f) {
            Some((project_id, file_id)) => cf_files.push(json!({
                "projectID": project_id,
                "fileID": file_id,
                "required": true
            })),
            // mrpack 有 modrinth 地址但 CF 不认识：只能进 overrides
            None => force_override.push(f),
        }
    }
    let total = scan.overridden.len() + force_override.len();
    let mut w = ZipWriter2::new(dest, total, cancel, on_progress)?;

    let mut mod_loaders = Vec::new();
    if let (Some(loader), Some(lv)) = (scan.loader.as_deref(), scan.loader_version.as_deref()) {
        if let Some(id) = cf_loader_id(loader, lv) {
            mod_loaders.push(json!({ "id": id, "primary": true }));
        }
    }
    let manifest = json!({
        "minecraft": {
            "version": scan.mc_version,
            "modLoaders": mod_loaders,
        },
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": name,
        "version": version,
        "author": "WUHUICL",
        "files": cf_files,
        "overrides": "overrides",
    });
    w.write_text(
        "manifest.json",
        &serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )?;

    for f in scan.overridden.iter().chain(force_override.into_iter()) {
        w.write_file(&format!("overrides/{}", f.rel.replace('\\', "/")), &f.abs, total)?;
    }
    let written = w.finish()?;
    Ok(json!({
        "format": "curseforge",
        "listed": cf_files.len(),
        "overrides": written - 1,
        "path": dest.to_string_lossy(),
    }))
}

/// MultiMC / Prism `.zip`：`mmc-pack.json` + `instance.cfg` + `.minecraft/`
///
/// 依据 HMCL `MultiMCModpackExportTask.java:79-102`：整个运行目录塞进 `.minecraft/`，
/// 组件表描述加载器，`instance.cfg` 是 INI。Prism 侧读 `PackProfile.cpp:205-220`。
pub fn write_multimc(
    scan: &ExportScan,
    name: &str,
    dest: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<Value, String> {
    let all: Vec<&ExportFile> = scan.listed.iter().chain(scan.overridden.iter()).collect();
    let total = all.len();
    let mut w = ZipWriter2::new(dest, total, cancel, on_progress)?;

    // 1) mmc-pack.json：组件表，游戏版本取 components[uid="net.minecraft"].version
    let mut components = vec![json!({
        "important": true,
        "dependencyOnly": false,
        "uid": "net.minecraft",
        "version": scan.mc_version,
    })];
    if let (Some(loader), Some(lv)) = (scan.loader.as_deref(), scan.loader_version.as_deref()) {
        // Prism 的组件 uid 与 version 口径与 CF 不同：forge 的 version 是
        // "<mc>-<forge>"，fabric/quilt 是纯 loader 版本
        let (uid, ver) = match loader {
            "fabric" => ("net.fabricmc.fabric-loader", lv.to_string()),
            "quilt" => ("org.quiltmc.quilt-loader", lv.to_string()),
            "forge" => ("net.minecraftforge", format!("{}-{}", scan.mc_version, lv)),
            "neoforge" => ("net.neoforged", format!("{}-{}", scan.mc_version, lv)),
            _ => ("", String::new()),
        };
        if !uid.is_empty() {
            components.push(json!({
                "important": true,
                "dependencyOnly": false,
                "uid": uid,
                "version": ver,
            }));
        }
    }
    let mmc = json!({ "formatVersion": 1, "components": components });
    w.write_text(
        "mmc-pack.json",
        &serde_json::to_string_pretty(&mmc).map_err(|e| e.to_string())?,
    )?;

    // 2) instance.cfg：INI，键名对齐 HMCL/Prism 的 toProperties()
    let cfg = format!(
        "[General]\nInstanceType=OneSix\nIntendedVersion={}\nname={}\n",
        scan.mc_version,
        name.replace('\n', " ")
    );
    w.write_text("instance.cfg", &cfg)?;
    // 让 MultiMC 忽略包内文件（否则会提示"包被修改"）
    w.write_text(".packignore", "")?;

    // 3) .minecraft/ 下放全部实例内容
    for f in all {
        w.write_file(
            &format!(".minecraft/{}", f.rel.replace('\\', "/")),
            &f.abs,
            total,
        )?;
    }
    let written = w.finish()?;
    Ok(json!({
        "format": "multimc",
        "listed": 0,
        "overrides": written - 3,
        "path": dest.to_string_lossy(),
    }))
}

/// MCBBS `.zip`：`mcbbs.packmeta` + CurseForge `manifest.json` + `overrides/`
///
/// 依据 HMCL `McbbsModpackExportTask.java:124-134`：同时写两份清单，
/// 这样同一个包既能被 HMCL/PCL 按 MCBBS 识别，也能被只认 CurseForge 的启动器导入。
/// `files[]` 里每个文件都记 path + sha1（`AddonFile` 多态）。
pub fn write_mcbbs(
    scan: &ExportScan,
    name: &str,
    version: &str,
    dest: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<Value, String> {
    let all: Vec<&ExportFile> = scan.listed.iter().chain(scan.overridden.iter()).collect();
    let total = all.len();
    let mut w = ZipWriter2::new(dest, total, cancel, on_progress)?;

    // addons[]：加载器描述
    let mut addons = vec![json!({ "id": "game", "version": scan.mc_version })];
    if let (Some(loader), Some(lv)) = (scan.loader.as_deref(), scan.loader_version.as_deref()) {
        let id = match loader {
            "forge" => "forge",
            "neoforge" => "neoforge",
            "fabric" => "fabric",
            "quilt" => "quilt",
            _ => "",
        };
        if !id.is_empty() {
            addons.push(json!({ "id": id, "version": lv }));
        }
    }
    // files[]：addon 型，带 path + hash（SHA-1）
    let mut files = Vec::new();
    for f in &all {
        let sha1 = if f.sha1.is_empty() {
            crate::installer::sha1_file_hex(&f.abs).unwrap_or_default()
        } else {
            f.sha1.clone()
        };
        files.push(json!({
            "force": false,
            "type": "addon",
            "path": f.rel.replace('\\', "/"),
            "hash": sha1,
        }));
    }
    let packmeta = json!({
        "manifestType": "minecraftModpack",
        "manifestVersion": 2,
        "name": name,
        "version": version,
        "author": "WUHUICL",
        "description": "",
        "forceUpdate": false,
        "origins": [],
        "addons": addons,
        "libraries": [],
        "files": files,
        "settings": { "install_mods": true, "install_resourcepack": true },
        "launchInfo": {},
    });
    w.write_text(
        "mcbbs.packmeta",
        &serde_json::to_string_pretty(&packmeta).map_err(|e| e.to_string())?,
    )?;

    // 附带一份 CurseForge manifest.json：MCBBS 格式认不出来时还能按 CF 导。
    // 注意两者都叫 manifest 但内容不同——CF 的没有 addons 字段，导入侧靠这个区分。
    let mut mod_loaders = Vec::new();
    if let (Some(loader), Some(lv)) = (scan.loader.as_deref(), scan.loader_version.as_deref()) {
        if let Some(id) = cf_loader_id(loader, lv) {
            mod_loaders.push(json!({ "id": id, "primary": true }));
        }
    }
    let cf_manifest = json!({
        "minecraft": { "version": scan.mc_version, "modLoaders": mod_loaders },
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": name,
        "version": version,
        "author": "WUHUICL",
        "files": [],
        "overrides": "overrides",
    });
    w.write_text(
        "manifest.json",
        &serde_json::to_string_pretty(&cf_manifest).map_err(|e| e.to_string())?,
    )?;

    for f in &all {
        w.write_file(&format!("overrides/{}", f.rel.replace('\\', "/")), &f.abs, total)?;
    }
    let written = w.finish()?;
    Ok(json!({
        "format": "mcbbs",
        "listed": all.len(),
        "overrides": written - 2,
        "path": dest.to_string_lossy(),
    }))
}

// ---------------- 统一入口 ----------------

/// 导出支持的格式（与前端格式选择页共用）
pub fn supported_formats() -> Value {
    json!([
        { "id": "mrpack", "ext": "mrpack", "default": true },
        { "id": "curseforge", "ext": "zip", "default": false },
        { "id": "multimc", "ext": "zip", "default": false },
        { "id": "mcbbs", "ext": "zip", "default": false },
        { "id": "local", "ext": "mrpack", "default": false },
    ])
}

/// 取实例的运行目录（隔离 → versions/<id>；非隔离 → 文件夹根）
fn game_dir(
    app: &tauri::AppHandle,
    version_id: &str,
    folder: &str,
) -> Result<PathBuf, String> {
    let inst = crate::installer::read_version_json(app, folder, version_id)?;
    let state = crate::installer::instance_directory_state(app, folder, version_id, &inst);
    let path = state["path"].as_str().unwrap_or(folder).to_string();
    Ok(PathBuf::from(path))
}

/// 组装导出计划：扫实例内容 + **批量**查社区身份
///
/// 原来每个模组一次 `GET /project/{id}/version`（300 模组 = 300 次串行请求）。
/// 现在先收集全部 sha1，一次 `POST /version_files` 批量查完。
fn prepare_scan(
    app: &tauri::AppHandle,
    version_id: &str,
    folder: &str,
    categories: &HashSet<String>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_stage: &(dyn Fn(f64, &str) + Sync),
) -> Result<ExportScan, String> {
    let gdir = game_dir(app, version_id, folder)?;
    let inst = crate::installer::read_version_json(app, folder, version_id)?;
    let meta = crate::installer::resolve_instance_metadata(&inst, &|id| {
        std::fs::read_to_string(crate::installer::version_json_path_in(folder, id))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    });

    // 第一步：只算哈希，不联网（先收集全部 sha1 才能批量查）
    on_stage(0.15, "扫描实例文件…");
    let mut hashes: Vec<(String, String)> = Vec::new(); // (rel, sha1)
    let scan_hashes = plan_export(
        &gdir,
        &meta.mc_version,
        meta.loader,
        meta.loader_version.as_deref(),
        categories,
        |sha1: &str| {
            hashes.push((String::new(), sha1.to_string()));
            // 先全部当"识别不出"，第二遍再补地址
            None
        },
    )?;
    if let Some(c) = cancel {
        if c.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("已取消".into());
        }
    }

    // 第二步：批量查 Modrinth 下载地址
    let unique: Vec<String> = {
        let mut seen = HashSet::new();
        scan_hashes
            .listed
            .iter()
            .chain(scan_hashes.overridden.iter())
            .filter(|f| !f.sha1.is_empty())
            .map(|f| f.sha1.clone())
            .filter(|s| seen.insert(s.clone()))
            .collect()
    };
    let urls_by_sha = if unique.is_empty() {
        HashMap2::new()
    } else {
        on_stage(0.25, &format!("查询 {} 个文件的社区信息…", unique.len()));
        crate::community::mr_urls_by_sha1_batch(app, &unique, &mut |done, total| {
            on_stage(0.25 + 0.45 * done as f64 / total.max(1) as f64, &format!("查询社区信息 {done}/{total}"));
        })
    };

    // 第三步：把查到的地址回填，重新分类
    let mut listed = Vec::new();
    let mut overridden = Vec::new();
    for mut f in scan_hashes.listed.into_iter().chain(scan_hashes.overridden.into_iter()) {
        if let Some(urls) = urls_by_sha.get(&f.sha1) {
            f.urls = urls.clone();
            listed.push(f);
        } else {
            overridden.push(f);
        }
    }
    Ok(ExportScan {
        mc_version: meta.mc_version,
        loader: meta.loader.map(str::to_string),
        loader_version: meta.loader_version,
        listed,
        overridden,
    })
}

use std::collections::HashMap as HashMap2;

/// 默认导出位置：<用户数据>/exports/<name>-<时间>.<ext>
fn default_export_path(
    app: &tauri::AppHandle,
    name: &str,
    ext: &str,
) -> Result<PathBuf, String> {
    let dir = crate::settings::user_data_dir(app).join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || (c as u32) < 0x20 { '-' } else { c })
        .collect();
    Ok(dir.join(format!(
        "{}-{}.{ext}",
        safe.trim(),
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    )))
}

/// 导出内容预览（PCL 导出页的树状清单用）：不扫哈希、不联网，只统计每类将导出的文件数与前 12 个文件名。
pub fn preview_export(
    app: &tauri::AppHandle,
    version_id: &str,
    folder: &str,
) -> Result<Value, String> {
    let gdir = game_dir(app, version_id, folder)?;
    let mut files: Vec<String> = Vec::new();
    fn walk(root: &std::path::Path, cur: &std::path::Path, prefix: &str, out: &mut Vec<String>) {
        if out.len() >= 20000 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(cur) else {
            return;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if ft.is_dir() {
                if matches!(
                    name.as_str(),
                    "logs" | "crash-reports" | ".git" | "node_modules"
                ) {
                    continue;
                }
                walk(root, &e.path(), &rel, out);
            } else if ft.is_file() {
                out.push(rel.replace('\\', "/"));
                if out.len() >= 20000 {
                    return;
                }
            }
        }
    }
    walk(&gdir, &gdir, "", &mut files);
    files.sort();
    Ok(build_export_preview(&files))
}

/// 把已排序的实例相对路径列表归类成导出预览（每类总数 + 前 12 个文件名）。
/// 抽成纯函数便于单测；分类规则与导出时的 `should_export` 保持一致。
fn build_export_preview(files: &[String]) -> Value {
    let mut cats = serde_json::Map::new();
    for cat in EXPORT_CATEGORIES {
        let matched: Vec<&String> = files
            .iter()
            .filter(|rel| {
                if ALWAYS_EXCLUDE.iter().any(|p| glob_match(p, rel)) {
                    return false;
                }
                cat.include.iter().any(|p| glob_match(p, rel))
                    && !cat.exclude.iter().any(|p| glob_match(p, rel))
            })
            .collect();
        let preview: Vec<String> = matched.iter().take(12).map(|s| (*s).clone()).collect();
        cats.insert(
            cat.id.to_string(),
            json!({ "count": matched.len(), "files": preview }),
        );
    }
    json!({ "categories": cats })
}

/// 导出主入口（后台任务体）。
///
/// args: `{ format, name?, version?, summary?, destPath?, categories?: string[] }`
pub fn export_pack(
    app: &tauri::AppHandle,
    version_id: &str,
    folder: &str,
    opts: &Value,
    rec: &TaskRecord,
) -> Result<Value, String> {
    let format = opts["format"].as_str().unwrap_or("mrpack");
    let name = opts["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(version_id)
        .to_string();
    let version = opts["version"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("1.0.0")
        .to_string();
    let summary = opts["summary"].as_str();
    // 导出范围：未指定就用默认勾选集
    let categories: HashSet<String> = match opts["categories"].as_array() {
        Some(list) => list
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        None => default_categories(),
    };
    let ext = if format == "mrpack" || format == "local" { "mrpack" } else { "zip" };
    let dest = match opts["destPath"].as_str().filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => default_export_path(app, &name, ext)?,
    };
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let emit = |progress: f64, text: &str| {
        crate::tasks::emit_progress(
            app,
            json!({
                "taskId": rec.id, "taskTitle": "导出整合包",
                "stage": "export", "progress": progress, "text": text
            }),
        );
    };
    emit(0.02, &format!("准备导出 {name}…"));

    let scan = prepare_scan(app, version_id, folder, &categories, Some(rec.cancelled.as_ref()), &|p, t| {
        emit(p, t)
    })?;
    if rec.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("已取消".into());
    }

    let progress_cb = |done: usize, total: usize| {
        emit(
            0.75 + 0.24 * (done as f64 / total.max(1) as f64),
            &format!("写入整合包 {done}/{total}"),
        );
    };

    let result = match format {
        "local" => write_mrpack(&scan, &name, &version, summary, true, &dest, Some(rec.cancelled.as_ref()), Some(&progress_cb))?,
        "curseforge" => {
            // 批量指纹反查（原来是每个文件一次 POST）
            emit(0.72, "查询 CurseForge 文件身份…");
            let mut fps: Vec<(u64, String)> = Vec::new();
            for f in &scan.listed {
                // 流式指纹：大 jar 不再整包读入（见 curse_fingerprint_file 的说明）
                if let Ok(fp) = crate::mods::curse_fingerprint_file(&f.abs) {
                    fps.push((fp as u64, f.sha1.clone()));
                }
            }
            let resolved = crate::community::cf_file_ids_by_fingerprints_batch(
                app,
                &fps,
                &mut |done, total| {
                    emit(
                        0.72 + 0.02 * done as f64 / total.max(1) as f64,
                        &format!("查询 CurseForge 身份 {done}/{total}"),
                    );
                },
            );
            let by_sha1: HashMap2<String, (u64, u64)> = fps
                .iter()
                .filter_map(|(fp, sha1)| resolved.get(fp).map(|v| (sha1.clone(), *v)))
                .collect();
            write_curseforge(
                &scan,
                &name,
                &version,
                |f| by_sha1.get(&f.sha1).copied(),
                &dest,
                Some(rec.cancelled.as_ref()),
                Some(&progress_cb),
            )?
        }
        "multimc" => write_multimc(&scan, &name, &dest, Some(rec.cancelled.as_ref()), Some(&progress_cb))?,
        "mcbbs" => write_mcbbs(&scan, &name, &version, &dest, Some(rec.cancelled.as_ref()), Some(&progress_cb))?,
        _ => write_mrpack(&scan, &name, &version, summary, false, &dest, Some(rec.cancelled.as_ref()), Some(&progress_cb))?,
    };

    emit(1.0, &format!("已导出到 {}", dest.display()));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mr_loader_keys_match_import_side() {
        assert_eq!(mr_loader_key("fabric"), Some("fabric-loader"));
        assert_eq!(mr_loader_key("quilt"), Some("quilt-loader"));
        assert_eq!(mr_loader_key("forge"), Some("forge"));
        assert_eq!(mr_loader_key("neoforge"), Some("neoforge"));
        assert_eq!(mr_loader_key("unknown"), None);
    }

    /// neoforge 曾经拼成 neoforege，导致自己导出的包自己导不回来
    #[test]
    fn cf_loader_ids_are_importable() {
        assert_eq!(cf_loader_id("neoforge", "20.4.1").as_deref(), Some("neoforge-20.4.1"));
        assert_eq!(cf_loader_id("forge", "47.2.0").as_deref(), Some("forge-47.2.0"));
        assert_eq!(cf_loader_id("fabric", "0.15.11").as_deref(), Some("fabric-0.15.11"));
        // 导入侧的解析能认回（split_loader_id 的口径）
        let id = cf_loader_id("neoforge", "20.4.1").unwrap();
        let (name, ver) = id.split_once('-').unwrap();
        assert_eq!(name, "neoforge");
        assert_eq!(ver, "20.4.1");
    }

    #[test]
    fn glob_matching_covers_rules_table() {
        assert!(glob_match("mods/**", "mods/a.jar"));
        assert!(glob_match("mods/**", "mods/sub/a.jar"));
        assert!(glob_match("mods/**.disabled", "mods/a.jar.disabled"));
        assert!(!glob_match("*.log", "logs/latest.log")); // 单 * 不跨目录
        assert!(glob_match("logs/**", "logs/latest.log"));
        assert!(glob_match("options.txt", "options.txt"));
        assert!(glob_match("kubejs/**", "kubejs/startup_scripts/x.js"));
        assert!(!glob_match("kubejs/**", "kubejsx/x.js"));
    }

    #[test]
    fn default_categories_include_resourcepacks() {
        let cats = default_categories();
        // resourcepacks/shaderpacks 原来完全漏掉，默认必须勾上
        assert!(cats.contains("resourcepacks"));
        assert!(cats.contains("shaderpacks"));
        assert!(cats.contains("mods"));
        assert!(cats.contains("config"));
        // 玩家个人数据默认不导出
        assert!(!cats.contains("saves"));
        assert!(!cats.contains("screenshots"));
    }

    #[test]
    fn should_export_respects_categories_and_excludes() {
        let cats = default_categories();
        assert!(should_export("mods/a.jar", &cats));
        assert!(!should_export("mods/a.jar.disabled", &cats));
        assert!(should_export("config/x.toml", &cats));
        assert!(!should_export("config/jei/world/x.dat", &cats));
        assert!(should_export("resourcepacks/pack.zip", &cats));
        assert!(should_export("shaderpacks/s.zip", &cats));
        assert!(!should_export("saves/world/level.dat", &cats));
        // 固定排除
        assert!(!should_export("logs/latest.log", &cats));
        assert!(!should_export("crash-reports/crash.txt", &cats));
    }

    /// 造一个最小实例目录：可识别 mod + 识别不出 mod + 配置 + 资源包
    fn fixture(tag: &str) -> (PathBuf, PathBuf) {
        let tmp = std::env::temp_dir().join(format!(
            "wuhuicl-exp-{}-{tag}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let game = tmp.join("game");
        for d in ["mods", "config", "resourcepacks", "shaderpacks", "logs"] {
            std::fs::create_dir_all(game.join(d)).unwrap();
        }
        std::fs::write(game.join("mods/known.jar"), b"known-mod-bytes").unwrap();
        std::fs::write(game.join("mods/local-only.jar"), b"local-mod-bytes").unwrap();
        std::fs::write(game.join("mods/disabled.jar.disabled"), b"x").unwrap();
        std::fs::write(game.join("config/some.toml"), b"cfg").unwrap();
        std::fs::write(game.join("resourcepacks/pack.zip"), b"rp").unwrap();
        std::fs::write(game.join("shaderpacks/s.zip"), b"sp").unwrap();
        std::fs::write(game.join("logs/latest.log"), b"log").unwrap();
        std::fs::write(game.join("options.txt"), b"opt").unwrap();
        (tmp, game)
    }

    fn plan(game: &Path) -> ExportScan {
        let known_sha1 = crate::installer::sha1_file_hex(&game.join("mods/known.jar")).unwrap();
        plan_export(game, "1.20.1", Some("fabric"), Some("0.15.11"), &default_categories(), |sha1: &str| {
            if sha1 == known_sha1 {
                Some(vec!["https://example.invalid/known.jar".to_string()])
            } else {
                None
            }
        })
        .unwrap()
    }

    fn read_zip_text(path: &Path, name: &str) -> Option<String> {
        let file = std::fs::File::open(path).ok()?;
        let mut zip = zip::ZipArchive::new(file).ok()?;
        let mut entry = zip.by_name(name).ok()?;
        let mut s = String::new();
        std::io::Read::read_to_string(&mut entry, &mut s).ok()?;
        Some(s)
    }

    /// 端到端：导出 mrpack → 用导入侧解析器读回，字段必须对得上。
    #[test]
    fn exported_mrpack_round_trips_through_importer() {
        let (tmp, game) = fixture("mrpack");
        let scan = plan(&game);
        // known → 清单；local-only.jar / 配置 / 资源包 → overrides
        assert_eq!(scan.listed.len(), 1);
        assert_eq!(scan.listed[0].rel, "mods/known.jar");
        assert!(scan.overridden.iter().any(|f| f.rel == "mods/local-only.jar"));
        assert!(scan.overridden.iter().any(|f| f.rel == "config/some.toml"));
        assert!(scan.overridden.iter().any(|f| f.rel == "resourcepacks/pack.zip"));
        assert!(scan.overridden.iter().any(|f| f.rel == "shaderpacks/s.zip"));
        // .disabled 与日志不导出
        assert!(!scan.overridden.iter().any(|f| f.rel.contains("disabled")));
        assert!(!scan.overridden.iter().any(|f| f.rel.starts_with("logs/")));

        let dest = tmp.join("out.mrpack");
        write_mrpack(&scan, "测试包", "1.0.0", Some("summary"), false, &dest, None, None).unwrap();
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("mrpack"));
        assert_eq!(parsed["mcVersion"].as_str(), Some("1.20.1"));
        assert_eq!(parsed["loader"].as_str(), Some("fabric"));
        assert_eq!(parsed["loaderVersion"].as_str(), Some("0.15.11"));
        assert_eq!(parsed["files"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(parsed["files"][0]["rel"].as_str(), Some("mods/known.jar"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 纯本地包：files[] 必须为空，全部内容进 overrides，导入侧读回应有 0 个下载项。
    #[test]
    fn exported_local_pack_round_trips_with_no_downloads() {
        let (tmp, game) = fixture("local");
        let scan = plan(&game);
        let dest = tmp.join("out-local.mrpack");
        write_mrpack(&scan, "本地包", "1.0.0", None, true, &dest, None, None).unwrap();
        let idx = read_zip_text(&dest, "modrinth.index.json").unwrap();
        let v: Value = serde_json::from_str(&idx).unwrap();
        assert_eq!(v["files"].as_array().map(|a| a.len()), Some(0));
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("mrpack"));
        assert_eq!(parsed["files"].as_array().map(|a| a.len()), Some(0));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// CurseForge 导出的 manifest 必须能被导入侧认成 curseforge（且 neoforge id 拼写正确）。
    #[test]
    fn exported_curseforge_round_trips() {
        let (tmp, game) = fixture("cf");
        let scan = plan(&game);
        let dest = tmp.join("out-cf.zip");
        // 所有 listed 都当作 CF 认得
        write_curseforge(&scan, "CF包", "1.0.0", |_f| Some((1234, 5678)), &dest, None, None).unwrap();
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("curseforge"));
        assert_eq!(parsed["mcVersion"].as_str(), Some("1.20.1"));
        assert_eq!(parsed["loader"].as_str(), Some("fabric"));
        assert_eq!(parsed["cfFiles"].as_array().map(|a| a.len()), Some(1));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// MCBBS 导出：带 addons 的 manifest 必须被认成 mcbbs 而不是 curseforge。
    #[test]
    fn exported_mcbbs_is_detected_as_mcbbs_not_curseforge() {
        let (tmp, game) = fixture("mcbbs");
        let scan = plan(&game);
        let dest = tmp.join("out-mcbbs.zip");
        write_mcbbs(&scan, "MCBBS包", "1.0.0", &dest, None, None).unwrap();
        // 优先级：mcbbs.packmeta > manifest.json
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("mcbbs"));
        assert_eq!(parsed["mcVersion"].as_str(), Some("1.20.1"));
        assert_eq!(parsed["loader"].as_str(), Some("fabric"));
        // addon 文件都带 sha1，导入侧能据此校验
        assert!(!parsed["addonFiles"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// MultiMC 导出：mmc-pack.json + instance.cfg 必须被认成 multimc，
    /// 游戏版本来自 components[uid=net.minecraft]。
    #[test]
    fn exported_multimc_round_trips() {
        let (tmp, game) = fixture("mmc");
        let scan = plan(&game);
        let dest = tmp.join("out-mmc.zip");
        write_multimc(&scan, "MMC包", &dest, None, None).unwrap();
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("multimc"));
        assert_eq!(parsed["mcVersion"].as_str(), Some("1.20.1"));
        assert_eq!(parsed["loader"].as_str(), Some("fabric"));
        assert_eq!(parsed["loaderVersion"].as_str(), Some("0.15.11"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 完整客户端包：含 versions/<id>/<id>.json 且无清单 → 必须识别为 fullpack。
    #[test]
    fn fullpack_is_detected_from_versions_layout() {
        let tmp = std::env::temp_dir().join(format!(
            "wuhuicl-full-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(tmp.join(".minecraft/versions/MyPack")).unwrap();
        std::fs::write(
            tmp.join(".minecraft/versions/MyPack/MyPack.json"),
            br#"{"id":"MyPack","inheritsFrom":"1.20.1"}"#,
        )
        .unwrap();
        let dest = tmp.join("full.zip");
        {
            let file = std::fs::File::create(&dest).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            use std::io::Write as _;
            zip.start_file(".minecraft/versions/MyPack/MyPack.json", opts).unwrap();
            zip.write_all(br#"{"id":"MyPack","inheritsFrom":"1.20.1"}"#).unwrap();
            zip.finish().unwrap();
        }
        let parsed = crate::modpacks::parse_pack_for_test(&dest.to_string_lossy()).unwrap();
        assert_eq!(parsed["format"].as_str(), Some("fullpack"));
        assert_eq!(parsed["mcVersion"].as_str(), Some("1.20.1"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 真实产物回环：把真机导出的 5 个文件交给导入侧解析器读回。
    /// 需要环境变量 `WUHUICL_VERIFY_EXPORTS` 指向产物目录，否则跳过
    /// （真机验证用，不放进常规测试基线）。
    #[test]
    fn real_exported_artifacts_are_parsed_by_importer() {
        let Ok(dir) = std::env::var("WUHUICL_VERIFY_EXPORTS") else {
            return;
        };
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let mut checked = 0;
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("verify-") {
                continue;
            }
            // 期望格式从文件名推断（verify-<fmt>-<时间戳>.<ext>）
            let expect = if name.starts_with("verify-mrpack") {
                "mrpack"
            } else if name.starts_with("verify-curseforge") {
                "curseforge"
            } else if name.starts_with("verify-multimc") {
                "multimc"
            } else if name.starts_with("verify-mcbbs") {
                "mcbbs"
            } else if name.starts_with("verify-local") {
                "mrpack" // 纯本地包在格式上仍是 mrpack，只是 files[] 为空
            } else {
                continue;
            };
            let parsed = crate::modpacks::parse_pack_for_test(&e.path().to_string_lossy())
                .unwrap_or_else(|err| panic!("{name} 解析失败：{err}"));
            assert_eq!(
                parsed["format"].as_str(),
                Some(expect),
                "{name} 被识别成了别的格式"
            );
            assert!(
                parsed["mcVersion"].as_str().map(|s| !s.is_empty()).unwrap_or(false),
                "{name} 没有游戏版本"
            );
            if name.starts_with("verify-local") {
                assert_eq!(
                    parsed["files"].as_array().map(|a| a.len()),
                    Some(0),
                    "纯本地包不该有下载清单"
                );
            }
            checked += 1;
        }
        assert!(checked > 0, "没找到 verify-* 产物（WUHUICL_VERIFY_EXPORTS={dir}）");
        println!("真实产物回环通过：{checked} 个");
    }

    #[test]
    fn export_preview_counts_categories_and_caps_file_list_at_twelve() {
        let mut files: Vec<String> = Vec::new();
        for i in 0..15 {
            files.push(format!("resourcepacks/pack-{i:02}.zip"));
        }
        files.push("mods/sodium.jar".into());
        files.push("mods/fabric-api.jar".into());
        files.push("screenshots/2026-12-27.png".into());
        files.push("logs/latest.log".into());
        files.push("crash-reports/crash.txt".into());
        files.push("options.txt".into());
        let preview = build_export_preview(&files);
        let cats = preview["categories"].as_object().unwrap();
        let rp = &cats["resourcepacks"];
        assert_eq!(rp["count"], 15);
        assert_eq!(rp["files"].as_array().unwrap().len(), 12);
        assert_eq!(cats["mods"]["count"], 2);
        assert_eq!(cats["screenshots"]["count"], 1);
        assert_eq!(cats["options"]["count"], 1);
        // 被全局排除的日志/崩溃报告不应出现在任何分类里
        for (_, v) in cats {
            for f in v["files"].as_array().unwrap() {
                let s = f.as_str().unwrap();
                assert!(!s.starts_with("logs/") && !s.starts_with("crash-reports/"));
            }
        }
    }
}
