/**
 * KAMUCL 前后端共享类型与 IPC 契约
 * 主进程 (src/main) 与渲染进程 (src/renderer) 都必须遵守本文件定义。
 */

// ---------------- 账号 ----------------
export type AccountType = 'offline' | 'microsoft' | 'yggdrasil';

export interface Account {
    id: string;
    type: AccountType;
    username: string;
    uuid: string;
    accessToken?: string;
    /** 微软 OAuth refresh_token，用于静默续期 */
    refreshToken?: string;
    /** MC accessToken 过期时间（epoch 秒） */
    expiresAt?: number;
    /** 外置 Yggdrasil 账号所属提供商。 */
    providerId?: string;
    providerName?: string;
    apiRoot?: string;
    /** 外置登录内部字段；IPC 列表会剥离凭据和用户属性。 */
    clientToken?: string;
    loginIdentifier?: string;
    userId?: string;
    userProperties?: Array<{ name: string; value: string }>;
}

/** 微软 device code 登录开始时返回给前端的展示信息 */
export interface MsDeviceCodeInfo {
    userCode: string;
    verificationUri: string;
    message: string;
}

export interface YggdrasilProviderInput {
    kind: 'text' | 'file';
    value: string;
}

export interface YggdrasilProvider {
    id: string;
    name: string;
    apiRoot: string;
    authServer: string;
    accountServer: string;
    sessionServer: string;
    servicesUrl?: string;
    skinDomains: string[];
    /** 皮肤站注册页（元数据 meta.links.register），用于"注册账号"入口 */
    registerUrl?: string;
    /** 皮肤站主页（元数据 meta.links.homepage） */
    homepageUrl?: string;
    /** 内置提供商（LittleSkin），不可删除 */
    builtin?: boolean;
    insecure: boolean;
    metadataFetchedAt: string;
}

/** 网络探测后的待确认配置；保存前不会进入提供商列表。 */
export interface YggdrasilProviderCandidate extends YggdrasilProvider {
    sourceLabel: string;
    aliRedirected: boolean;
}

export interface YggdrasilProfileChoice {
    id: string;
    name: string;
}

export interface YggdrasilRuntimeInfo {
    path: string;
    version: string;
    buildNumber: number;
    sha256: string;
}

export type YggdrasilLoginResult =
    | { status: 'complete'; account: Account }
    | {
          status: 'select-profile';
          challengeId: string;
          providerName: string;
          profiles: YggdrasilProfileChoice[];
          expiresAt: number;
      };

// ---------------- 版本 ----------------
export interface RemoteVersion {
    id: string;
    type: 'release' | 'snapshot' | 'old_beta' | 'old_alpha';
    url: string;
    releaseTime: string;
}

// ---------------- 游戏文件夹 ----------------
export interface GameFolder {
    /** 绝对路径 */
    path: string;
    /** 显示名（默认取目录名） */
    name: string;
    /** 是否为默认文件夹（承接新安装版本；libraries/assets/runtimes 共享位置） */
    isDefault: boolean;
}

export interface FolderScanResult {
    folder: GameFolder;
    structure: 'minecraft' | 'kamucl' | 'empty' | 'missing';
    status: 'ready' | 'warning' | 'error';
    versions: InstalledVersion[];
    errors: string[];
    scannedAt: string;
    durationMs: number;
}

export interface VersionOverridesPatch {
    memoryMB?: number | null;
    jvmArgs?: string | null;
    windowTitle?: string | null;
    customInfo?: string | null;
    extraGameArgs?: string | null;
}

export interface InstalledVersion {
    id: string;
    /** 基于的原版版本（加载器版本等于对应 mc 版本） */
    mcVersion: string;
    loader?: 'forge' | 'fabric' | 'quilt' | 'neoforge';
    loaderVersion?: string;
    /** 整合包实例：来源整合包名称/版本（非整合包安装时为空） */
    modpackName?: string;
    modpackVersion?: string;
    /** 版本隔离：独立的 mods/存档/配置目录（versions/<id>/ 作为游戏目录） */
    isolated?: boolean;
    /** 实际游戏目录；由启动与 UI 共用的解析器计算。 */
    gameDirectory?: string;
    isolationReason?: 'explicit' | 'configured-path' | 'modpack' | 'detected-content' | 'shared';
    /** 下载未完成的残缺版本（json 在但客户端 jar 缺失/有 .part 残留），不算正常已安装 */
    incomplete?: boolean;
    /** 安装事务失败的标记（.installing 存在），提供清理残留入口 */
    failed?: boolean;
    /** 版本独立指定的 Java 路径（空 = 自动匹配） */
    javaPath?: string;
    /** 当前实例显式自动匹配，优先于全局手动设置。 */
    javaAuto?: boolean;
    /** 实例窗口设置覆盖；未设置时跟随全局设置。 */
    resolution?: GameResolution;
    /** 实例独立内存（MB）；未设置时跟随全局内存设置。 */
    memoryMB?: number;
    /** 实例独立 JVM 参数；未设置时跟随全局 JVM 参数。 */
    jvmArgs?: string;
    /** 游戏窗口标题；未设置时使用游戏默认标题。 */
    windowTitle?: string;
    /** 游戏内自定义信息（替换 version_type）。 */
    customInfo?: string;
    /** 追加到游戏启动参数的额外参数。 */
    extraGameArgs?: string;
    /** 实例图标：'mob:<内置生物头像id>' | 'file:<自定义图标文件名>'（空 = 默认图标） */
    icon?: string;
    /** 版本目录自带的 icon.png 收编名（HMCL/PCL 口径的实例图标；配合默认文件夹的 icons 目录用） */
    iconPath?: string;
    /** 首页启动卡专属缩略图；主进程只返回已验证的 KAMUCL 受管文件路径。 */
    thumbnail?: string;
    /** 专属缩略图显示方式。 */
    thumbnailFit?: ImageFit;
    /** 该版本所属的游戏文件夹路径 */
    folder: string;
}

export interface IsolationMigrationPlan {
    versionId: string;
    source: string;
    destination: string;
    items: Array<{
        name: string;
        kind: 'file' | 'directory';
        files: number;
        bytes: number;
    }>;
    conflicts: string[];
    totalFiles: number;
    totalBytes: number;
}

export type LoaderName = 'forge' | 'fabric' | 'quilt' | 'neoforge';

export interface InstallOptions {
    favoriteMods?: import('./modFavorites').FavoriteSelection[];
    favoriteInstallIntent?: import('./modFavorites').FavoriteInstallIntent;
    /** 建实例时顺手预装的可选模组（录像 ReplayMod/Flashback，或联机 VoxLink） */
    recordingMod?: { kind: import('./recordingMods').OptionalModKind; fileId: string };
    loader?: LoaderName;
    loaderVersion?: string;
    /** Fabric 专用：同时安装的 Fabric API 版本号（不传 = 不装） */
    fabricApi?: string;
    /** 自定义实例名（作为 versions/<名> 目录名与版本 id）；不填按规则自动生成 */
    instanceName?: string;
}

/** Fabric API 版本条目（来自 Modrinth） */
export interface FabricApiVersion {
    version: string;
    date: string;
}

// ---------------- Java ----------------
export interface JavaInfo {
    path: string;
    /** 主版本号，如 8 / 17 / 21 */
    major: number;
    version: string;
    is64Bit: boolean;
    /** Java 进程实际报告的架构，如 x64 / x86 / arm64。 */
    architecture?: string;
    /** java.vendor / java.vm.vendor，无法读取时省略。 */
    vendor?: string;
    /** 来源：自动扫描 / 手动添加 */
    source?: 'auto' | 'manual';
    /** 自动发现入口，例如注册表、PATH、KAMUCL Runtime、本地磁盘。 */
    sourceDetail?: string;
}

// ---------------- 设置 ----------------
export type ThemeName =
    | 'blue-white'
    | 'black-orange'
    | 'white-pink'
    | 'black-pink'
    | 'custom'
    | 'transparent'
    | 'mist'
    | 'sand'
    | 'sakura'
    | 'indigo';

/** 现代界面支持的主题（瓷白为默认；transparent 是历史持久化 key，保留兼容） */
export const MODERN_THEME_KEYS = ['transparent', 'mist', 'sand', 'sakura', 'indigo'] as const;
export type ModernThemeName = (typeof MODERN_THEME_KEYS)[number];

export type BuiltinThemeName = Exclude<ThemeName, 'custom'>;

export type GameWindowMode = 'windowed' | 'maximized' | 'fullscreen' | 'launcher' | 'last';

export interface GameResolution {
    width: number;
    height: number;
    mode: GameWindowMode;
    /** 兼容 0.6.x 旧配置；保存时始终与 mode 同步。 */
    fullscreen: boolean;
}

