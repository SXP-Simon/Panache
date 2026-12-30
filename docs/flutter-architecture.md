# Flutter/Rust 客户端架构

## 运行边界

`app/lib/screens/` 负责页面、输入焦点、导航和文件选择交互；`app/lib/models/settings.dart` 管理渲染参数、校验与请求字段。`app/lib/services/workspace.dart` 是工作区业务协调器，对 UI 暴露草稿、设置与连接状态，通过 `ChangeNotifier` 通知变化。生成任务由 `view_models/generation_view_model.dart` 独立持有：提交、轮询、取消确认、任务身份、预览和导出结果均通过 `EngineGateway` 协调，不依赖页面、输入控制器或存储实现。工作区构造请求快照，并在提交后通过回调保存草稿；保留任务状态访问入口以供页面组合。

`models/fine_edit_history.dart` 按草稿文本和渲染版面标识维护逐字微调与撤销重做。`Workspace` 检查当前预览能否编辑，通知页面并决定哪些微调记录进入草稿和导出请求。

`services/engine_contract.dart` 定义请求快照、任务状态、引擎能力与调用接口。视图模型只导入这份契约。`services/engine_gateway.dart` 把当前传输适配到接口。上传文件的名称和字节由 `models/upload.dart` 表示，设置组件、底纸、PDF 和字体存储可以直接使用这一类型。

`EngineGateway` 是生成任务的类型化入口，提供提交、状态、取消、预览字节和导出字节；`EngineCatalog` 提供字体列表与引擎能力。`ApiEngineGateway` 适配现有 `HandwritingApi` 传输，工作区确认连接仍有效后才应用探测到的能力。`EngineFailure` 保留错误码、说明和可选的重试等待时间，任务状态层不解析 HTTP 响应或错误字符串。移动端传输使用 Rust C ABI / Dart FFI，桌面端连接受令牌保护的本地 sidecar，Web 连接 HTTP 服务。界面不直接调用 FFI、轮询任务或写入偏好设置。

`GenerationRequest` 在通知界面进入忙碌状态前冻结请求字段并复制上传字节。生成操作持有提交时的引擎，取消始终作用于同一引擎。成功预览记录提交时的编辑版本与任务 ID；后续编辑使预览过期，失败和取消保留上次成功预览。HTTP 与移动端的任务错误均提供独立的错误码与说明，任务终态区别于取消请求的确认。

## 页面与组件职责

`app/lib/screens/workbench.dart` 保留界面导航状态、输入控制器、异步操作协调和快捷键入口，通过明确参数及回调组合独立组件；组件不访问父页面的 State，也不通过 part 或 extension 共享私有状态。

| 模块 | 职责 |
|---|---|
| `widgets/workbench_shell.dart` | 组合桌面与手机外壳。`workbench_navigation.dart` 统一宽度分档、导航操作和提示，`workbench_masthead.dart` 绘制标题栏，`workbench_preferences.dart` 提供设置控件 |
| `widgets/app_notice.dart` | 页面、对话框和底部面板统一通过 `AppNotice.show` 显示短时反馈。提示负责关闭和超时，撤销等操作由调用方提供回调 |
| `widgets/theme_color_editor.dart` | 整套配色选择、当前方案预览、主色和点缀色 HEX 编辑及恢复默认 |
| `services/appearance_preferences.dart` | 主题色与减少动态效果的恢复、串行保存与失败状态，独立于工作区渲染设置 |
| `widgets/workbench_layout.dart` | 组合编辑、参数与预览的响应式布局。`workbench_task_status.dart` 呈现任务进度和操作入口 |
| `widgets/workbench_editor.dart` | 编辑器、焦点与撤销控制器接入、字符数及插图缩略图 |
| `widgets/workbench_controls.dart` | 通用面板和有图标、名称及用途说明的编辑工具菜单 |
| `widgets/workbench_settings.dart` | 组合设置与预设操作。`widgets/settings/` 按用途组织输入控件，桌面侧栏和手机「参数」菜单共用同一组平级入口，参数元数据来自 `models/render_parameter.dart` |
| `widgets/workbench_preview.dart` | 图片预览、缩放、分页和保存动作呈现 |
| `widgets/preview_pager.dart` | 组织翻页和全屏共享元素转场，单页变换矩阵与缩放手势由 `zoomable_preview_page.dart` 持有 |
| `widgets/workbench_motion.dart` | 工作台分区的保留式过渡及动效时长，不依赖工作区或引擎 |
| `widgets/workbench_information.dart` | 使用说明、项目来源及本地数据说明 |
| `screens/dialogs/` | 连接设置、文本整理/书信输入及数学预览对话框，返回用户选择而不直接操作工作区 |

