<div align="center">

<img src=".github/assets/banner.jpg" alt="WUHUICL" width="100%" />

# WUHUICL

**轻一点、好看一点的 Minecraft 启动器**

[![release](https://img.shields.io/github/v/release/AUGUHDAR/WUHUICL)](https://github.com/AUGUHDAR/WUHUICL/releases)
[![license](https://img.shields.io/badge/license-GPL--3.0--or--later-green)](LICENSE)

</div>

> **NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**
>
> 非官方 Minecraft 产品，未获 Mojang 或 Microsoft 认可，与二者无关联。Minecraft 是 Mojang / Microsoft 的商标。

WUHUICL 是 [KAMUCL](https://github.com/kamubaba-i/KAMUCL) 的社区版，一个轻量的 Minecraft 启动器。装版本、开游戏、管模组、换皮肤、找整合包、联机，平时用得到的都放在一个窗口里，不用来回翻菜单。由物晖维护，欢迎反馈问题和想法。

<img src=".github/assets/home.jpg" alt="WUHUICL 首页" width="100%" />

## 平时会用到的

- **开游戏**：原版、Fabric、Forge、NeoForge、Quilt 和整合包都能装。每个版本可以单独设内存、窗口大小和启动参数；缺文件直接补，支持多开，也能一键结束游戏进程。
- **管模组和资源**：模组、资源包、光影、录像、截图、投影各归各的实例目录，不会互相串。点一下整行就能选中，按住上下拖可以连着多选。
- **找资源**：内置 Modrinth 和 CurseForge，中文名也能搜模组和整合包。列表有本地缓存，往下滑自动加载下一页。
- **皮肤**：首页就能看到自己的 3D 皮肤和披风。可以换经典 / 纤细模型、上传皮肤、回退历史，编辑器里能按正面、背面、左右和上下视角改像素。
- **联机和工具**：VoxLink 房间码、FRP、陶瓦都在；另外还有投影 3D 预览、种子地图和世界地图。
- **看着顺眼，用着顺手**：底部 Dock 切页面，五套主题，按钮按下去有回弹，启动时界面会一块块搭起来；不想看动效也能在设置里关掉。

## 五套主题

瓷白、雾蓝、暖沙、樱粉、靛青。设置里点一下就能换，整页配色和控件跟着一起变。

<img src=".github/assets/themes.jpg" alt="五套主题" width="100%" />

<table>
<tr>
<td width="50%"><img src=".github/assets/mods.jpg" alt="模组管理" width="100%" /></td>
<td width="50%"><img src=".github/assets/skins.jpg" alt="皮肤页" width="100%" /></td>
</tr>
</table>

## 下载

| 渠道 | 地址 |
| --- | --- |
| GitHub Releases | <https://github.com/AUGUHDAR/WUHUICL/releases> |
| Gitee | <https://gitee.com/AUGUHDAR/WUHUICL> |
| QQ 群 `1045554684` | [入群链接](https://qm.qq.com/cgi-bin/qm/qr?k=DPtuiKA-iNNM41kEjsEZNxBWUm8iYeTE&jump_from=webapi&authKey=agi9ZieszTBXoQNO6wNb4D/hmTY6rmi2yAdvEubPQoq2tz4cPi1XI/DNUMoaxyWj)，群文件里也有同一份包 |

三个渠道是同一份文件，国内从 Gitee 或群里下更快。下载后双击就能打开，不用安装，也不要管理员权限；不想用了直接删掉 exe。

## 运行和平台

- **Windows 10 / 11**：主要支持。缺 WebView2 时启动器会提示安装。没有签名，SmartScreen 拦截时点「更多信息 → 仍要运行」。
- **macOS / Linux**：实验支持，能装版本、开游戏、管 Java、下资源、管皮肤和登录；部分 Windows 专属功能会自动隐藏。
- **Android**：暂时没有公开安装包。
- 设置、账号和日志在 `%APPDATA%\com.wuhuicl.app`，默认游戏目录在 `%APPDATA%\.wuhuicl`，和 KAMUCL 分开。

## 遇到问题

- GitHub Issue：<https://github.com/AUGUHDAR/WUHUICL/issues>
- QQ 群：[1045554684](https://qm.qq.com/cgi-bin/qm/qr?k=DPtuiKA-iNNM41kEjsEZNxBWUm8iYeTE&jump_from=webapi&authKey=agi9ZieszTBXoQNO6wNb4D/hmTY6rmi2yAdvEubPQoq2tz4cPi1XI/DNUMoaxyWj)
- B 站私信：<https://space.bilibili.com/526277131>

附上日志最省事：`%APPDATA%\com.wuhuicl.app\logs\`，或者游戏目录下的 `versions\<实例名>\logs\latest.log`。安全相关问题不要发公开 issue，按 [SECURITY.md](.github/SECURITY.md) 里的方式反馈。

## 许可

GPL-3.0-or-later，见 [LICENSE](LICENSE)。项目基于 KAMUCL，部分文件来自 VoxLink，保留原来的 `LGPL-3.0-only` 声明；第三方组件明细在 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

---

## English

WUHUICL is a lightweight Minecraft launcher and community edition of [KAMUCL](https://github.com/kamubaba-i/KAMUCL), primarily for Windows with experimental macOS/Linux support. It handles versions and modpacks, mods and resources, 3D skins, VoxLink/FRP/Terracotta multiplayer, schematics and maps in one modern window with five themes.

Download from [GitHub Releases](https://github.com/AUGUHDAR/WUHUICL/releases), [Gitee](https://gitee.com/AUGUHDAR/WUHUICL), or QQ group `1045554684`. Licensed under GPL-3.0-or-later. Not an official Minecraft product; not approved by or associated with Mojang or Microsoft.