/** 自定义主题：颜色实时生效；layout 字段仅用于兼容旧主题码与旧配置。 */
export interface CustomTheme {
    colors: {
        accent: string; // 主色调（按钮/选中/链接）
        bg: string; // 界面背景
        card: string; // 卡片背景
        text: string; // 主要文字
        textDim: string; // 次要文字
        border: string; // 边框
        sidebarBg: string; // 侧栏背景
        sidebarText: string; // 侧栏文字
        bannerText: string; // Banner 上的文字
    };
    layout: {
        sidebarWidth: number; // 侧栏宽度 px（200-300）
        bannerHeight: number; // 首页 Banner 高度 px（220-420）
        radius: number; // 全局圆角 px（0-24）
    };
}

export const DEFAULT_CUSTOM_THEME: CustomTheme = {
    colors: {
        accent: '#2563eb',
        bg: '#edf0f7',
        card: '#ffffff',
        text: '#1b2437',
        textDim: '#68718a',
        border: '#e1e6f0',
        sidebarBg: '#f5f7fb',
        sidebarText: '#1b2437',
        bannerText: '#ffffff'
    },
    layout: {
        sidebarWidth: 208,
        bannerHeight: 430,
        radius: 14
    }
};

/** 正式主题色板。所有主题共用同一套布局和玻璃材质，只改变配色与背景策略。 */
export const THEME_PRESETS: Record<
    BuiltinThemeName,
    { label: string; colors: CustomTheme['colors']; description: string }
> = {
    'blue-white': {
        label: '白蓝',
        description: '清爽明亮的蓝白玻璃界面',
        colors: {
            accent: '#2563eb',
            bg: '#edf0f7',
            card: '#ffffff',
            text: '#1b2437',
            textDim: '#68718a',
            border: '#d8dfec',
            sidebarBg: '#f5f7fb',
            sidebarText: '#536078',
            bannerText: '#ffffff'
        }
    },
    'black-orange': {
        label: '橙黑',
        description: '深色底与克制的暖橙强调色',
        colors: {
            accent: '#f97316',
            bg: '#0b0b0e',
            card: '#18181f',
            text: '#f4f2ee',
            textDim: '#aaa69f',
            border: '#35353f',
            sidebarBg: '#111116',
            sidebarText: '#aaa69f',
            bannerText: '#ffffff'
        }
    },
    'white-pink': {
        label: '粉白',
        description: '柔和浅色底与粉色强调色',
        colors: {
            accent: '#ec4899',
            bg: '#fdf2f8',
            card: '#ffffff',
            text: '#4a1d35',
            textDim: '#99657f',
            border: '#fbcfe8',
            sidebarBg: '#fce7f3',
            sidebarText: '#4a1d35',
            bannerText: '#ffffff'
        }
    },
    'black-pink': {
        label: '粉黑',
        description: '深色底与柔亮粉色强调色',
        colors: {
            accent: '#f472b6',
            bg: '#171019',
            card: '#211623',
            text: '#f5e8f2',
            textDim: '#a68ba3',
            border: '#3d2740',
            sidebarBg: '#1c1220',
            sidebarText: '#a68ba3',
            bannerText: '#ffffff'
        }
    },
    // Keep the persisted key so existing default-theme users migrate without losing customization.
    transparent: {
        label: '瓷白',
        description: '中性暖白底与绿色强调色',
        colors: {
            accent: '#2b8a57',
            bg: '#eef0ec',
            card: '#ffffff',
            text: '#171b19',
            textDim: '#5c6660',
            border: '#dfe3df',
            sidebarBg: '#f6f7f4',
            sidebarText: '#424c46',
            bannerText: '#ffffff'
        }
    },
    mist: {
        label: '雾蓝',
        description: '冷调浅蓝底与海蓝强调色',
        colors: {
            accent: '#2f6fb0',
            bg: '#e9eff5',
            card: '#ffffff',
            text: '#16202b',
            textDim: '#5f7083',
            border: '#d5dfe9',
            sidebarBg: '#f4f8fc',
            sidebarText: '#3e4d5c',
            bannerText: '#ffffff'
        }
    },
    sand: {
        label: '暖沙',
        description: '暖米色底与琥珀强调色',
        colors: {
            accent: '#b06a2c',
            bg: '#f2ede4',
            card: '#fffdf9',
            text: '#231c14',
            textDim: '#7a6c5c',
            border: '#e3d9ca',
            sidebarBg: '#faf6ef',
            sidebarText: '#52463a',
            bannerText: '#ffffff'
        }
    },
    sakura: {
        label: '樱粉',
        description: '浅粉底与玫红强调色',
        colors: {
            accent: '#c25c7c',
            bg: '#f6ecef',
            card: '#fffdfd',
            text: '#241a1e',
            textDim: '#7d6a71',
            border: '#ead6dd',
            sidebarBg: '#fcf5f7',
            sidebarText: '#55454b',
            bannerText: '#ffffff'
        }
    },
    indigo: {
        label: '靛青',
        description: '灰蓝底与靛蓝强调色',
        colors: {
            accent: '#4a5fb5',
            bg: '#eceef6',
            card: '#ffffff',
            text: '#1a1c2a',
            textDim: '#666d85',
            border: '#d9dcea',
            sidebarBg: '#f5f6fb',
            sidebarText: '#414659',
            bannerText: '#ffffff'
        }
    }
};

/** 兼容 0.6.x 与早期预设 key，未知值安全回退到图一默认主题。 */
export function normalizeThemeName(value: unknown): ThemeName {
    const aliases: Record<string, ThemeName> = {
        light: 'blue-white',
        dark: 'black-orange',
        'pink-white': 'white-pink',
        'pink-black': 'black-pink',
        personalized: 'custom'
    };
    const raw = typeof value === 'string' ? value : '';
    if (raw in aliases) return aliases[raw];
    if (
        raw === 'blue-white' ||
        raw === 'black-orange' ||
        raw === 'white-pink' ||
        raw === 'black-pink' ||
        raw === 'custom' ||
        raw === 'transparent'
    ) {
        return raw;
    }
    return 'transparent';
}

export interface VersionCategory {
    id: string;
    name: string;
}
export type VersionCategoryAction =
    | { type: 'create'; name: string }
    | { type: 'rename'; id: string; name: string }
    | { type: 'remove'; id: string }
    | { type: 'assign'; target: { id: string; folder: string }; categoryId: string };

