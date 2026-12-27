# Flutter / Rust 发布

[Publish Flutter Release](../.github/workflows/publish_flutter.yml) 使用 `main` 上的确切提交构建。Flutter UI、Rust 后端和 Flutter Mobile 必须在同一仓库、分支和 SHA 上全部通过。每次发布将 SHA、检查运行 ID 和版本固定在 `Flutter-source.json`，包旁的 JSON 记录 SHA-256。

## 准备与发布

日常改动记入 [CHANGELOG.md](../CHANGELOG.md) 的「未发布」。准备发版时，在 `main` 的仓库根目录运行以下命令。示例中的版本号替换为要发的版本。

```bash
node scripts/prepare-release.cjs v1.18.1
git show --stat HEAD
```

脚本将未发布说明移到新版本标题下，更新根目录 `VERSION`，创建只含这两个文件的 `chore(release): v1.18.1` 提交。标题中的日期是北京时间的版本准备日期。普通 PR 在合并前完成验证。准备发布时，推送版本提交，并趁它仍是 `main` 的最新提交启动三项检查。发布流程会核对每次运行的 SHA。

```bash
git -c push.followTags=false push origin main
gh workflow run flutter.yml --ref main
gh workflow run rust.yml --ref main
gh workflow run flutter_mobile.yml --ref main
```

确定公开发布时，为刚才的版本提交创建同名标签，并只推送该标签。如果此时分支已有后续提交，用版本提交的 SHA 替换下例的 `HEAD`。

```bash
git tag -a v1.18.1 HEAD -m "Panache v1.18.1"
git push origin refs/tags/v1.18.1
```

发布工作流检查标签指向的提交在 `main` 历史上、版本递增、提交标题与 `VERSION` 和更新记录匹配，并等待该 SHA 的三项验证通过。从对应的更新记录生成 Release 说明；安装包校验与上传完成后公开 Release。实际公开时间见 [GitHub Releases](https://github.com/SXP-Simon/Panache/releases)。发布中断时可以在 Actions 重跑同一次标签运行，继续同一提交的草稿。

安装包包括 Windows x64、Linux x64、macOS arm64、iOS arm64 未签名 IPA 和已配置正式签名时的 Android arm64-v8a / x86_64。发布页开头的下载表自动列出本版安装包的 GitHub 直链与第三方 GH-Proxy 备用下载。表下另列 Arch Linux 的社区包 [`panache-app`](https://aur.archlinux.org/packages/panache-app)，其版本由 AUR 维护者更新。`CHANGELOG.md` 只需填写本版更新内容。

历史 Release 和已有下载链接继续保留。旧 Web/Electron 源码可以在 `backup` 查看。

`SHA256SUMS.txt` 列出本次发布的安装包、更新传输包和 JSON 清单的 SHA-256。
在 Linux 上把校验表与所需的附件存到同一目录，运行 `sha256sum --check --ignore-missing SHA256SUMS.txt` 即可核对已下载的文件。发布作业会先对照 GitHub 草稿中每份附件的摘要，全部匹配后才公开。

Linux x64 桌面 CI 与标签发布固定使用 Ubuntu 24.04（glibc 2.39）构建，避免随 runner 默认镜像升级而抬高系统要求。标签发布会解开待分发的 tar.gz，用随包 MCP 运行预览和导出测试。

桌面构建可通过 `scripts/build-flutter-desktop.py --version <版本> --build-number <构建号>`
注入版本；普通开发不需要这些参数。`HANDWRITING_BUILD_VERSION` 同时决定 Rust
后端/FFI 的构建版本，打包的后台 `VERSION` 文件与 Flutter 应用版本保持一致。
iOS 和 macOS 的系统版本字段使用纯数字，应用内检查更新时通过 `PANACHE_APP_VERSION` 读取完整版本，保留预发布后缀。
构建不会提交或改写源码中的版本文件。

Android 正式发布需要以下 GitHub Actions Secrets：

| Secret | 内容 |
|---|---|
| `HANDWRITING_ANDROID_KEYSTORE_BASE64` | 正式 JKS 签名文件的 Base64 |
| `HANDWRITING_ANDROID_STORE_PASSWORD` | 密钥库密码 |
| `HANDWRITING_ANDROID_KEY_ALIAS` | 正式密钥别名 |
| `HANDWRITING_ANDROID_KEY_PASSWORD` | 密钥密码 |

构建时由 CI 把密钥解码到临时目录，并通过 `HANDWRITING_ANDROID_KEYSTORE_PATH`
传给 Gradle，构建结束清理。没有完整签名配置时省略 Android 发布；普通本地
release-mode 调试仍可使用调试签名，调试签名包不能作为正式发布产物上传。

直接分发的 Android release APK 按 ABI 拆分并压缩原生库。系统安装时会解压对应架构的
`.so`，下载量减少，安装后会额外占用存储空间。Debug 和通过 App Bundle 生成的 APK
沿用默认打包方式。比较下载体积时应使用同版本、同 ABI 和相同签名配置的 APK。

每个架构的 APK 完成签名和校验后，`scripts/flutter-release.cjs` 将其原始字节压缩成同名 `.apk.gz`。
`.apk.json` 保留原始 APK 的文件名、SHA-256 和版本码，新增 `gzip` 对象记录压缩包的
`file`、`size`（字节）与 `sha256`。发布前逐一解压，要求结果与已签名的 APK 完全相同。
手动安装和旧版更新继续使用原 APK，压缩传输与回退条件见[应用更新](app-updates.md)。

macOS 桌面包使用 ad-hoc 签名，未配置 Apple Developer ID 或公证。首次使用时
可能需要在系统隐私与安全性设置中允许打开。

## iOS 真机包

[移动端检查](../.github/workflows/flutter_mobile.yml)和正式发布共用
[Build unsigned iOS IPA](../.github/workflows/build_ios.yml)。工作流在 macOS 上使用
Xcode、Flutter 和 Rust 的 `aarch64-apple-ios` 目标构建 Release，核对原生接口、资源、
版本和 arm64 架构，将 `Payload/Runner.app` 压缩成 IPA。调试符号单独保存在
Actions 构建产物中，不随 Release 分发。没有 Android 签名配置时仍会构建和验证 IPA。

`Flutter-Panache-<版本>-ios-unsigned.ipa` 适用于 iOS / iPadOS 15 及以上的真机。
校验下载的 SHA-256 后再签名。构建命令见[客户端说明](../app/README.md#移动端独立客户端)，
安装与续签见[个人签名指南](ios.zh-CN.md)。

## 在本地检查 Linux 包的 glibc 版本需求

解开最终归档后，把包含 `backend/` 的 `Panache` 目录交给脚本，并明确指定要验证的 glibc 上限。例如，在 Debian 13 上验证 2.41 可运行以下命令。

```sh
python3 scripts/check-linux-glibc.py /path/to/Panache --max-glibc 2.41
```

脚本使用 GNU `readelf` 读取包内 ELF 的版本需求。退出码 0 表示所有读到的数字 GLIBC 需求都在上限内，1 表示至少一个文件超界，2 表示参数有误，3 表示包或版本信息无法检查，4 表示缺少必需的 Rust 后端，5 表示找不到 `readelf`。无法换算成数字的 GLIBC 需求也会报错。检查通过后，仍需在目标系统上启动桌面程序，验证图形库和真实工具调用。

v1.21.0 官方 Linux x64 包以 2.41 为上限时，12 个 ELF 中有两个后端要求 `GLIBC_2.43`。在 Debian 13 从同一提交重建这两个后端后，同一个检查有 0 个文件超界。2.41 仅为这次对照使用的上限。
