# 在 iPhone 或 iPad 上安装 Panache

[下载最新正式版](https://github.com/SXP-Simon/Panache/releases/latest) · [English](ios.md)

Panache 支持 **iOS / iPadOS 15 及以上**的真机。GitHub 发布的 IPA 未签名，下载后需要用自己的 Apple 账户签名才能安装。已经通过其他渠道安装的用户请从原渠道更新。

如需核验下载，请在签名前将 IPA 的 SHA-256 与同名 `.ipa.json` 中的 `sha256` 比对。重新签名后文件内容会改变。

## 首次安装

1. 在[最新正式版](https://github.com/SXP-Simon/Panache/releases/latest)的下载表中找到「iPhone、iPad」一行，或展开 **Assets**。将文件名以 `-ios-unsigned.ipa` 结尾的文件存到设备的「文件」中。`.ipa.json` 仅用于校验。
2. 按 AltStore Classic 官方指南在 [Mac](https://faq.altstore.io/altstore-classic/how-to-install-altstore-macos) 或 [Windows 电脑](https://faq.altstore.io/altstore-classic/how-to-install-altstore-windows)上安装 AltServer。连接设备、确认信任这台电脑，用 AltServer 将 AltStore Classic 安装到设备上。
3. 按系统提示在「设置 → 通用 → VPN 与设备管理」中信任自己的开发者账户。iOS / iPadOS 16 及以上还需前往「设置 → 隐私与安全性 → 开发者模式」打开开关，按提示重启并确认。
4. 保持 AltServer 运行，让电脑与设备通过 USB 或同一局域网连接。在设备上打开 AltStore Classic，点 **My Apps → +**，选择下载的 IPA，使用自己的 Apple 账户完成签名和安装。

## 续签与升级

- 免费 Apple 账户的[签名描述文件有效期为 7 天](https://developer.apple.com/help/account/basics/about-your-developer-account)。到期前连接 AltServer，在 **My Apps** 点 [Refresh All](https://faq.altstore.io/altstore-classic/your-altstore) 续签。续签只延长当前版本的使用期限。
- 更新版本前请备份正文并导出重要预设。下载新版 IPA，使用原工具、同一 Apple 账户和相同的签名后 Bundle ID 覆盖安装。避免先卸载应用，以免丢失本地草稿。
- 发布包的原始 Bundle ID 是 `io.github.sxpsimon.handwriting`。签名工具可能会为你的账户重新分配标识，更新时请沿用之前安装时的标识。

想试用预览版，可以在[发布记录](https://github.com/SXP-Simon/Panache/releases)中选择标有 **Pre-release** 的版本。也可以[从源码构建 IPA](../app/README.md#移动端独立客户端)。