/** 新 UI 个人偏好：底部栏页面、首页场景与命令面板开关 */
export interface UiPreferences {
    /** 底部栏显示的路由 key（默认五项），设置页可加任意页面 */
    dock?: string[];
    /** 首页主视觉场景（内置启动场景下标） */
    scene?: number;
    /** Ctrl+K 命令面板 */
    palette?: boolean;
}
export interface Settings {
    /** 开屏动画：默认保留像素碎块，gaze=可编辑的眼神与左上角归位。 */
    splashAnimation?: import('./gaze').SplashAnimationMode;
    splashGaze?: import('./gaze').GazeSettings;
    /** Fit the launcher to available desktop space only when explicitly enabled. */
    uiWindowAutoFit?: boolean;
    /** Explicit reduction is additive to the operating system preference; absent means follow system. */
    reduceMotion?: boolean;
    /** 最小化时自动整理内存（换出自身工作集 + 暂停 WebView2 渲染 + 释放可重建缓存）；缺省视为开启。 */
    memTrimOnMinimize?: boolean;
    /** Windows 专用：窗口失焦后仍保持 Acrylic 玻璃背景（不按系统省电策略退回纯色）；缺省关闭。 */
    keepGlassWhenUnfocused?: boolean;
    visualDesign?: import('./visualDesign').VisualDesign;
    gameDir: string;
    /** 游戏文件夹登记列表（每个文件夹独立 versions/；libraries/assets/runtimes 共享于默认文件夹） */
    folders: GameFolder[];
    /** 当前活动文件夹（新安装版本与常规寻址目标） */
    activeFolder: string;
    /** 指定 java 可执行文件路径；空字符串 = 自动 */
    javaPath: string;
    /** Java 自动管理：自动检测版本所需 Java，缺失时自动下载（默认开启） */
    javaAuto: boolean;
    /** 手动添加的 Java 路径（展示来源标注「手动」） */
    javaCustom: string[];
    /** 从扫描结果中隐藏的 Java 路径 */
    javaHidden: string[];
    memoryMB: number;
    /** 自动分配内存（推荐）：开启后按物理内存 25% 自动计算（2-8GB），忽略 memoryMB 手动值 */
    memoryAuto?: boolean;
    /** Windows only; default off. One working set pass per accepted launch. */
    memoryOrganizeBeforeLaunch?: boolean;
    jvmArgs: string;
    resolution: GameResolution;
    /** Windows: remember the last observed normal game client size on clean exit; default off. */
    rememberGameWindowSize?: boolean;
    /** 上一次游戏窗口关闭前观察到的客户端分辨率（无论是否开启自动记忆都会记录）。 */
    lastGameWindow?: { width: number; height: number; at?: string };
    mirror: 'official' | 'bmclapi';
    /** 跨所有任务的 HTTP 并发上限。 */
    downloadThreads: number;
    /** 合计限速（KiB/s），0 = 不限速。 */
    downloadSpeedKBps: number;
    /** 新版本安装后默认开启版本隔离（独立游戏目录），可在设置中关闭 */
    defaultIsolation: boolean;
    /** 微软登录用的 Azure 应用 client_id（device code flow） */
    msClientId: string;
    theme: ThemeName;
    /** theme === 'custom' 时使用的自定义配色与布局 */
    custom: CustomTheme;
    /** 禁用的功能模块 key（mods/packs/shaders/servers/skins/community），关闭后侧栏入口隐藏 */
    disabledFeatures: string[];
    /** 收藏的版本 id 列表（各列表置顶） */
    favoriteVersions: string[];
    favoriteInstanceOverrides?: Record<string, boolean>;
    /** User labels only; no instance directory is moved or removed. */
    versionCategories?: VersionCategory[];
    versionCategoryAssignments?: Record<string, string>;
    /** 首页布局：模块顺序与显隐（main=主列，side=右栏，数组顺序即渲染顺序） */
    homeLayout: HomeLayout;
    /** 新 UI 个人偏好 */
    ui?: UiPreferences;
    /** 背景自定义 */
    /** 开屏头像来源：default=内置图；account=当前登录账号皮肤；custom=自定义皮肤（splashFacePath） */
    splashFaceSource?: 'default' | 'account' | 'custom';
    /** 自定义开屏头像（已渲染成方块头）的受管文件路径 */
    splashFacePath?: string;
    /** 左上角图标来源：取值同 splashFaceSource */
    logoFaceSource?: 'default' | 'account' | 'custom';
    /** 自定义左上角图标（已渲染成方块头）的受管文件路径 */
    logoFacePath?: string;
    background: BackgroundSettings;
    /** 顶栏中间那行标语的文案；留空或缺失时用内置默认句 */
    topbarMotto?: string;
    /** 首页启动卡的全局默认缩略图（实例专属缩略图优先）。 */
    launchThumbnail: LaunchThumbnailSettings;
    /** Skin painter colors are local preferences; changing them does not edit the skin. */
    skinEditorPalette?: SkinEditorPaletteSettings;
    closeAfterLaunch: boolean;
    /** 默认按键同步：开启后启动任何版本时把启动器默认键位写入该实例 options.txt 的 key_* 项 */
    keySync?: boolean;
    resourcePackSync?: boolean;
    /** 正版登录使用系统代理：默认直连（安全优先）；直连微软端点失败时用户可开启（CONNECT 隧道+端到端 TLS 校验保持） */
    msUseProxy?: boolean;
    /** 配置格式版本：升级/回退后启动时检查，不兼容时迁移或提示重置，不得直接崩溃 */
    configVersion?: number;
    /** 跳过提示的版本号（该版本不再弹更新提示，直到更新的版本出现） */
    skipUpdateVersion?: string;
    /** 更新下载源：auto=GitHub 与 Gitee 竞速；github=仅 GitHub；gitee=仅 Gitee（旧值 direct/mirror 读取时按上述映射兼容） */
    updateSource?: 'auto' | 'github' | 'gitee';
    /** 内测群号覆盖（免打包临时改；默认取 shared/branding.ts 的 QQ_GROUP_NUMBER） */
    qqGroupNumber?: string;
    /**
     * @deprecated 已不再从设置页填写。
     * CurseForge API Key 现在只通过环境变量 `WUHUICL_CURSEFORGE_API_KEY`
     * 或构建期注入，源码与设置里不再保存 Key（避免公开凭据裸奔）。
     * 保留字段仅为读取旧配置不报错。
     */
    curseforgeApiKey?: string;
    /** 自动安装更新（默认开启）：发现新版本静默下载，启动器关闭时自动安装；关闭则弹窗询问 */
    autoUpdate?: boolean;
}

// ---------------- 启动器自更新 ----------------

/** GitHub Release 信息（检查/列表共用） */
export interface ReleaseInfo {
    /** 语义化版本号（tag 去前导 v） */
    version: string;
    /** 发布日期 ISO 串 */
    publishedAt: string;
    /** Release body（Markdown 原文，渲染端做轻量渲染） */
    body: string;
    /** 便携 exe 资产下载地址（空 = 该 Release 无可更新资产） */
    assetUrl: string;
    /** 资产文件大小（字节） */
    assetSize: number;
    /** 资产文件名（KAMUCL-x.y.z.exe） */
    assetName: string;
}

/** 更新检查结果 */
export interface UpdateCheckResult {
    /** ok=false 时 reason 仅记日志，不打扰用户 */
    ok: boolean;
    /** 是否有新版本 */
    hasUpdate: boolean;
    release?: ReleaseInfo;
    /** 命中限流/网络失败等原因（静默降级） */
    reason?: string;
    /** 结果来自缓存（离线/限流时的兜底展示） */
    fromCache?: boolean;
}

/** 更新状态记录（userData/update-state.json）：备份还原入口与失败提示的数据源 */
export interface UpdateStateInfo {
    /** 更新前版本 */
    from: string;
    /** 目标版本 */
    to: string;
    time: string;
    /** 备份的完整路径（启动器目录 KAMUCL-backup 下） */
    backupPath: string;
    /** 备份对应版本号 */
    backupVersion: string;
    /** 结果：applied=已替换待验证；ok=新版已确认存活 */
    result: 'applied' | 'ok';
}

/** 本地文件安装更新的校验结果 */
export interface LocalUpdateCheck {
    filePath: string;
    fileName: string;
    fileSize: number;
    /** 从文件名解析出的版本号（空 = 无法识别） */
    version: string;
    /** 版本是否 ≥ 当前版本（无法识别版本时为 false，由用户自担确认） */
    versionOk: boolean;
    /** SHA256 校验：match=与 Release 一致；mismatch=不一致；unknown=无法联网校验 */
    sha256: 'match' | 'mismatch' | 'unknown';
    detail?: string;
}

// ---------------- 首页布局 ----------------
export interface HomeModule {
    key: string;
    visible: boolean;
}

export interface HomeLayout {
    /** 主列模块（欢迎横幅/启动日志/最近游戏） */
    main: HomeModule[];
    /** 右栏模块（账户信息/系统信息/快速操作/作者卡片） */
    side: HomeModule[];
}

export const DEFAULT_HOME_LAYOUT: HomeLayout = {
    main: [
        { key: 'banner', visible: true },
        { key: 'logDrawer', visible: true },
        { key: 'recentGames', visible: true }
    ],
    side: [
        { key: 'accountCard', visible: true },
        { key: 'sysInfo', visible: true },
        { key: 'quickActions', visible: true },
        { key: 'authorCard', visible: true }
    ]
};

export const HOME_MODULE_LABELS: Record<string, string> = {
    banner: '欢迎横幅',
    logDrawer: '启动日志',
    recentGames: '最近游戏',
    accountCard: '账户信息',
    sysInfo: '系统信息',
    quickActions: '快速操作',
    authorCard: '作者卡片'
};

// ---------------- 背景 ----------------
export interface BackgroundSettings {
    /** none=默认透明/颜色 / color=纯色 / image=自定义图片 */
    mode: 'none' | 'color' | 'image';
    color: string;
    /** 图片路径（userData 内复制的文件名） */
    image: string;
    /** 多张背景图（自动切换用；为空时回退单张 image） */
    images?: string[];
    /** 切换策略：off=固定第一张 / order=按顺序 / random=随机；每次启动自动切换一张 */
    switchMode?: 'off' | 'order' | 'random';
    /** 运行中自动切换间隔秒数（默认 300） */
    switchIntervalSec?: number;
    /** 0-1 背景不透明度 */
    opacity: number;
    /** 0-40 模糊度 px */
    blur: number;
    /** fill=拉伸填充 / fit=完整适应 / crop=等比裁切 */
    fit: ImageFit;
}

export type ImageFit = 'fill' | 'fit' | 'crop';

/** 像素动画播放参数（launchThumbnail.animation）。 */
export interface HeroAnimationSettings {
    /** 场景时钟倍率：1=原速，0.5 慢速，上限 3。 */
    speed?: number;
    /** 每场景停留秒数（1..60，默认 9.5）。 */
    dwellSeconds?: number;
}

export interface LaunchThumbnailSettings {
    /** KAMUCL userData 受管资源路径；空字符串使用内置轮播。 */
    image: string;
    /** 背景类型：animation=像素动画场景（默认）；image=图片轮播（下方其余字段）。 */
    mode?: 'animation' | 'image';
    /** 像素动画播放参数。 */
    animation?: HeroAnimationSettings;
    /** Ordered managed carousel images; absent means migrate legacy `image`. */
    images?: string[];
    /** Mixed ordering: stable builtin:<id> keys and managed custom image paths. */
    order?: string[];
    /** Disabled slides remain in the managed image library until explicitly deleted. */
    disabled?: string[];
    /** Default/per-image dwell time, in seconds (1..120). */
    intervalSeconds?: number;
    durations?: Record<string, number>;
    /** Shuffle enabled slides without modifying the saved display order. */
    randomPlayback?: boolean;
    fit: ImageFit;
}

