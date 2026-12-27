# 下载与离线使用

从 [GitHub 官方发布页](https://github.com/SXP-Simon/Panache/releases/latest)下载最新正式版。如果 GitHub 打不开，或下载总是中断，可以直接打开 [Panache 备用下载页（第三方 GH-Proxy）](https://gh-proxy.com/https://github.com/SXP-Simon/Panache/releases)，无需登录。

展开 **Assets**，按设备选择文件。以 `.json` 结尾的是校验信息。试用预览版请在[发布记录](https://github.com/SXP-Simon/Panache/releases)中选择标有 **Pre-release** 的版本。

| 你的设备 | 安装包文件名结尾 |
| --- | --- |
| Windows 电脑（Intel 或 AMD，64 位） | `windows-x64.zip` |
| Mac（M 系列芯片） | `macos-arm64.zip` |
| Linux 电脑（Intel 或 AMD，64 位） | `linux-x64.tar.gz` |
| 大多数安卓手机 | `android-arm64-v8a.apk` |
| x86_64 安卓设备或模拟器 | `android-x86_64.apk` |
| iPhone / iPad（系统 15 及以上） | `ios-unsigned.ipa`（如该版本提供，需自行签名） |

**安卓**手动安装请选择 `.apk`。同名的 `.apk.gz` 供应用内更新节省流量，无需下载或解压。

**iPhone / iPad** 上的 IPA 需要先用自己的 Apple 账户签名。请按[安装与续签指南](https://github.com/SXP-Simon/Panache/blob/main/docs/ios.zh-CN.md)操作。

**Arch Linux x86_64** 用户也可通过 AUR 安装和更新社区维护的 [`panache-app`](https://aur.archlinux.org/packages/panache-app)。使用 yay 时运行 `yay -S panache-app`，再从应用菜单启动 Panache。

## 安装后

桌面包内有应用、字体和 Rust 引擎。完整解压后从应用入口启动，移动程序时保留整个目录。macOS 包使用 ad-hoc 签名，首次打开可能需要在系统隐私与安全性设置中允许。

桌面包还内置本地 MCP 服务，支持 MCP 的 AI 客户端可以直接调用 Panache 建稿、看图、改稿和导出，见[连接 AI 客户端](site:guide/ai-client)。

在「关于与反馈」查看版本。更新方式随平台而异，详见[客户端更新说明](https://github.com/SXP-Simon/Panache/blob/main/docs/app-updates.md)。
