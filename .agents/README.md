# Panache 开发环境

`.agents/environment.json` 的安装入口和手动安装使用同一条命令。安装不会启动服务。首次运行需要网络、可写的工作目录和足够的磁盘空间。Linux x86_64 可自动安装两套 SDK，其他平台请预装对应版本并使用 Bash。

```bash
# 在仓库根目录安装或刷新
bash .agents/setup-environment.sh

# 在每个新 Bash 终端加载本次安装的工具
source "${PANACHE_ENV_DIR:-.agents/.local}/activate"
cargo run --locked -p handwriting-server
```

服务默认只监听本机 5006 端口。另开终端，加载同一份 activate，运行 `curl -fsS http://127.0.0.1:5006/api/health`，确认 `rendering_available` 为 true。要由服务托管页面，先运行 `python3 scripts/build-flutter-web.py`，再启动服务。调试和测试命令见 [AGENTS.md](../AGENTS.md)。

## 安装范围

默认准备 Rust 1.94.1（含 rustfmt、Clippy）、Flutter 3.47.5 / Dart 3.13.4、Web 资源、更新助手、应用依赖和文本 Worker。按锁文件获取依赖。若锁文件过期，先在开发分支核对变更。脚本还会准备官网、MCP 测试的 Python 虚拟环境，并在 Linux 尝试准备桌面依赖。

| 环境变量 | 默认值 | 用法 |
| --- | --- | --- |
| `PANACHE_DESKTOP` | `auto` | Linux 自动尝试安装桌面和 PDF 工具，缺少桌面依赖时提示。设为 `1` 要求这些依赖齐全，`0` 跳过桌面准备。 |
| `PANACHE_APT` | `auto` | 在有权限的 Debian / Ubuntu 上按需使用 apt-get。设为 `0` 禁止安装系统包。 |
| `PANACHE_WEBSITE` | `1` | 安装 website/requirements.txt。设为 `0` 跳过。 |
| `PANACHE_MCP` | `1` | 安装 MCP Python 客户端、Pillow 和 fonttools。设为 `0` 跳过。 |
| `PANACHE_ENV_DIR` | `.agents/.local` | 保存安装的 SDK、虚拟环境和 activate。跨终端复用时建议指定当前用户独占的绝对路径。 |
| `FLUTTER_HOME` | 自动查找 | 指定已有 SDK 的根目录。也会检查 FLUTTER_ROOT 和 PATH。 |
| `PANACHE_FLUTTER_ARCHIVE` | 官方下载 | 可指定已下载的同版 Linux x64 tar.xz，仍使用脚本固定的 SHA-256 校验。 |

只开发 Web 和 Rust 且不能修改系统包时可运行

```bash
PANACHE_APT=0 PANACHE_DESKTOP=0 PANACHE_WEBSITE=0 PANACHE_MCP=0 bash .agents/setup-environment.sh
```

## 复用与排错

- 基础工具包括 Bash、Git、curl、tar、xz、unzip、Python 3、C/C++ 编译器和 make。建议 Python 3.12。Debian / Ubuntu 可预装 `ca-certificates git curl tar xz-utils unzip python3 python3-venv build-essential`。使用其他发行版时请先安装等效依赖。
- Linux 桌面额外需要 `clang cmake ninja-build pkg-config libgtk-3-dev poppler-utils`。无 root 或免密 sudo 权限的机器可以在基础镜像中预装。自动化桌面构建请显式设置 `PANACHE_DESKTOP=1`。
- 脚本优先复用匹配的工具，不切换已有 Flutter 仓库的版本，不改写 Shell 启动文件。共享的 Rust 安装通过 `RUSTUP_TOOLCHAIN` 选择版本。已有 rustup 可以补装缺少的工具链或组件。新装的 Rust 使用专用目录。
- 安装完成后再加载生成的 activate。它记录本机绝对路径，移动仓库或更换机器后重新运行安装。运行 `python3 website/build.py --out target/site` 可验证官网。MCP 其他工具的依赖和调用方法见 [MCP 文档](../crates/panache-mcp/README.md)。
- 升级 Flutter 时同时核对 CI、Dart 版本和 Flutter 官方 [Linux 发布清单](https://storage.googleapis.com/flutter_infra_release/releases/releases_linux.json) 中对应稳定版的归档校验值。SDK 镜像或下载失败时保留 TLS 和完整性校验。