export interface SkinEditorPaletteSettings {
    custom: string[];
    recent: string[];
    color: string;
    alpha: number;
}

export const DEFAULT_BACKGROUND: BackgroundSettings = {
    mode: 'none',
    color: '#1b2437',
    image: '',
    opacity: 0.5,
    blur: 0,
    fit: 'crop'
};

/** 顶栏标语默认文案（设置里清空即回落这句） */
export const DEFAULT_TOPBAR_MOTTO = '尝试打造一个方便玩家高频使用的启动器';
/** 标语长度上限：顶栏是单行显示，过长会被容器裁掉，前端同样按此截断 */
export const MAX_TOPBAR_MOTTO_LENGTH = 40;

/** 规范化标语：去首尾空白、折叠换行、按上限截断；空值返回 DEFAULT_TOPBAR_MOTTO */
export function topbarMottoText(value?: string | null): string {
    const raw = (value ?? '').replace(/[\r\n\t]+/g, ' ').trim();
    if (!raw) return DEFAULT_TOPBAR_MOTTO;
    return [...raw].slice(0, MAX_TOPBAR_MOTTO_LENGTH).join('');
}

export const DEFAULT_LAUNCH_THUMBNAIL: LaunchThumbnailSettings = {
    image: '',
    mode: 'animation',
    fit: 'crop'
};

// ---------------- 首页启动卡像素动画（hero:frame） ----------------

/** hero:frame 请求：时钟由前端持有，后端是无状态渲染器。 */
export interface HeroFrameRequest {
    /** 场景 id（HERO_SCENES 注册表）；炉火带地标后缀，如 "hearth:mine"。 */
    scene: string;
    /** 场景时钟（秒）。 */
    age: number;
    columns: number;
    rows: number;
    /** 离场场景与转场进度（0..1，区块加载式过渡）。 */
    leaving?: { scene: string; age: number; progress: number };
    /** 世界已加载份额（<1 时其余为 void），启动进度联动用。 */
    reveal?: number;
    /** 前景常驻内容时整体压暗。 */
    dim?: boolean;
    /** 指针悬停开始游戏（0..1）。 */
    flare?: number;
}

/** hero:frame 响应：原始像素（网格分辨率 u32 流）与 HUD 读数。 */
export interface HeroFrameResponse {
    /** base64(u32 LE)：逐 texel 的 0xRRGGBB，行主序，共 columns×rows 个。 */
    bin: string;
    hud: string | null;
}

// ---------------- 皮肤/披风 ----------------
export type SkinVariant = 'classic' | 'slim';

export interface SkinInfo {
    variant: SkinVariant;
    url: string;
    state?: string;
    /** 主进程下载纹理转的 dataURL（前端渲染更稳，不受 CORS 影响） */
    dataUrl?: string;
    /** Public texture download/decoding failure, without credentials or URL details. */
    textureError?: string;
}

export interface CapeInfo {
    id: string;
    alias: string;
    active: boolean;
    url?: string;
    /** 披风纹理 dataURL */
    dataUrl?: string;
    textureError?: string;
}

/** 当前微软账号的皮肤档案 */
export interface ProfileSkins {
    username: string;
    skins: SkinInfo[];
    capes: CapeInfo[];
}

export interface SkinHistoryItem {
    id: string;
    variant: SkinVariant;
    time: number;
    /** 显示名（默认上传时的源文件名，可重命名） */
    name?: string;
    /** 内容哈希：重复上传同一皮肤只保留一条记录 */
    hash?: string;
}

export interface SkinHistoryEntry extends SkinHistoryItem {
    dataUrl: string;
}
export interface ParallelStage {
    id: string;
    /** Semantic child phase, so nested preparation does not hide Java→installer transitions. */
    stage?: string;
    label: string;
    text: string;
    progress: number;
    state: 'waiting' | 'running' | 'done';
    speed?: number;
    indeterminate?: boolean;
}
export interface ManualModpackFile {
    projectID: number;
    fileID: number;
    fileName: string;
    size: number;
    sha1: string;
}
export interface ManualModpackRequest {
    token: string;
    files: ManualModpackFile[];
}
export interface ProgressEvent {
    /** Optional renderer-generated correlation ID; separates simultaneous MOD dialogs. */
    operationId?: string;
    manualFiles?: ManualModpackRequest | null;
    /** Concurrent preparation lanes; absent once the task enters its final commit stage. */
    parallelStages?: ParallelStage[];
    /** 版本安装任务的原始 Minecraft 版本；列表按任务独立展示进度。 */
    versionId?: string;
    /** 当前阶段，如 'version-json' | 'client' | 'libraries' | 'assets' | 'java' | 'loader' */
    stage: string;
    /** 0-1 */
    progress: number;
    /** 跨阶段的任务总进度；由主进程稳定模型计算，存在时优先于 progress。 */
    overall?: number;
    /** 人类可读描述 */
    text: string;
    /** 字节/秒，可空 */
    speed?: number;
    /** 平滑后的剩余秒数；未知、暂停或速度不足时省略。 */
    etaSeconds?: number;
    /** 下载字节统计；总量未知时 bytesTotal 省略并设置 indeterminate。 */
    bytesDone?: number;
    bytesTotal?: number;
    indeterminate?: boolean;
    /** 当前下载源（BMCLAPI 镜像 / 官方源） */
    source?: string;
    /** 所属后台任务 id（任务中心按任务聚合；无 = 全局进度条） */
    taskId?: string;
    /** 任务展示名（随首条进度事件下发） */
    taskTitle?: string;
    /** 整合包导出完成时的结果（含落盘路径），仅导出任务末条事件带 */
    exportResult?: PackExportResult;
}

export interface CrashAnalysis {
    reasons: { title: string; details: string[] }[];
    /** 首要原因的拼合文案（title + details），空数组时为空串 */
    text: string;
}

/** 一条崩溃自愈修复建议（后端 crashfix 产出） */
export interface CrashFix {
    id: string;
    title: string;
    detail: string;
    /** 执行参数（如 memoryMB / name / slug / javaMajor） */
    payload: Record<string, unknown>;
    /** safe=只改配置且可还原；caution=会禁用 mod（文件名可还原） */
    risk: 'safe' | 'caution';
}

/** 启动前 Minecraft2Shell 风险检查；确认记录按 versionKey 独立保存。 */
export interface Minecraft2ShellStatus {
    versionKey: string;
    state: 'protected' | 'at-risk' | 'unknown';
    requiresConfirmation: boolean;
    acknowledged: boolean;
    title: string;
    message: string;
}

/** 已知恶意 Minecraft2Shell 字体家族特征告警；不是入侵确认或安全鉴定。 */
export interface Minecraft2ShellAlert {
    title: string;
    message: string;
    files?: string[];
}

export interface LaunchState {
    savedWindowSize?: {
        scope: 'global' | 'instance';
        previous: GameResolution;
        resolution: GameResolution;
    };
    launchId?: string;
    versionId?: string;
    folder?: string;
    status: 'launching' | 'waiting-window' | 'running' | 'exited' | 'error';
    text: string;
    code?: number;
    intentionalRestart?: boolean;
    intentionalStop?: boolean;
    /** 在启动准备阶段被用户取消（不是启动失败，也不弹失败窗口） */
    cancelledLaunch?: boolean;
    exitKind?: import('./gameExit').GameExitKind;
    /** 崩溃诊断结果（后端 crashanalyzer 产出；无诊断原因时不带此字段） */
    crashAnalysis?: CrashAnalysis | null;
    /** 可执行的修复建议（后端 crashfix 产出；无建议时不带此字段） */
    crashFixes?: CrashFix[] | null;
}

