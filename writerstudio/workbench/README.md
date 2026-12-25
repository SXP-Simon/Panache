# 从工作台拿到第一份写字机工程

使用 Flutter 3.47.5 的组件测试离屏渲染。入口、设置和工程画面都来自应用本身。模拟引擎回执载入 [两页原稿](../project/multi.txt) 对应的[实际工程](../project/multi.wsproj)。系统文件选择器由测试替身接管，测试对比了请求保存的原始字节。

| 操作 | 桌面 | 手机 |
| --- | --- | --- |
| 找到入口 | [并列导出](desktop-entry.png) | [导出菜单](mobile-entry.png) |
| 量纸和笔、选范围 | [设置与画面](desktop.png) | [单独的设置页](mobile-settings.png) |
| 检查墨迹 | [翻到第二页](desktop-next.png) | [深色主题](mobile.png) |
| 检查空程 | [桌面](desktop-travel.png) | [手机](mobile-travel.png) |

[英文界面](english.png) 和 [错误画面](errors) 也一并记录。错误码由测试注入，便于每次重复检查。可对照[第一版手机入口](before/mobile-entry.png)和[第一版空白页提示](before/blank-zh.png)。重点看错误发生后能否保留参数、回到操作区重试。

## 复现

在本组代码分支的 app 目录，用绝对路径指向下载的 `pr-assets/writerstudio` 目录。执行以下命令，其中 `PROOF` 请改为该目录路径。

```bash
export PANACHE_WRITERSTUDIO_GALLERY="$(mktemp -d)"
export PANACHE_WRITERSTUDIO_PROJECT="$PROOF/project/multi.wsproj"
export PANACHE_WRITERSTUDIO_SOURCE="$PROOF/project/multi.txt"
flutter test --no-pub test/writerstudio_dialog_test.dart test/writerstudio_project_test.dart
```

本次共 27 项通过，其中 3 项输出界面图。图中笔宽按实际毫米比例模拟。纸张、墨水、笔压和机械误差仍需用真机试写。
