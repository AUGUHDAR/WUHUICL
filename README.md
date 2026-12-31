<div align="center">

<img src=".github/assets/banner.jpg" alt="WUHUICL" width="100%" />

# WUHUICL

**轻一点、好看一点的 Minecraft 启动器**

[![license](https://img.shields.io/badge/license-GPL--3.0--or--later-green)](LICENSE)
[![release](https://img.shields.io/github/v/release/AUGUHDAR/WUHUICL)](https://github.com/AUGUHDAR/WUHUICL/releases)
![platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-4c8dd6)
![stack](https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%202%20%2B%20Vue%203-2b8a57)

</div>

> **NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**
>
> 非官方 Minecraft 产品，未获 Mojang 或 Microsoft 认可，与二者无关联。Minecraft 是 Mojang / Microsoft 的商标。
>
> 本项目由物晖一人维护，功能与稳定性不作保证；遇到问题欢迎开 issue 或在群里反馈。

## 这是什么

WUHUICL 是 [KAMUCL](https://github.com/kamubaba-i/KAMUCL) 的社区版，用 **Rust + Tauri 2 + Vue 3** 重写。

原版开着太占地方，压一压是起点；这里还重新做了整套现代界面：底部 Dock 统一导航，从 960×620 到 1920×1080 保持同一套间距与操作语言，五套主题随便换。装版本、管实例、找资源、换皮肤、联机开玩，日常要干的活都在一个窗口里完成。

## 能做什么

### 版本、实例与启动

- 安装与管理原版、Fabric、Forge、NeoForge、Quilt 以及整合包；支持多游戏文件夹、实例隔离、真实版本图标与备注。
- 每个版本单独设置：内存、JVM 参数、窗口标题、窗口大小与窗口模式（含「上次关闭游戏时的窗口大小」）、额外游戏参数。
- PCL 式内存滑块与内存条：档位随本机物理内存自动变化，分配超过当前可用内存时按可用值截断并高亮提示。
- 启动按钮全状态：`启动` → `补全` → `启动中` → `等待窗口` → `运行中`，退出后自动恢复；支持同时启动多个实例，以及一键强制结束全部 Minecraft 进程。
- 导出整合包支持 5 种格式，打包内容用树状清单勾选，和 PCL 的操作习惯对齐。
- 启动时先显示启动器框架，再把品牌、搜索、卡片、启动键逐块放进最终位置；3D 皮肤位读取玩家真实皮肤与披风，用像素方块从脚底一层层搭到头顶。

### 资源与社区

- 模组、资源包、光影、录像、截图、投影统一管理：按实例隔离或跨实例聚合，真实图标，支持按钮与拖放导入。
- PCL 式无复选框多选：点整行即选中，按住上下滑动连续多选，底部浮出批量操作条（启用/禁用/删除）。
- 模组中文名对照、后台更新检测；隔离实例按自己的目录读取资源。
- 社区资源接入 **Modrinth** 与 **CurseForge**：本地缓存秒开再静默刷新、切换分类立即清空并显示骨架屏、滚到底自动加载下一页、居中详情弹窗与按版本/加载器筛选文件。
- **检索增强**：离线 MC 百科词典（约 2.8 万条模组、1400 条整合包），中文名、常用别名、缩写和英文名都能模糊匹配；输入框弹出本地联想（方向键选择、回车采用），中文停顿自动搜索；支持 27 类分类筛选与「最近更新」排序；命中词典时在结果上方标出关联的英文原名并按词典锚点优先重排，详情页可直达 MC 百科对应条目。

### 皮肤、联机与工具

- 实时 3D 皮肤与披风预览、经典/纤细模型切换、皮肤编辑器（正面、背面、左侧、右侧、俯视、仰视与恢复视角）、历史皮肤回退；首页和账号列表显示玩家皮肤头像。
- 联机入口：VoxLink 房间码为主，FRP 内网穿透和陶瓦通道作为备选。
- 投影 3D 工坊：支持 litematic / schematic / schem 等轴测缩略预览与 Y 轴切层；另有种子地图、世界地图、录像与截图管理。
- 设置里带反馈中心、居中双栏更新日志与内置自更新。

### 界面与动效

- 全站自绘控件：自绘下拉、可输入 + 下拉的版本复合筛选、统一二次确认弹窗与圆角柔光环焦点态，不再弹浏览器原生下拉框。
- 底部 Dock 切换页面，高亮胶囊跟随当前页滑动；按钮按压回弹、列表错峰入场与同元素页面切换。
- 五套内置主题：**瓷白、雾蓝、暖沙、樱粉、靛青**；内置「减少动态效果」开关。

## 界面

<img src=".github/assets/home.jpg" alt="WUHUICL 首页" width="100%" />

首页：当前版本大图、继续玩、实时 3D 皮肤卡与底部 Dock。

<table>
<tr>
<td width="50%"><img src=".github/assets/mods.jpg" alt="模组管理" width="100%" /></td>
<td width="50%"><img src=".github/assets/skins.jpg" alt="皮肤页" width="100%" /></td>
</tr>
<tr>
<td align="center">模组管理：点击/拖拽多选，开关与更新检测</td>
<td align="center">皮肤页：实时 3D 预览、披风与历史皮肤</td>
</tr>
</table>

社区资源与检索增强：

<table>
<tr>
<td width="50%"><img src=".github/assets/community-suggest.jpg" alt="社区检索输入联想" width="100%" /></td>
<td width="50%"><img src=".github/assets/community.jpg" alt="社区检索增强结果" width="100%" /></td>
</tr>
<tr>
<td align="center">输入中文名弹出离线百科词典联想</td>
<td align="center">词典桥接英文原名，按相关度重排并标出「检索增强」</td>
</tr>
</table>

## 下载

| 渠道 | 地址 |
| --- | --- |
| GitHub Releases | <https://github.com/AUGUHDAR/WUHUICL/releases> |
| Gitee | <https://gitee.com/AUGUHDAR/WUHUICL> |
| QQ 群 `1045554684` | [入群链接](https://qm.qq.com/cgi-bin/qm/qr?k=DPtuiKA-iNNM41kEjsEZNxBWUm8iYeTE&jump_from=webapi&authKey=agi9ZieszTBXoQNO6wNb4D/hmTY6rmi2yAdvEubPQoq2tz4cPi1XI/DNUMoaxyWj)，群文件里有同一份包 |

三个渠道是同一份文件，国内从 Gitee 或群里下更快。Release 里同时提供 SHA-256 校验文件：

```powershell
Get-FileHash .\WUHUICL-1.0.4-x64.exe -Algorithm SHA256
```

## 运行

双击 exe 就能用，不需要安装，也不要管理员权限；不想用了直接删掉 exe。

- Windows 10 缺少 WebView2 运行时会打不开，启动器会提示去安装。
- 没有代码签名，SmartScreen 拦截时点 **更多信息 → 仍要运行**。

数据目录与原版 KAMUCL 分开，两个启动器可以放在同一台机器上：

```
%APPDATA%\com.wuhuicl.app     设置、账号、日志
%APPDATA%\.wuhuicl            默认游戏目录
```

## 平台支持

- **Windows**：第一等公民，便携 exe，全功能。
- **macOS / Linux**：实验性支持。安装版本、启动游戏、管理 Java、下载模组与资源、管理皮肤、离线/外置登录可用；Windows 专属功能（内存整理、原生拖出、应用内自动更新、游戏窗口尺寸记忆、VoxLink 联机引擎）会自动隐藏或提示不可用。macOS 构建说明见 [docs/MACOS_PORT.md](docs/MACOS_PORT.md)。
- **Android**：目前仅本地 Alpha 自测，暂不提供公开安装包；架构说明见 [docs/ANDROID.md](docs/ANDROID.md)。

## 开发与构建

需要 Node.js、Rust 稳定版工具链，以及 [Tauri 2 的系统依赖](https://tauri.app/start/prerequisites/)（Windows 还需 WebView2）。

```powershell
npm install            # 安装前端依赖
npm run tauri dev      # 桌面端开发
npm run typecheck      # TypeScript 类型检查
npm run test:ui        # 前端单元测试
npm run tauri build    # 打包桌面端
```

界面规范、IPC 契约与平台说明都在 [`docs/`](docs/) 里，动手改之前可以先翻翻 [docs/UI_SYSTEM.md](docs/UI_SYSTEM.md) 和 [docs/IPC_CONTRACT.md](docs/IPC_CONTRACT.md)。

## 反馈

- Issue：<https://github.com/AUGUHDAR/WUHUICL/issues>，新建时有模板。
- QQ 群：[1045554684](https://qm.qq.com/cgi-bin/qm/qr?k=DPtuiKA-iNNM41kEjsEZNxBWUm8iYeTE&jump_from=webapi&authKey=agi9ZieszTBXoQNO6wNb4D/hmTY6rmi2yAdvEubPQoq2tz4cPi1XI/DNUMoaxyWj)
- B 站私信：<https://space.bilibili.com/526277131>

附上日志最有用：

```
<游戏目录>\versions\<实例名>\logs\latest.log
%APPDATA%\com.wuhuicl.app\logs\
```

安全相关问题不要发公开 issue，按 [SECURITY.md](.github/SECURITY.md) 里的方式反馈。

## 许可

GPL-3.0-or-later，见 [LICENSE](LICENSE)。

从 KAMUCL 和 VoxLink 改写来的文件保留原来的 `LGPL-3.0-only` 头，第三方片段保留各自的 MIT 声明，明细在 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。拿这些代码改一改再分发可以，但必须同样开源、同样挂 GPL。Minecraft 是 Mojang / Microsoft 的商标，本项目按其使用准则和 EULA 自查过。

---

## English

WUHUICL is a community rework of [KAMUCL](https://github.com/kamubaba-i/KAMUCL): a lightweight Minecraft launcher built with **Rust, Tauri 2 and Vue 3**. It covers version/instance management, per-instance settings with a PCL-style memory slider, resource management with drag-select multi-selection, Modrinth/CurseForge browsing with an offline MCMod Wiki dictionary for Chinese search, 3D skin preview/editing, VoxLink/FRP/Terracotta multiplayer, and schematic/seed/world map tools — all wrapped in a modern dock-based UI with five themes.

**Download:** [GitHub Releases](https://github.com/AUGUHDAR/WUHUICL/releases) · [Gitee](https://gitee.com/AUGUHDAR/WUHUICL) · QQ group `1045554684`.

**Platforms:** Windows is the primary target (portable exe, full features); macOS and Linux are experimental; Android is local alpha only with no public package.

**Feedback:** GitHub issues, logs under `%APPDATA%\com.wuhuicl.app\logs\` and `<game dir>\versions\<instance>\logs\latest.log`; see [SECURITY.md](.github/SECURITY.md) for security reports.

**License:** GPL-3.0-or-later; files adapted from KAMUCL and VoxLink keep their `LGPL-3.0-only` headers and third-party notices are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Not an official Minecraft product; not approved by or associated with Mojang or Microsoft.