// ---------------- IPC 通道（invoke: 前端 await 调用） ----------------
export const IPC = {
    centerOverview: 'center:overview',
    centerWorlds: 'center:worlds',
    centerScreenshots: 'center:screenshots',
    centerBackups: 'center:backups',
    centerOperation: 'center:operation',
    centerDiagnose: 'center:diagnose',
    centerFile: 'center:file',
    centerSetNote: 'center:setNote', // (target, note) 写实例备注（version json note 字段）
    worldMapInfo: 'worldmap:info', // (instanceId, world) 世界元信息 + 各维度 region 清单
    worldMapRenderTile: 'worldmap:renderTile', // (instanceId, world, dimension, level, tx, tz) => { path } | { empty }
    exitHistoryList: 'exitHistory:list',
    exitHistoryAck: 'exitHistory:ack',
    exitHistoryClear: 'exitHistory:clear',
    // 设置
    settingsGet: 'settings:get',
    settingsSet: 'settings:set', // (patch: Partial<Settings>) => Settings
    appSystemInfo: 'app:systemInfo', // () => SystemInfo  真实物理内存等系统信息
    appSelectDir: 'app:selectDir', // () => string | null
    appSelectFile: 'app:selectFile', // () => string | null  选择整合包文件（.mrpack/.zip）
    // 插件系统（userData/plugins/<id>/{plugin.json,main.js}，JS 插件在页面上下文执行）
    pluginsList: 'plugins:list', // () => PluginInfo[]
    pluginsInstall: 'plugins:install', // () => PluginInfo[]  弹框选择 .js/文件夹后安装
    pluginsSetEnabled: 'plugins:setEnabled', // (id: string, enabled: boolean) => PluginInfo[]
    pluginsRemove: 'plugins:remove', // (id: string) => PluginInfo[]
    pluginsOpenDir: 'plugins:openDir', // () => void  打开插件目录
    appSelectFiles: 'app:selectFiles', // (filter: string[], 形如 ['模组|*.jar']) => string[]  多选文件，取消返回 []
    appearanceImportBackground: 'appearance:importBackground', // () => Settings | null  导入受管背景并保存
    appearanceImportBackgroundMulti: 'appearance:importBackgroundMulti', // () => Settings | null  多选导入背景图（自动切换用）
    appearanceResetBackground: 'appearance:resetBackground', // () => Settings  恢复默认并清理旧受管背景
    appearanceSaveFaceImage: 'appearance:saveFaceImage', // (dataUrl, slot: 'splash'|'logo') => string  保存渲染好的方块头
    appearanceResetFaceImage: 'appearance:resetFaceImage', // (slot) => null  删除自定义头图文件
    appearanceImportLaunchThumbnail: 'appearance:importLaunchThumbnail', // () => Settings | null
    heroFrame: 'hero:frame', // (HeroFrameRequest) => HeroFrameResponse  首页启动卡像素动画单帧渲染

    // 账号
    accountsList: 'accounts:list', // () => Account[]
    accountsAddOffline: 'accounts:addOffline', // (username: string) => Account
    accountsRemove: 'accounts:remove', // (id: string) => Account[]
    accountsSelect: 'accounts:select', // (id: string) => Account | null
    accountsSelected: 'accounts:selected', // () => Account | null
    accountsMsBegin: 'accounts:msBegin', // () => MsDeviceCodeInfo  开始 device code 流程
    accountsMsCancel: 'accounts:msCancel', // () => void
    accountsYggProviders: 'accounts:yggProviders', // () => YggdrasilProvider[]
    accountsYggProbe: 'accounts:yggProbe', // (YggdrasilProviderInput, allowInsecure?) => YggdrasilProviderCandidate
    accountsYggSaveProvider: 'accounts:yggSaveProvider', // (candidate, allowInsecure) => YggdrasilProvider[]
    accountsYggRemoveProvider: 'accounts:yggRemoveProvider', // (id) => YggdrasilProvider[]
    accountsYggLogin: 'accounts:yggLogin', // (providerId, identifier, password) => YggdrasilLoginResult
    accountsYggSelectProfile: 'accounts:yggSelectProfile', // (challengeId, profileId) => Account
    accountsYggRuntime: 'accounts:yggRuntime', // () => YggdrasilRuntimeInfo  下载/校验 authlib-injector
    accountsRefresh: 'accounts:refresh', // (id) => Account

    // 版本
    versionsCatalog: 'versions:catalog',
    versionsManifest: 'versions:manifest', // (refresh?: boolean) => RemoteVersion[]
    versionsInstalled: 'versions:installed', // () => InstalledVersion[]
    versionsInstall: 'versions:install', // (versionId: string, opts?: InstallOptions) => void
    versionsRemove: 'versions:remove', // (versionId: string) => void
    versionsRename: 'versions:rename', // (id: string, newName: string) => void  重命名实例（目录+json id 同步改）
    versionCategoriesUpdate: 'versions:categoriesUpdate', // (VersionCategoryAction) => Settings
    versionsCleanup: 'versions:cleanup', // (id: string) => boolean  清理安装失败残留目录

    // 游戏文件夹管理
    foldersList: 'folders:list', // () => { folders: GameFolder[]; active: string }
    foldersRemove: 'folders:remove', // (path: string) => GameFolder[]，只解除登记、绝不删除磁盘文件
    foldersRename: 'folders:rename', // (path: string, displayName: string) => GameFolder[]
    foldersSetDefault: 'folders:setDefault', // (path: string) => GameFolder[]
    foldersSetDownload: 'folders:setDownload', // (path: string) => GameFolder[]; register + select the default download root atomically
    foldersSetActive: 'folders:setActive', // (path: string) => void  切换活动文件夹（gameDir 跟随）
    foldersScan: 'folders:scan', // (path: string) => FolderScanResult
    foldersOpen: 'folders:open', // (path: string) => void
    foldersContextMenu: 'folders:contextMenu',

    // 联机 · VoxLink（Go 引擎源码级移植，主进程内运行）
    voxlinkStart: 'voxlink:start', // ({mode:'host'|'join', code?, roomName?, isPublic?}) => VoxLinkState
    voxlinkStop: 'voxlink:stop', // () => VoxLinkState
    voxlinkStatus: 'voxlink:status', // () => VoxLinkState
    voxlinkLobby: 'voxlink:lobby', // () => VoxLinkRoom[]
    voxlinkSettings: 'voxlink:settings', // (partial) => VoxLinkSettings
    voxlinkEvent: 'voxlink:event', // push: {type, data}
    voxlinkTryDirect: 'voxlink:tryDirect', // () => {ok, err?}  直连探测（app-desktop TryDirect）
    voxlinkUsePlayerRelay: 'voxlink:usePlayerRelay', // () => {ok, err?}  请求玩家中继（app-desktop UsePlayerRelay）

    // 联机 · 陶瓦联机（Terracotta 官方工具驱动）
    tcStart: 'tc:start', // ({mode:'host'|'join', code?, port?}) => TerracottaState
    tcStop: 'tc:stop', // () => TerracottaState
    tcStatus: 'tc:status', // () => TerracottaState
    tcEvent: 'tc:event', // push: {type:'log'|'ready'|'error'|'stopped', data}

    // 联机 · FRP（樱花穿透）
    frpStart: 'frp:start', // ({accessKey, tunnelId, localPort?}) => FrpState
    frpStop: 'frp:stop', // () => FrpState
    frpStatus: 'frp:status', // () => FrpState
    frpNodes: 'frp:nodes', // ({accessKey?, refresh?}) => FrpNodesResult（api.natfrp.com/v4 节点+隧道，缓存 10 分钟）
    frpEvent: 'frp:event', // push: {type:'log'|'ready'|'error'|'stopped', data}

    versionsSetJava: 'versions:setJava', // (id: string, javaPath: string) => void  版本独立指定 Java（空串恢复自动匹配）
    versionsSetResolution: 'versions:setResolution', // (id: string, resolution: GameResolution | null) => void  null = 跟随全局
    versionsSetOverrides: 'versions:setOverrides', // (id: string, patch: VersionOverridesPatch) => Json 实例级内存/JVM/窗口标题/自定义信息/额外游戏参数
    versionsSetIsolation: 'versions:setIsolation', // (versionId: string, isolated: boolean) => void  版本隔离开关；开启时把共享目录的存档/mods/配置等复制进版本独立目录（已存在项不覆盖）
    versionsIsolationPlan: 'versions:isolationPlan', // (versionId: string) => IsolationMigrationPlan

    versionsSetIcon: 'versions:setIcon', // (versionId: string, icon: string) => void  设置实例图标（'mob:<id>' / 'file:<文件名>' / '' 恢复默认）
    versionsUploadIcon: 'versions:uploadIcon', // (versionId: string) => string | null  弹窗选择图片并落地为自定义图标，返回新 icon 值（取消 = null）
    versionsUploadThumbnail: 'versions:uploadThumbnail', // (versionId: string) => string | null  导入实例专属首页缩略图
    versionsSetThumbnailFit: 'versions:setThumbnailFit', // (versionId: string, fit: ImageFit) => void
    versionsResetThumbnail: 'versions:resetThumbnail', // (versionId: string) => void
    loadersList: 'loaders:list', // (loader: LoaderName, mcVersion: string) => string[]
    fabricApiList: 'loaders:fabricApi', // (mcVersion: string) => FabricApiVersion[]

    // Java
    javaList: 'java:list', // () => JavaInfo[]（5 分钟缓存）
    javaRefresh: 'java:refresh', // (refresh?: boolean) => JavaInfo[]  后台全盘扫描；false 时可复用持久缓存
    javaAddCustom: 'java:addCustom', // (path: string) => void  手动添加（校验 java -version）
    javaPickAdd: 'java:pickAdd', // () => JavaInfo[] | null  文件选择器选 java.exe 并校验入库（取消 = null）
    javaHide: 'java:hide', // (path: string) => void  从列表隐藏
    javaCancelScan: 'java:cancelScan', // () => Promise<boolean>  等待全盘扫描后台任务确认退出

    // 游戏
    gameLaunch: 'game:launch', // (versionId: string, serverAddress?: string, folder?: string, createCommandWorld?: boolean) => void
    gameCheckMinecraft2Shell: 'game:checkMinecraft2Shell', // ({ id: string, folder?: string }) => Minecraft2ShellStatus
    gameAcknowledgeMinecraft2Shell: 'game:acknowledgeMinecraft2Shell', // ({ id: string, folder?: string }) => void
    gameConfirmMinecraft2Shell: 'game:confirmMinecraft2Shell', // ({ id: string, folder?: string }) => { confirmationToken: string } 单次短时效授权
    launchExportLogs: 'launch:exportLogs', // (versionId: string) => string | null  弹保存对话框导出启动失败日志包（取消 = null）
    gameRestart: 'game:restart',
    gameRestartCancel: 'game:restartCancel',
    gameKillAll: 'game:killAll', // () => { stopped: number, errors: string[] } 强制结束全部 Minecraft 进程

    // 服务器（SLP 协议 ping）
    serversList: 'servers:list', // () => ServerEntry[]
    serversAdd: 'servers:add', // (name: string, address: string) => ServerEntry[]
    serversEdit: 'servers:edit', // (id: string, name: string, address: string) => ServerEntry[]
    serversFavorite: 'servers:favorite',
    serversRemove: 'servers:remove', // (id: string) => ServerEntry[]
    launchShareMclogs: 'launch:shareMclogs', // (versionId, folder?) => { url, bytes }
    launchExportScript: 'game:exportScript', // (versionId, folder?) => 保存路径
    launchStatsHeatmap: 'launchStats:heatmap', // () => Record<'YYYY-MM-DD', number>
    serversPing: 'servers:ping', // (address: string) => ServerPingResult  6 秒超时
    serversBind: 'servers:bind', // (id: string, versionId: string, folder?: string) => ServerEntry[]  绑定/解绑具体实例
    serversSyncFromDat: 'servers:syncFromDat', // (versionId?: string, folder?: string) => ServerSyncResult
    serversPrepareLaunch: 'servers:prepareLaunch', // (id: string, versionId?: string, folder?: string) => ServerLaunchPreparation

    // MOD 拖入即装
    appearanceResetTheme: 'appearance:resetTheme',
    appearanceExportTheme: 'appearance:exportTheme',
    appearanceImportTheme: 'appearance:importTheme',
    modsIcons: 'mods:icons',
    // 目录作用域版本（聚合视图按行定位回具体实例目录；参数为绝对目录）
    modsIconsAt: 'mods:iconsAt',
    modsCatalogAt: 'mods:catalogAt',
    modsSetEnabledAt: 'mods:setEnabledAt',
    modsSetLockedAt: 'mods:setLockedAt',
    modsTargets: 'mods:targets', // Scan all registered folders; folder + id identify each target.
    modsParse: 'mods:parse', // (paths: string[]) => ModInfo[]  支持文件/文件夹路径，静默解析元数据
    modsPrepare: 'mods:prepare',
    modsCommit: 'mods:commit',
    modsDiscard: 'mods:discard',
    modsDuplicates: 'mods:duplicates', // (versionId: string) => ModDuplicateGroup[]  单版本查重
    modsCrossDuplicates: 'mods:crossDuplicates', // (versionIds: string[]) => ModCrossDuplicate[]  跨版本查重
    modsMigrationPlan: 'mods:migrationPlan',
    modsMigrationApply: 'mods:migrationApply',
    modsCheckUpdates: 'mods:checkUpdates', // (versionId: string, folder?: string, force?: boolean) => ModUpdateReport  按 sha1 反查 Modrinth 可更新项（结果缓存 6 小时）
    modsApplyUpdates: 'mods:applyUpdates', // (versionId: string, items: ModUpdateTarget[]) => { fileName, ok, error? }[]
    // 桥接 MOD 实时配置面板（游戏目录 .kamucl-bridge.json 发现 + token 校验，仅本机）
    bridgeStatus: 'bridge:status', // (versionId: string) => BridgeStatus
    bridgeManifest: 'bridge:manifest', // (versionId: string) => { protocol, params: BridgeParam[] }
    bridgeSet: 'bridge:set', // (versionId: string, id: string, value: unknown) => { ok, value?, notice?, error? }
    bridgeReset: 'bridge:reset', // (versionId: string, id?: string) => { ok, error? }
    bridgeInstall: 'bridge:install', // (versionId: string) => { ok, already?, error? }  内置桥接 MOD 装入实例 mods
    bridgeInstalled: 'bridge:installed', // (versionId: string) => boolean

    // 整合包
    importProbe: 'import:probe', // (inputPath: string) => ImportProbeResult
    modpackProbe: 'modpack:probe', // (filePath: string) => ModpackInfo  只解析不安装
    modpackSupplyFiles: 'modpack:supplyFiles',
    modpackOpenFile: 'modpack:openFile',
    modpackInstall: 'modpack:install', // (filePath: string, opts?: ModpackInstallRequest) => void  异步：进度走 event:progress，完成走 event:installDone
    // 整合包导出
    packExport: 'pack:export', // (versionId, folder, opts: PackExportRequest) => void  后台任务：进度走 event:progress，完成走 event:taskDone
    packExportFormats: 'pack:exportFormats', // () => PackExportFormats
    packExportPreview: 'pack:exportPreview', // (versionId, folder) => PackExportPreview 导出内容预览（文件数/文件名）

    // 世界存档拖拽导入
    worldProbe: 'world:probe', // (path: string) => WorldImportInfo | null
    worldImport: 'world:import', // (path: string, options: WorldImportOptions) => WorldImportResult

    // 社区资源
    communitySearch: 'community:search', // (q: CommunityQuery) => CommunitySearchPage
    communityProject: 'community:project', // (source, projectId, kind: 'mod') => CommunityModProject  校验来源与项目类型
    communityFiles: 'community:files', // (source: 'modrinth'|'curseforge', projectId: string) => CommunityFile[]
    communityDownload: 'community:download', // (file: CommunityFile, target: { versionId: string; kind: CommunityKind }) => string  同步下载完成返回保存路径；kind=modpack 时下载后自动进入整合包安装流程
    communityMcmod: 'community:mcmod', // ({ keyword: string }) => { hits: { wikiId: string; title: string; zh: string; en: string; url: string }[]; keyword: string }  MC 百科精确检索
    communitySuggest: 'community:suggest', // ({ keyword: string, kind: CommunityKind }) => { suggestions: CommunitySuggestion[] }  输入联想（纯本地词典/别名）

    tasksCancel: 'tasks:cancel', // (taskId: string) => Promise<boolean>  底层退出并清理完成后才返回
    tasksPause: 'tasks:pause', // (taskId: string) => boolean
    tasksResume: 'tasks:resume', // (taskId: string) => boolean

    // 皮肤/披风；离线 PNG 仅保存到当前本机账号
    skinProfile: 'skin:profile', // () => ProfileSkins  拉取当前账号皮肤/披风档案
    skinPreview: 'skin:preview', // (filePath: string) => { dataUrl: string }
    skinUpload: 'skin:upload', // (filePath: string, variant: SkinVariant) => ProfileSkins  上传并返回最新档案
    skinOfflineApply: 'skin:offlineApply', // (filePath, variant, capturedAccountId) => ProfileSkins
    skinOfflineReset: 'skin:offlineReset', // (capturedAccountId) => ProfileSkins
    skinCape: 'skin:cape', // (capeId: string | null) => ProfileSkins  激活/卸下披风
    skinHistory: 'skin:history', // () => SkinHistoryEntry[]  历史皮肤（含 dataUrl 缩略）
    skinHistoryDelete: 'skin:historyDelete', // (id: string) => SkinHistoryEntry[]
    skinHistoryRename: 'skin:historyRename', // (id: string, name: string) => SkinHistoryEntry[]  重命名显示名
    skinUploadHistory: 'skin:uploadHistory', // (id: string) => ProfileSkins  用历史记录快速换回
    skinAvatar: 'skin:avatar', // (accountId?) => string | null  账户缓存中的完整皮肤 dataURL，renderer 统一裁剪头部

    // 文件/目录（rel 为相对游戏目录的子目录：'mods' | 'resourcepacks' | 'shaderpacks' | ''）
    appOpenDir: 'app:openDir', // (rel?: string) => void  用系统资源管理器打开目录
    appOpenUrl: 'app:openUrl', // (url: string) => void  用系统默认浏览器打开 http(s) 外链（window.open 在 WebView2 不可靠）
    fsImportResources: 'fs:importResources',
    fsList: 'fs:list', // (rel: string) => FsEntry[]
    // (rel, folder?) => {entries: FsEntry[], instances, warnings} —— 「版本文件夹内的所有」聚合视图
    fsListAggregate: 'fs:listAggregate',
    fsPath: 'fs:path', // (rel: string, folder?: string) => string; backend-resolved native path
    fsRemove: 'fs:remove', // (rel: string, name: string) => FsEntry[]
    fsToggleDisable: 'fs:toggleDisable', // (rel: string, name: string) => FsEntry[] —— 模组禁用/启用（.jar ↔ .jar.disabled）

    // 启动器自更新与版本回退
    updateCheck: 'update:check', // (force?: boolean) => UpdateCheckResult  启动自动检查+设置页手动检查
    updateSkip: 'update:skip', // (version: string) => void  跳过此版本（下下个版本再提示）
    updateStart: 'update:start', // (release: ReleaseInfo, mode: 'upgrade'|'rollback') => { taskId: string }  后台下载更新包
    updateApply: 'update:apply', // (release: ReleaseInfo) => void  校验→备份→替换→重启（下载完成后调用）
    updateListReleases: 'update:listReleases', // () => ReleaseInfo[]  版本回退候选列表
    updateGetState: 'update:getState', // () => UpdateStateInfo | null  备份还原入口数据源
    updateRestoreBackup: 'update:restoreBackup', // () => void  还原到更新前的版本并重启
    updatePickLocalFile: 'update:pickLocalFile', // () => LocalUpdateCheck | null  选择本地安装包并校验
    updateApplyLocal: 'update:applyLocal', // (check: LocalUpdateCheck) => void  本地包走相同备份-替换-重启
    updateGetConfigStatus: 'update:getConfigStatus', // () => { configVersion: number; current: number; mismatch: 'newer' | null }
    updateResetSettings: 'update:resetSettings', // () => void  配置不兼容时重置设置（先备份原文件）
    updateGetPending: 'update:getPending', // () => { release: ReleaseInfo; file: string } | null  已就绪待安装
    updateApplyPending: 'update:applyPending' // () => void  立即安装已就绪的更新并重启
} as const;

