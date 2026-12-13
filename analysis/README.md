# 复现笔迹分析样张

全部样张使用 Panache 原生渲染和几何测试夹具。photo.jpg 是合成的测试图，不是真人或实拍笔记。应用测量不要求 Python。

1. 在仓库根目录准备 Rust 构建和 MCP stdio 测试环境，构建文字预处理 worker，运行 cargo build --locked -p panache-mcp -p handwriting-bridge。配置 PANACHE_FONT_DIR 指向 assets/font_assets，PANACHE_MARKDOWN_WORKER 指向 app/web/prepare-text-worker.js，PYTHONPATH 指向 crates/panache-mcp/tests 的绝对路径。Python 测试解释器需要 MCP 和 Pillow。
2. 在仓库根目录执行 python <样张目录>/render_sheet.py target/debug/panache-mcp.exe。该操作写出固定种子的 sheet.png，原始实验使用基础分支的二进制程序生成此页。
3. 如需重新合成测试照片，把 fixture.rs 作为 crates/handwriting-core/examples/profile_fixture.rs 临时示例运行 cargo run --locked -p handwriting-core --example profile_fixture -- <样张目录>。已有 photo.jpg 可直接用于下一步。
4. 运行 python <样张目录>/run.py target/debug/panache-mcp.exe 比较同稿初始样式与三套候选参数。Linux 或 macOS 去掉 .exe。脚本会更新样张目录中的输入、测量结果和试写 PNG。metrics.json 为 Windows debug 的单次本地 stdio 调用耗时，含传输，未计入编译和启动。
5. Windows 可运行 python <样张目录>/ffi_check.py 检查原生动态库取消与重试。abi.json 的峰值按包含 Python 在内的完整进程统计。

sheet.json、guided.json、notes.json 来自同一张原生渲染的采集表，经 HTTP 以目标字号 48 分别调用。带 -mcp 后缀的 JSON 为目标字号 38 的 MCP 调用。普通笔记验收另外使用 morning-base.png 和 evening-base.png 两份含公式的混排页，按 notes 模式和字号 38 通过 HTTP 调用。笔记测出的墨迹组数并非字数。