`screens/editor_preparation.dart` 持有当前文本整理任务和最近一次格式转换，页面继续持有编辑器、输入焦点与原生撤销栈。`view_models/fine_selection_drag.dart` 将手势位置转换为精修范围，绘制入口在 `widgets/fine_preview_painter.dart`。明暗色的推导在 `theme/handwriting_palette.dart`，控件的形状与不同交互状态的配方在 `theme/handwriting_controls.dart`。

`screens/live_preview_scheduler.dart` 管理实时预览的等待时间和已提交草稿版本。页面在输入法组字、跳转和文本整理状态变化时报告可提交的草稿；生成任务及其取消仍归视图模型。

`widgets/fine_selection_inspector.dart` 显示单字、字组和插图的可用操作。`view_models/fine_selection.dart` 计算实际字形和属性变更，画布保留尚未提交的编辑草稿，在原来的提交时点通知历史记录。

「整理文本」统一按 Markdown 清理、公式转换的顺序处理粘贴内容；代码在整个流程中保留字面内容。整理前的原文可通过编辑器撤销恢复，未编辑的整理结果重复操作保持稳定；更换表格模式时使用保留的原文重新整理。

界面局部导航、面板选择和文本光标由页面持有。渲染参数与任务状态由业务层持有。移动端工具菜单同时显示图标、动作名和用途说明。长任务的取消入口位于全局任务区域，不要求先切换到预览页。手机以编辑为首页，通过「参数」和「预览」进入次级页面。次级页面与系统返回均回到编辑。键盘弹出时隐藏底部生成与页面入口，保留显式收起键盘入口。生成期间文本仍可编辑，完成后只有未离开原导航位置且草稿未再次修改时才进入预览，否则显示完成通知并保留当前输入焦点与组合输入。导出完成不改变页面。任务区域显示阶段与不定进度指示，不把估算百分比当成真实完成比例。

PDF 工作台由 `screens/pdf_workbench.dart` 管理文档、页面缓存、编辑和导出。`widgets/pdf_workbench_layout.dart` 接收当前页、提示和可用操作，负责标题、翻页与内容布局。文字盒与页面的手势交互由 `widgets/pdf_writing_surface.dart` 处理。

## 动效与预览边界

动画进度、`AnimationController`、`PageController`、缩放矩阵及 Hero 标记由界面组件持有和释放；工作区只接收最终页码选择，不接收逐帧通知。上一页／下一页按钮直接表达选择意图，拖动通过翻页容器反馈页码，生成、取消和导出不等待动画结束。应用设置中的「减少动态效果」独立持久化在 `panache.reduceMotion`；应用或系统任意一方启用时，分区切换、全屏页面和工具面板立即完成，并取消预览按钮的自动滚动和共享元素飞行。应用开关不能覆盖系统的减少动态效果要求。

手机的文字、参数和预览分区通过 `RetainedPaneSwitcher` 保留同一组组件，避免过渡期间复制表单或重建编辑器。离开的分区可继续显示收尾画面，但不接收点击、焦点或屏幕阅读遍历。未显示的分区暂停局部 ticker。次级页面从右侧滑入，编辑页轻微左移。返回时次级页面向右退出，底层页面复位。连续切换从各个可见分区当下的位移和透明度继续，以同一个控制器驱动。

预览缩放到原始适配比例以上时，横向拖动用于查看图片，暂停滑动换页；「适合页面」恢复翻页，显式页码按钮仍可切换。全屏预览持有打开时的图片列表快照；若工作区已生成另一组结果，旧查看器不再回写新结果的页码。图片字节仍由工作区／预览快照持有，动效层不请求引擎、不生成导出数据，也不持久化缩放状态。

手机和桌面均通过顶栏的齿轮打开应用设置，管理语言、明暗模式、主题色和项目来源。顶栏爱心与「关于与反馈」复用 `widgets/support_author.dart` 的粉红色图标和支持弹窗，打开弹窗不改变当前页面。桌面在「新手教程」左侧显示「支持作者」，手机仅保留图标。手机的使用说明与关于入口收纳在同一菜单。点按主题行可直接切换明暗，右侧菜单可选择跟随系统、浅色或深色。可选择鸢尾、青瓷和珊瑚玫瑰，也可分别编辑六位 HEX 颜色。配色组合以一个偏好值保存，同时兼容已有的独立色值。`AppearancePreferences` 独立保存外观偏好，恢复期间的新选择优先，后续写入按顺序执行。纸张字体、墨色和导出内容由工作区参数控制。