export interface FsEntry {
    name: string;
    size: number;
    isDir: boolean;
    mtime: number;
}

// ---------------- IPC 事件（主进程 -> 前端，on 订阅） ----------------
export const IPC_EVENT = {
    progress: 'event:progress', // (e: ProgressEvent)
    launchLog: 'event:launchLog', // (line: string)
    launchState: 'event:launchState', // (s: LaunchState)
    minecraft2ShellAlert: 'event:minecraft2ShellAlert', // (a: Minecraft2ShellAlert)  仅提示已知恶意字体家族特征，不自动处置文件
    msLoginDone: 'event:msLoginDone', // (account: Account | null)  null = 失败/取消
    installDone: 'event:installDone', // (r: { versionId: string; installedId?: string; ok: boolean; error?: string; taskId?: string; cancelled?: boolean; stage?: string })  installedId = 实际实例 id（含加载器后缀，成功时存在）；stage = 失败阶段；cancelled = 用户取消
    taskDone: 'event:taskDone', // (r: { taskId: string; ok: boolean; error?: string; cancelled?: boolean; stage?: string })  所有后台任务（含普通资源下载）的统一完成通知
    gameDirDone: 'event:gameDirDone', // (r: { ok: boolean; error?: string; gameDir?: string })  目录迁移结束（配置已切换/失败已回滚）
    updatePrompt: 'event:updatePrompt', // (r: ReleaseInfo)  启动自动检查发现新版本 → 弹窗
    updateSlowHint: 'event:updateSlowHint', // (r: { taskId: string })  更新下载连续 30s 低于 100KB/s → 进度界面内嵌提示一次
    updateReady: 'event:updateReady' // (r: { version: string })  更新已下载校验就绪，关闭启动器时自动安装
} as const;

