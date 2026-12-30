# Panache · Flutter 客户端

Panache 的 Flutter 客户端使用 Material Design 3 手写体生成界面。Windows/macOS/Linux 桌面分发包内置 Rust 引擎和字体，打开客户端即可离线生成，无需安装 Python、Rust 或手动启动服务器。Web 连接 HTTP 后端；Android/iOS 随包内置 Rust FFI 引擎，生成、导入和导出可离线完成。

UI 采用新艺术运动风格的 Material Design 3 主题，浅色使用暖白纸面，深色使用石板灰分层背景。每套配色为中性底色加入轻微的冷暖倾向，主色和辅助色用于选中项、操作按钮与花饰。配色面板提供鸢尾、青瓷、珊瑚玫瑰三组预设，可预览当前组合或自定义双色。应用设置可以切换浅色、深色或跟随系统，并记住选择。标题使用随包提供的 Playfair Display 和霞鹜文楷，纸张使用用户选定的手写字体。

架构与职责划分见 [客户端架构](../docs/flutter-architecture.md)，环境安装和 Windows 工具链入口见 [移动开发环境](../scripts/MOBILE_ENVIRONMENT.md)。

## 功能入口

- 桌面三栏工作台、手机分段工作台、中文/英文、系统主题及明暗切换。手机工具菜单显示图标、名称与用途说明，键盘展开时隐藏底部导航和导出操作。
- 长文本编辑、撤销/重做、TXT/DOCX/PDF/RTF 导入、插图及比例设置、分页和右对齐。
- 导入 PDF 时可提取纯文本继续排版，也可在原页上操作。「按原页排手写」把可替换的文字写回原来的位置，保留分栏与表格线；「在原页上填字」允许在表格或扫描件上框选答题区。两种原页模式都按原尺寸导出图片 PDF，关闭前请先导出。
- Word 的表格、列表、修订、脚注和公式，以及 PDF 文字层的适配范围见[文档导入说明](../docs/document-import.md)。
- Markdown 预览与清洗（四种表格格式）、LaTeX 公式预览与 Unicode 转换、常见 CircuiTikZ 电路与 [TikZ 交换图](../docs/math-support.md#交换图)手写绘制、中文书信排版。
- 工作台可选择内置字体，也可从文件导入 TTF / OTF。使用随桌面应用启动的本机引擎时，在「字体 → 本机字体库」可搜索系统字体。「我的字体 → 打开字体文件夹」适合一次添加多款字体，复制文件后点击刷新即可。该目录位于用户数据目录，升级应用时可保留。
- 背景上传、多张实拍底纸按页轮换、背景边距识别、全部现有排版/扰动/墨色/删除线参数。
- 拍照作业本、数理推导作业、英文作文手稿和方格工整笔记四种可撤销的场景预设，自定义预设保存/加载、JSON 导入/导出、设备草稿自动保存。
- 「纸张 → 页面排版 → 排版预设」可切换标准排版与作业笔记；作业笔记增加正文留白和条目续行缩进，长公式优先在关系符处换行，保留原文、字体、背景及横线对齐。选择随草稿和参数预设保存，旧草稿默认使用标准排版。
- 预览支持缩放和翻页。开启「即时预览」后，修改文字或排版参数会自动刷新。开启「预览全部页面」可检查整份稿件，关闭时只预览第一页。可保存单页 PNG，或导出全部页面为 PDF 或图片 ZIP。生成时显示任务进度与队列状态。
- 支持写字机的引擎会在导出区提供「写字机」入口。可预览笔路并保存一页或多页的 `.wsproj`，也可导出当前页的单线 SVG。使用和联调步骤见[写字机指南](../docs/writerstudio.md)。
- 使用指南、项目入口、开源许可，以及指向[GitHub Issues](https://github.com/SXP-Simon/Panache/issues)的反馈入口；不依赖邮件服务。账户功能未启用，旧登录/注册路由展示不可用说明。

Web 第一次使用时读取同源旧 Vue `localStorage` 中的草稿与参数，保留原键；新数据写入独立的 `flutter.workspace`。旧版参数 JSON 的 camelCase 字段也可导入。字体与背景文件需重新选择；插图随草稿保存，浏览器存储容量仍有限。

## 文本整理诊断

移动端和桌面端在客户端整理文本，然后才把结果交给引擎。排查粘贴问题时，用 `--dart-define=PANACHE_TRACE_TEXT=true` 运行 Flutter，或在启动桌面进程前设置 `PANACHE_TRACE_TEXT=1`。使用「整理文本」后，应用支持目录中的 `text-preparation.jsonl` 会追加一条 UTF-8 JSON 记录。`source` 和 `prepared` 分别保存完整输入和输出，按 JSON 解码后可逐字符比较反斜杠与换行。Web 调试构建使用同一编译参数，在开发者日志中查看 `text_preparation`。MCP 后端使用进程环境变量 `PANACHE_TRACE_TEXT=1`，记录写入 stderr。默认关闭全文记录，调试结束后可删除本地日志。

## 桌面独立客户端

工具链：Flutter 3.47.5 / Dart 3.13.4、Rust 1.94.1；另需当前平台的 Flutter 桌面 SDK。仓库根目录执行：

```bash
python3 scripts/build-flutter-desktop.py
# Flutter 未加入 PATH 时
python3 scripts/build-flutter-desktop.py --flutter /path/to/flutter
```

脚本构建当前平台的原生 UI、Rust 服务和独立原生更新助手，随包复制默认字体、VERSION 和许可。产物在 `target/desktop-package/<platform>/`：macOS 为 `.app` 和 ZIP，Windows 为完整应用目录和 ZIP，Linux 为应用目录和 tar.gz。Windows 可用 `python` 执行脚本。必须分发完整目录，不能只复制 UI 可执行文件；Windows 根目录的 `handwriting_app.exe` 是稳定启动器，实际应用位于 `versions/`。版本读取根目录的 `VERSION`，正式发布由构建参数覆盖。

桌面客户端、随包 Rust 引擎和 MCP 共用 Flutter 的 `packages/handwriting_assets/font_assets/`。重新打包时请保留百分号编码的文件名、相对路径和 `backend/VERSION`。Linux 和 Windows 的字体位于 `data/flutter_assets/` 下，macOS 位于 `Contents/Frameworks/App.framework/Resources/flutter_assets/` 下。手动升级时请解压到新目录，旧版遗留的 `backend/font_assets/` 会被优先读取。

启动 `.app`、Windows 目录中的 `.exe` 或 Linux 目录中的 `handwriting_app` 即可。客户端自动拉起内置服务，等待握手和健康检查，再恢复草稿并连接工作台。服务只绑定 `127.0.0.1` 的随机端口，访问令牌每次随机生成；桌面模式忽略保存的远程地址并禁用地址切换。生成、文档导入、背景识别与导出不需要网络；项目链接和 GitHub 问题反馈需要网络。

运行数据由 `path_provider` 放在用户应用支持目录中，macOS 使用 sandbox 容器目录。正常退出先关闭 stdin 管道，协作取消任务，最多等待 5 秒后强制回收；客户端崩溃也会触发管道 EOF。后端启动失败或意外退出时展示重新启动入口。

macOS 使用 ad-hoc 签名，并未进行 Developer ID 签名和公证。下载后若被 Gatekeeper 拦截，将 `.app` 放到 `/Applications` 后执行：

```bash
xattr -dr com.apple.quarantine /Applications/Panache.app
```

Rust sidecar 的架构取决于构建机。打包时必须匹配目标 CPU，arm64 包不能直接用于 Intel Mac。Windows/Linux 构建与进程测试由 `.github/workflows/flutter_desktop.yml` 的 pull request 或手动入口执行。macOS 已在 Xcode 构建阶段自动构建、复制和签名 sidecar，`cd app && flutter run -d macos`、`flutter build macos` 均可直接使用内置引擎。首次启动需安装 Rust 工具链，之后 Cargo 增量构建。Windows/Linux 当前仍使用上面的完整打包脚本嵌入后端。

## Web 开发

在根目录执行 `cargo run --locked -p handwriting-server` 启动 Rust 服务（默认端口 5006）。随后：

```bash
cd app
flutter pub get
python3 ../scripts/build-text-worker.py
flutter run -d chrome --dart-define=API_BASE_URL=http://127.0.0.1:5006
```

Web release 默认请求同源 `/api`。Rust 开发跨 origin 时需配置 `HANDWRITING_ALLOWED_ORIGINS`。Web 托管、独立服务包与 Docker 见 [部署说明](../deploy/rust/README.md)。

## 移动端独立客户端

Android/iOS 直接调用随包 Rust 引擎，不监听 HTTP 端口，也无需启动外部后端。Android 打包 `libhandwriting_bridge.so`，iOS 链接静态库；Gradle/Xcode 在 `flutter run` 和 `flutter build` 时自动执行 `scripts/build-mobile-engine.py`。构建机需要 Rust，最终用户无需安装 Rust 或 Python。

```bash
# 仓库根目录：按目标平台安装 Rust 标准库
rustup target add aarch64-linux-android x86_64-linux-android
# iOS 需要 macOS + Xcode
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cd app
flutter pub get
flutter run -d <移动设备或模拟器ID>
# Android：安装 NDK 28.2.13676358，支持 API 24+ 的 arm64/x86_64
flutter build apk --release --target-platform android-arm64,android-x64
flutter build appbundle --release --target-platform android-arm64,android-x64
# iOS 15+：本地检查编译，生成未签名 .app
flutter build ios --release --no-codesign
```

本地 Android release 构建在缺少密钥时会回退到 debug 签名。CI 使用发布密钥为正式 APK 签名，见[发布说明](../docs/release.md)。手动安装请选择对应架构的 `.apk`，`.apk.gz` 仅供[应用内更新](../docs/app-updates.md)使用。Android 不支持 armv7。

iOS 真机为 arm64，模拟器支持 arm64/x86_64。在装有 Xcode、CocoaPods 和上述工具链的 Mac 上，从仓库根目录运行以下命令可生成真机用的未签名 IPA。安装前请先[用个人 Apple 账户签名](../docs/ios.zh-CN.md)。

```bash
(cd app/updater && dart pub get)
python3 scripts/build-ios-ipa.py --version "$(cat VERSION)" --build-number 1 --output target/Panache-ios-unsigned.ipa
```

阻塞 FFI 调用运行在 Dart background isolate，生成运行在 Rust worker thread；参数、状态和私有目录路径通过 JSON 传递，PNG、PDF、ZIP 和写字机工程从文件读取。字体由本地 `handwriting_assets` package 复用 `assets/font_assets/`，避免重复维护；首次启动将内置字体提取到应用缓存目录，草稿继续保存在 preferences；生成结果是可清理的缓存，需主动保存导出。单次只执行一个生成任务，最多保留 8 个任务结果。热重启会先取消原生任务并清理旧缓存；应用进入 paused 状态请求协作取消，恢复后可重新生成。

移动端限制：单页最多 12M pixels、20K 字符、20 页、单文件 16MiB、DOCX 解压总量 32MiB；优先使用较小内置字体，缺字时加载 fallback，不长期缓存解析后的字体。预览仍会将全部 PNG 读入 Flutter 内存，大字体和高分辨率在低内存真机上的表现需要进一步验收。

```bash
# 实际移动设备：覆盖随包加载、TXT 导入、两页 PNG、PDF/ZIP、写字机选页导出和取消
flutter test integration_test/mobile_engine_test.dart -d <设备ID>
# 原生编辑流程：保留编辑状态、生成两页、手势翻页、全屏返回；截图默认保存在 build/workflow-screenshots
flutter drive --driver=test_driver/workflow.dart --target=integration_test/editor_workflow_test.dart -d <设备ID>
# 可通过 PANACHE_SCREENSHOTS 环境变量指定截图目录
# macOS host 真实 FFI 回归测试
# 先在仓库根目录 cargo build --release -p handwriting-bridge
flutter test test/mobile_api_test.dart --dart-define=MOBILE_ENGINE_LIBRARY=<仓库绝对路径>/target/release/libhandwriting_bridge.dylib
```

移动端 CI 见 `.github/workflows/flutter_mobile.yml`，Android 在 x86_64 模拟器运行随包引擎测试。移动端 CI 和发布工作流共用 `.github/workflows/build_ios.yml`，在 macOS 上构建并校验 iOS 真机 IPA。系统文件选择和保存使用现有 Flutter 插件，需要真机检查系统授权、分享/保存目标和后台切换。

## 验证

点击预览图片可进入全屏图片阅读器：滚轮或双指缩放、按住拖动、双击放大或还原，底部提供放大、缩小、适合窗口及翻页按钮。比例以适合窗口的尺寸为 100%，范围为 25%–800%；放大或移动后拖动只操作图片，适合窗口后触屏滑动翻页，Esc 返回。右键图片（触屏长按）打开复制菜单，全屏中同样可用。复制通过独立剪贴板服务传递内存中的 PNG，不调用文件导出；原有保存当前图片按钮仍用于保存到本地。系统拒绝剪贴板访问时显示失败提示。

原生剪贴板集成测试会用测试图片覆盖系统剪贴板，不读写工作区草稿：`flutter test integration_test/preview_clipboard_test.dart -d windows`。插件使用 Cargokit 构建原生适配，可能自动安装 Rust stable；Android 的图片内容提供器在 manifest 注册。

图片剪贴板的 `super_native_extensions 0.9.1` 与 `irondash_engine_context 0.5.5` 固定在 `vendor/`：保留各自许可，修补 Gradle 9 的进程执行接口、Android compile SDK 以及 Windows PowerShell 路径解析。更新上游依赖时应重新检查这些兼容修补。

```bash
cd app
flutter analyze
flutter test
# 真实 Chrome 的字体持久化、IndexedDB 和工作区恢复测试
python ../scripts/test-flutter-web.py
# 需要已启动的真实后端；Rust 使用端口 5006
flutter test test/live_api_test.dart --dart-define=LIVE_API_BASE=http://127.0.0.1:5006
python3 ../scripts/build-flutter-web.py
# 完整原生桌面包在仓库根目录构建：python3 scripts/build-flutter-desktop.py
```

### 动效性能回归

在 Windows 上从仓库根目录运行。先查看已启用的显示器及其当前刷新率，再指定要验证的屏幕。

```powershell
python scripts/place-motion-window.py --list
python scripts/place-motion-window.py --drive --hz 165 --passes 8
```

脚本构建原生 Profile 测试程序，启动 Flutter driver，并把本次窗口移动到匹配的显示器。默认客户区为 960 × 650 逻辑像素，可用 `--width` 和 `--height` 调整。同刷新率有多块屏幕时，用 `--device` 指定列表中的设备名。自定义 Flutter SDK 可通过 `--flutter C:\path\to\flutter\bin\flutter.bat` 指定。脚本核对窗口所属进程、目标显示器、DPI 和完整客户区后，测试才开始预热及测量。

每帧预算取已验证显示器的刷新周期（165 Hz 约为 6.06 ms）。测试另行记录 Flutter 报告的刷新率与轻量 ticker 对照。分区切换、翻页、明暗切换、设置面板和配色预设的结果写入 `app/build/workbench_motion.json`，包含动作内帧序号、连续帧间隔、VSync 等待、UI 构建和光栅化耗时。各操作的 UI 构建和光栅化 P95 均须在一帧预算内，连续帧间隔 P95 须在 1.5 个周期以内。报告单列超出预算不超过 50 微秒的间隔，以及达到 1.5 个周期的疑似漏刷；实际呈现时间需要显示链路测量。前后版本可在同一显示器、DPI、客户区和负载下交错重复，比较漏刷率和 P99。定位长帧时，可将环境变量 `PANACHE_MOTION_TIMELINE` 设为可写的 JSON 文件路径，驱动会在采样结束后保存 VM 时间线尾段。按帧号关联 `Animator::BeginFrame` 可以检查场景提交以后的语义更新和 GC，这部分工作可能超出 `FrameTiming.buildDuration`。移动设备的刷新表现需在目标设备上测量。

测试涵盖 LaTeX 兼容与数学片段、文本工具、API multipart 和返回格式、异步工作区持久化与取消，以及中英文移动/桌面布局、键盘、横屏和文字缩放交互。桌面进程测试见 `test/desktop_backend_test.dart`。

浏览器持久化测试入口为 `scripts/test-flutter-web.py`，需要 Chrome/Chromium，非标准安装位置可通过 `CHROME_EXECUTABLE` 指定。默认运行上传字体的真实 IndexedDB、字体恢复及工作区测试；使用 `--test test/文件名.dart`（可重复）选择文件，其余参数传给 `flutter test`。CI 在 Linux 与 Windows 运行同一入口。

固定 Flutter SDK 的 Windows 测试宿主存在 CanvasKit URL 路径分隔符问题。测试入口只修正 `_localCanvasKitHandler` 中已识别的旧实现，使其使用 URI 路径，并移除派生工具快照以便 Flutter 自动重建；已修正的实现不会重复修改，未知实现会报错并保持原样。资源仍从 SDK 本地加载，不使用 CDN，也不修改应用的构建与运行逻辑。

任务通过类型化引擎入口查询状态，HTTP 与 FFI 均提供执行阶段及已完成页数；界面不把兼容字段 `task_progress` 当成精确百分比。Rust 提供取消 API 和 cancelled 终态，客户端等待取消确认后释放任务位置。生成期间禁用重复提交，允许继续编辑；新编辑使上次预览显示待更新，完成通知不打断后续输入。任务过期、HTTP 错误和队列满均在界面显示。后端生成效果及原有算法限制沿用当前行为。

内置进程集成测试可传入 `--dart-define=DESKTOP_BACKEND_EXECUTABLE=<打包后的服务绝对路径>`，覆盖自动启动、令牌、地址隔离、真实生成及退出。Rust 另有管道 EOF 退出测试。跨平台包需要在目标平台验收；模拟器测试不能替代真机上的文件授权、后台切换和低内存检查。