最近使用的四组主题种子分别缓存明暗主题。大面积表面共用明暗中性灰阶，配色仅轻微影响底色冷暖。换肤时立即应用新主题，支持快照的平台淡出上一帧的合成图像，连续操作可从当前画面继续过渡。旧画面不参与命中测试和语义树。减少动态效果时直接切换。原生动效测试入口与报告说明见 [Flutter 客户端文档](../app/README.md#动效性能回归)。

## 草稿与生命周期

移动端通过平台入口注入 `Settings.notebook` 默认工厂：竖版作业本目标约每行二十汉字、十六行；实际容量随所选字体变化。恢复草稿时保存字段优先，默认重置仍使用本平台工厂。桌面与 Web 使用普通默认工厂，业务工作区不直接读取操作系统类型。

`WorkspaceDocuments` 承担文档导入、预设序列化和背景检测，页面只接入系统文件选择与保存。缺失的预设字体保留当前字体，替换背景后的迟到检测结果不回写参数。

`WorkspaceStorage` 是可注入持久化接口；默认 `PreferencesWorkspaceStorage` 使用 SharedPreferences。`flutter.workspace` 保存文字、参数及插图映射，`flutter.preset` 保存参数预设，`flutter.api` 保存自定义 HTTP 服务地址。内置字体选择随参数保存，重连时按字体名称恢复，字体不存在时回退到可用字体。上传字体通过独立的 `UploadedFontStorage` 保存：原生端写入应用支持目录，Web 写入 IndexedDB；草稿只记录是否使用上传字体，字体二进制不写入 SharedPreferences。移除上传字体或改选内置字体会同步清除保存的上传文件。背景文件与生成图片仍是会话资源。

`Workspace.edit()` 延迟 400 ms 保存；`persist()` 立即捕获当前快照并加入串行写入队列，后写快照不能被较慢的旧写覆盖。移动应用进入 inactive、paused 或 detached 时由页面调用 `persist()`；`dispose()` 也提交最后快照并关闭 API。操作系统强制结束进程无法保证执行 Dart 清理回调，主动生命周期保存用于减小丢失窗口。

精调草稿在主快照中保留当前布局、调整参数和引擎提供的旧版布局键。`flutter.workspace.fine` 保存旧客户端重写快照时无法保留的布局信息和透明度渐变。旧版仅重存草稿时，新版可恢复原布局；旧版修改了调整参数时，保留旧布局与最新调整，仅给仍存在且参数相同的字块恢复渐变。被删除的调整不会恢复。新版需要从支持回退键的引擎取得对应页面，才能为此前保存的 fine-4 草稿补齐旧版布局键。

恢复草稿时按字段校验类型，损坏设置或插图条目不会清空其它可读内容。持久化实现可在测试中替换为内存实现，覆盖写入顺序、失败恢复和退出保存。

## 任务与资源

Rust 的 `handwriting-core::generation` 统一编排渲染、逐页 PNG 编码和 PDF／ZIP 导出，并在开始、逐页处理与完成边界检查取消。输出通过 writer 或逐页回调交给平台；核心不管理 HTTP 响应、应用私有路径或任务数据库。服务端继续负责 JSON／PNG 响应封装、SQLite 队列、下载租约和临时文件提交；移动端负责私有任务目录与原生 worker。PDF／ZIP 写入临时文件后才提交，失败与取消由入口清理任务产物。

两个入口都返回 `task_stage` 和 `pages_completed`，分别表示实际执行阶段与已编码页数。Flutter 展示阶段、页数和不定进度指示；保留的 `task_progress` 字段用于协议兼容，不作为精确完成比例。服务端读取旧任务记录时，缺失页数按零处理。

生成任务有独立代次。提交、状态查询、预览和导出返回后都确认该代次仍有效；取消、销毁后的迟到响应不能覆盖界面，也不能清除后续任务的 busy 状态。引擎支持取消时，提交尚未返回也可先取消，待任务 ID 返回后补发取消。

连接探测也使用独立代次，旧服务的迟到响应不能覆盖新连接。生成期间不替换 API。关闭工作区会关闭客户端并释放图片、上传文件和导出字节引用。预览保留上一份成功结果，新的生成失败或取消时仍可查看。

写字机导出通过 `Workspace.generateWriterStudio` 复用普通导出的正文、底纸、字体和微调。能力来自当前引擎的 `capabilities.writerstudio`，重连时先清空。任务调度、进度和取消由 `GenerationViewModel` 统一管理。单独的交付回调接收工程字节，不覆盖常规预览、PDF 或 ZIP。

笔路预览使用 `writerStudioRevision` 和提交时的正文校验有效性。只改变墨色、整体笔画粗细或局部微调时，常规排版可以复用，写字机工程仍需重新生成。中文、英文和数字的独立粗细设置随排版请求提交。切换引擎、字体、背景后也要丢弃旧结果。联调命令见 [WriterStudio 接入说明](writerstudio.md)。

写字机预览从 `models/writerstudio_project.dart` 读取原始工程、核对笔宽和页号、验证静态对象和路径，再换算为左上原点的毫米坐标。`widgets/writerstudio_preview.dart` 只为当前页构造绘图路径，按需区分原生线条、中心线、补线和空程。保存工程时沿用原始字节，导出 SVG 时直接将当前页的毫米坐标按对象分组写入单线图。翻页、平移、放大和查看空程均在本地完成，不会改写保存的文件。大文件通过 Flutter `compute` 解析，在支持 isolate 的平台上可避免占用界面线程。

## 引擎各入口的职责

HTTP 请求先由 `crates/handwriting-server/src/access.rs` 检查来源、凭据与请求频率。`render_job.rs` 处理生成请求，队列状态由 `tasks.rs` 持有。移动端在 `handwriting-bridge/src/api.rs` 暴露 C ABI，后台生成、取消检查和成品发布集中在 `api/worker.rs`。

共享引擎在 `handwriting-core/src/render/` 中分别处理段落换行（`paragraph.rs`）、单行墨迹边界和缩放（`line.rs`）与字形组合（`composition.rs`）。分页与进度回调由外层渲染流程按顺序驱动。MCP 的保存和预览入口位于 `panache-mcp/src/save.rs` 和 `preview.rs`，逐字调整与局部评审分别位于 `engine/adjustments.rs` 和 `review/local.rs`。

## 扩展约定

界面局部状态留在组件；跨区域业务状态放入工作区，纯文本与数学转换放在 `utils/`，持久化放在存储适配器。新增服务能力通过 API 契约适配各平台，避免在 UI 中按操作系统复制业务逻辑。任务相关测试使用可控制 Future 的 API 替身验证异步顺序；公式转换同时验证 Dart 与 Rust 实现及真实引擎输出。

`utils/course_latex.dart` 识别课程命令和它消费的参数。`utils/siunitx_latex.dart` 负责数值及 SI 单位的前缀、因子、分母和幂。调用方通过课程转换入口处理未识别的原文。

数学转写的语义边界、课程测试和可复查图集入口见[数学支持与验证](math-support.md)。

字体持久化由 `services/uploaded_font_storage.dart` 选择平台。原生文件和浏览器 IndexedDB 实现均依赖 `font_storage_contract.dart` 的读写接口和二进制格式。

## 应用更新边界

`services/updates/` 独立管理版本比较、Release 契约、检查状态与下载生命周期，不将网络或安装过程放入工作区。平台宿主通过条件导入隔离浏览器与原生能力，更新卡片仅负责展示和用户操作。

原生版本默认读取安装包元数据。iOS 和 macOS 的发布构建优先使用编译时注入的完整版本号，以保留预发布后缀。Web 编译版本和部署 `build_id` 由构建入口同时注入。Android 下载层可根据 APK 清单选择 gzip 传输，校验压缩包和解压后的 APK。系统安装适配器只接受更新缓存目录中的 APK，并检查包名和实际版本码。系统负责升级签名及安装确认。iOS 仅引导用户前往发布页，未签名 IPA 需[个人签名后安装](ios.zh-CN.md)。

`app/updater/` 是独立的纯 Dart 工程，使用原生 AOT 可执行文件承担桌面事务、归档校验、安装切换、健康确认与恢复；运行应用无需 Dart 或 Python。进程身份和升级协议共用 `updater_failure.dart` 中的错误类型，协议读取进程身份时沿用相同的错误码。平台文件与进程身份操作通过受限 FFI 适配，归档解析使用 `archive`。Flutter 平台宿主负责下载和准备助手，工作区负责保存与首帧确认，退出入口可取消；安装助手不负责编辑器状态。

桌面更新按一次用户确认串联操作：先验证大小、SHA-256 与安装能力，准备完成且工作区保存成功后，助手等待旧界面和后端退出，再切换版本并等待健康确认。另一同入口实例仍运行时拒绝更新。Windows 使用稳定启动器与版本目录；Linux 和非沙盒 macOS 使用原子目录交换；沙盒、权限或文件系统受限时提供手动入口。启动检查可持久关闭，界面与任务恢复不等待网络。平台行为和 Web 构建入口见[应用更新](app-updates.md)。

删除线默认关闭，开关独立于概率与粗细参数；关闭时提交的概率为零，保留用户设置以便重新开启。预设保存开关状态；旧预设通过原有概率推导开关，保留既有生成行为。参数分组保持子树，折叠与展开不重置输入；系统减少动态效果时立即完成展开。