/**
 * 默认微软登录 client_id：Prism Launcher 注册的公开 Azure 应用，
 * 已在 consumers 租户实测支持 device code 流程；可在设置中替换为自注册应用
 */
export const DEFAULT_MS_CLIENT_ID = 'e692df62-9c0e-497f-99ae-749e26537817';

// ---------------- 社区资源 ----------------
export type CommunityKind = 'mod' | 'modpack' | 'resourcepack' | 'shader' | 'datapack';
export type CommunitySource = 'modrinth' | 'curseforge';

export interface CommunityQuery {
    keyword: string;
    kind: CommunityKind;
    source: 'all' | CommunitySource;
    mcVersion?: string;
    loader?: LoaderName | '';
    /** 分类标签，PCL 口径 "CF categoryId/Modrinth slug"（如 "412/technology"，任一侧可空） */
    category?: string;
    /** 排序：相关度（默认）/ 最多下载 / 最新发布 / 最近更新 */
    sort?: 'relevance' | 'downloads' | 'newest' | 'updated';
    /** 分页偏移 */
    offset: number;
    limit: number;
}

export interface CommunityResult {
    source: CommunitySource;
    projectId: string;
    slug: string;
    title: string;
    /** 源站原始名称，不包含启动器追加的中文译名。 */
    originalTitle?: string;
    /** mcmod.cn class 页 id（>0 时百科链接直达 class/{id}.html，0/缺省 = 无） */
    mcmodId?: number;
    author: string;
    description: string;
    iconUrl: string;
    downloads: number;
    updatedAt: string;
    categories: string[];
}

/** 输入联想项（community:suggest，纯本地词典/别名，零网络） */
export interface CommunitySuggestion {
    /** 主文案：中文名或别名 */
    label: string;
    /** 副文案：英文原名（缩写） */
    sublabel: string;
    /** mcmod.cn class 页 id（有则联想可直接跳百科详情） */
    mcmodId?: number;
}

/** An identity can open download/metadata without inventing absent search metrics. */
export type CommunityProjectReference = Pick<CommunityResult, 'source' | 'projectId' | 'title'> &
    Partial<Pick<CommunityResult, 'slug' | 'originalTitle' | 'iconUrl' | 'mcmodId'>>;
export interface CommunityModProject extends CommunityProjectReference {
    kind: 'mod';
    iconUrl?: string;
    description?: string;
    author?: string;
    license?: string;
    categories: string[];
    downloads?: number;
    followers?: number;
    updatedAt?: string;
    webpage?: string;
}

export interface CommunitySearchPage {
    items: CommunityResult[];
    total: number;
    offset: number;
    limit: number;
    warnings?: string[];
}

export interface CommunityFile {
    source?: CommunitySource;
    projectId?: string;
    dependencies?: CommunityDependency[];
    fileId: string;
    fileName: string;
    version: string;
    url: string;
    sha1?: string;
    size: number;
    releaseType: 'release' | 'beta' | 'alpha';
    gameVersions: string[];
    loaders: string[];
    date: string;
}

export interface CommunityDependency {
    projectId?: string;
    fileId?: string;
    required: boolean;
}

export interface ModRequirement {
    id: string;
    range: string;
}

export interface ModInstallPlan {
    id: string;
    target: InstalledVersion;
    files: Array<{
        name: string;
        version: string;
        dependency: boolean;
        fileName: string;
        source?: CommunitySource;
        projectId?: string;
    }>;
    missing: string[];
    warnings: string[];
}

/** 整合包格式（导入探测与导出共用一套 id） */
export type ModpackFormat =
    | 'mrpack'
    | 'curseforge'
    | 'multimc'
    | 'mcbbs'
    | 'hmcl'
    | 'server'
    | 'fullpack';

/** 整合包探测信息 */
export interface ModpackInfo {
    format: ModpackFormat;
    /** 包内声明的名称 */
    innerName: string;
    /** 压缩包文件名（去扩展名） */
    fileName: string;
    version: string;
    mcVersion: string;
    loader?: LoaderName;
    loaderVersion?: string;
    fileCount: number;
    downloadBytes: number;
    hasOverrides: boolean;
    hasClientOverrides: boolean;
    /** 包内 overrides 含 options.txt（作者预设键位/设置） */
    hasPresetKeys?: boolean;
    existingInstances: Array<{
        id: string;
        folder: string;
        sameNormalizedName: boolean;
        samePackVersion: boolean;
    }>;
}

/**
 * 导入现在全程后台：探测完成即开装，没有确认页。
 * 保留这个类型给「社区下载 → 安装」链路（那边仍需显式传 targetFolder）。
 */
export type ModpackConflictAction = 'rename' | 'new' | 'update' | 'overwrite';

export interface ModpackInstallRequest {
    nameSource?: 'file' | 'inner';
    instanceName?: string;
    targetFolder?: string;
    conflictAction?: ModpackConflictAction;
    existingId?: string;
    /** 更新/覆盖涉及既有实例时，必须由确认页显式置 true。 */
    confirmReplace?: boolean;
    /** 导入时用启动器默认键位替换整合包 options.txt 中的 key_* 预设（默认关闭=保留作者预设） */
    keySyncOverride?: boolean;
}

// ---------------- 整合包导出 ----------------

/** 导出格式 id（与后端 packexport::supported_formats 对称） */
export type PackExportFormat = 'mrpack' | 'curseforge' | 'multimc' | 'mcbbs' | 'local';

/** 一类可勾选的导出内容（PCL ExportOption 规则的简化模型，语义为后写覆盖先写） */
export interface ExportCategory {
    id: string;
    /** 界面显示名（中文，由后端给出，避免前端另维护一份映射） */
    label: string;
    defaultOn: boolean;
    include: string[];
    exclude: string[];
}

export interface PackExportCategoryPreview {
    count: number;
    files: string[];
}

export interface PackExportPreview {
    categories: Record<string, PackExportCategoryPreview>;
}

