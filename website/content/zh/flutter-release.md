# 安装包与版本来源

每个正式 Release 都有一份 `Flutter-source.json`。它将版本、源码提交和通过的检查对应起来；各包旁的 JSON 记录 SHA-256，可用于核验下载。

同一版本的桌面包、正式签名 Android APK 和未签名 iOS IPA 均来自同一提交。具体文件以该版本的 **Assets** 为准。Android 的 `.apk.json` 如含 `gzip` 字段，其中记录了应用内更新所用 `.apk.gz` 的文件名、大小和 SHA-256。

需要特定版本时，打开[发布记录](https://github.com/SXP-Simon/Panache/releases)，选择版本后按[下载指南](site:desktop)选择文件。完整流程见[发布文档](https://github.com/SXP-Simon/Panache/blob/main/docs/release.md)。