export interface PackExportFormats {
    formats: Array<{ id: PackExportFormat; ext: string; default: boolean }>;
    categories: ExportCategory[];
    defaultCategories: string[];
}

export interface PackExportRequest {
    format: PackExportFormat;
    name?: string;
    version?: string;
    summary?: string;
    destPath?: string;
    /** 未指定则用默认勾选集 */
    categories?: string[];
}

export interface PackExportResult {
    format: PackExportFormat;
    listed: number;
    overrides: number;
    path: string;
}

export type WorldVersionConfidence = 'exact' | 'approximate' | 'unknown';

export interface WorldResourcePackInfo {
    /** 相对于拖入目录或压缩包根的安全标识。 */
    id: string;
    name: string;
}

export interface WorldCandidateInfo {
    /** 相对于拖入目录或压缩包根的世界根；“.” 表示根目录。 */
    id: string;
    worldName: string;
    dataVersion?: number;
    minecraftVersion?: string;
    versionConfidence: WorldVersionConfidence;
    gameMode?: '生存' | '创造' | '冒险' | '旁观';
    hardcore: boolean;
    datapackCount: number;
    resourcePacks: WorldResourcePackInfo[];
    hasWorldResourcePack: boolean;
    modEvidence: string[];
    loader?: LoaderName;
    loaderConfidence?: 'metadata' | 'inferred';
    fileCount: number;
    totalBytes: number;
}

export interface WorldImportInfo {
    sourcePath: string;
    sourceType: 'folder' | 'zip';
    candidates: WorldCandidateInfo[];
    warnings: string[];
}

export type ImportProbeResult =
    | { kind: 'modpack'; info: ModpackInfo }
    | { kind: 'world'; info: WorldImportInfo }
    | { kind: 'mod' }
    | { kind: 'unsupported'; message: string };

export interface WorldImportOptions {
    candidateId: string;
    worldName: string;
    targetFolder: string;
    targetVersionId?: string;
    newInstance?: {
        minecraftVersion: string;
        instanceName: string;
        loader?: LoaderName;
        loaderVersion?: string;
    };
    allowVersionMismatch?: boolean;
}

export interface WorldImportResult {
    versionId: string;
    worldName: string;
    worldDirectory: string;
    installedResourcePacks: string[];
    createdInstance: boolean;
}

// ---------------- 服务器 ----------------
export interface ServerEntry {
    favorite?: boolean;
    id: string;
    name: string;
    /** 交给 Minecraft 的规范化地址（默认端口省略）。 */
    address: string;
    /** 用于去重的 host:port；IPv6 host 带方括号。 */
    normalizedAddress?: string;
    host?: string;
    port?: number;
    /** 绑定的实例 id；folder 一起构成唯一实例引用。 */
    versionId?: string;
    folder?: string;
    minecraftVersion?: string;
    loader?: LoaderName;
    loaderVersion?: string;
    /** KAMUCL 一键启动该条目的时间；servers.dat 本身不包含游玩时间。 */
    lastUsedAt?: string;
    lastSeenAt?: string;
    source?: 'launcher' | 'minecraft';
    /** 多个非隔离实例共用同一 servers.dat 时只能确定的候选实例。 */
    candidateVersionIds?: string[];
    /** 仅用于稳定区分不同共享目录中的未绑定记录，不在 UI 展示完整路径。 */
    sourceGameDirectory?: string;
}

export interface ServerSyncResult {
    list: ServerEntry[];
    targets: InstalledVersion[];
    added: number;
    updated: number;
    errors: string[];
}

export interface ServerLaunchPreparation {
    serverId: string;
    versionId: string;
    folder: string;
    address: string;
    minecraftVersion: string;
    loader?: LoaderName;
    loaderVersion?: string;
    /** false 时仅启动正确实例，由玩家在多人游戏菜单中选择服务器。 */
    directJoin: boolean;
}

// ---------------- MOD 拖入即装 ----------------
/** 单个 MOD 文件的元数据解析结果 */
export interface ModInfo {
    /** jar 文件绝对路径 */
    filePath: string;
    fileName: string;
    /** 解析出的 mod id（失败为空） */
    id: string;
    /** 展示名 */
    name: string;
    /** MOD 版本号 */
    version: string;
    /** 所属加载器 */
    loader: LoaderName | null;
    /** 支持的 MC 版本范围原文（如 [1.20,) / 1.20.1） */
    mcRange: string;
    /** 要求的加载器版本范围原文（如 >=0.15.0 / [65.0,)） */
    loaderRange?: string;
    /** 前置依赖 mod id 列表 */
    dependencies: string[];
    requirements?: ModRequirement[];
    /** Actual JVM dependency/features from enabled JARs, including bundled mods. */
    javaRequirements?: Array<{
        loader: LoaderName;
        range: string;
        source: string;
        exclude?: boolean;
    }>;
    /** Multi-loader jars may contain several independent metadata descriptors. */
    variants?: Array<{
        loader: LoaderName;
        mcRange: string;
        loaderRange?: string;
        requirements?: ModRequirement[];
    }>;
    provides?: Array<{ id: string; version: string }>;
    /** 图标 dataURL（jar 内嵌图标） */
    iconDataUrl?: string;
    /** 解析失败原因（非 MOD/损坏时存在） */
    error?: string;
}

export interface ModInstallResult {
    fileName: string;
    ok: boolean;
    message: string;
}

/** 单版本重复 MOD 组（同 mod id 多文件共存） */
export interface ModDuplicateGroup {
    modId: string;
    name: string;
    files: Array<{
        fileName: string;
        version: string;
        /** 排序后的最新版（默认保留） */ latest: boolean;
    }>;
}

/** 跨版本重复：同一 mod id 同时存在于多个版本 */
export interface ModCrossDuplicate {
    modId: string;
    name: string;
    /** 出现该 MOD 的版本列表（版本 id + 文件名） */
    presentIn: Array<{ versionId: string; fileName: string }>;
}

/** MOD 更新检测：单个已安装 MOD 的检测结果 */
export interface ModUpdateEntry {
    fileName: string;
    name: string;
    modId: string;
    currentVersion: string;
    sha1: string;
    /** null = 未在 Modrinth 匹配到来源（可能来自 CurseForge 或手动安装） */
    source: 'modrinth' | null;
    /** 识别到的来源工程 id（「查看更新日志」与按身份切换版本用） */
    projectId?: string | null;
    /** 该工程的更新日志地址（识别到来源时才有） */
    changelogUrl?: string | null;
    alreadyLatest: boolean;
    update: null | {
        projectId: string;
        versionId: string;
        versionNumber: string;
        fileName: string;
        url: string;
        sha1?: string;
        size?: number;
    };
}

export interface ModUpdateReport {
    mcVersion: string;
    loader: string;
    entries: ModUpdateEntry[];
    /** true = 本次联网失败，entries 里是缓存里的旧结论 */
    stale?: boolean;
    /** 联网失败文案（静默提示用，不等同整页报错） */
    error?: string;
}

/** 应用更新的单项：旧文件 + 新文件下载信息 */
export interface ModUpdateTarget {
    oldSha1?: string;
    fileName: string;
    url: string;
    targetName: string;
    sha1?: string;
    size?: number;
}

/** 插件信息（plugin.json 元数据 + 启用状态） */
export interface PluginInfo {
    id: string;
    name: string;
    version: string;
    author: string;
    description: string;
    enabled: boolean;
    hasCode: boolean;
}

/** 桥接 MOD 连接状态 */
export interface BridgeStatus {
    connected: boolean;
    reason?: string;
    modVersion?: string;
    protocol?: number;
}

/** 桥接 MOD 参数定义（MOD 声明元数据，面板自动生成控件） */
export interface BridgeParam {
    id: string;
    modId: string;
    label: string;
    description: string;
    group: string;
    kind: 'SWITCH' | 'SLIDER' | 'TEXT' | 'SELECT';
    apply: 'INSTANT' | 'RELOAD_RESOURCES' | 'REJOIN_WORLD' | 'RESTART_GAME';
    scope: 'CLIENT' | 'SERVER';
    defaultValue: unknown;
    value: unknown;
    min?: number;
    max?: number;
    step?: number;
    options?: string[];
    visible: boolean;
}

export interface ServerPingResult {
    online: boolean;
    /** 在线/上限，如 "12/100" */
    players: string;
    /** MOTD 纯文本（去格式化码） */
    motd: string;
    version: string;
    /** 服务器真实头像（SLP favicon 的 data URL；离线/无图标为空） */
    favicon?: string;
    latencyMs: number;
}

export interface SystemInfo extends Partial<import('./platform').PlatformInfo> {
    credentialStorage?: { persistent: boolean; sessionOnly: boolean; message: string };
    /** macOS 系统辅助功能“降低透明度”；仅用于说明，不修改系统偏好。 */
    reducedTransparency?: boolean;
    /** 物理内存总量（MB，向下取整） */
    totalMemMB: number;
    /** 当前空闲物理内存（MB，向下取整；随系统实时波动） */
    freeMemMB: number;
}
