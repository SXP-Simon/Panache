# 什么时候可以说文件保存好了

应用调用 `file_saver` 0.7.0 的 `saveAs`。Web 实现构造浏览器下载请求，触发链接点击后即可返回 `Downloads`。这时浏览器可能还没有询问放在哪里。实际下载是否成功，需要在浏览器下载记录中查看。

| | 原生系统返回保存成功 | Web 已发出请求 |
| --- | --- | --- |
| 中文 | ![原生中文](zh-native.png) | ![网页中文](zh-web.png) |
| English | ![Native](en-native.png) | ![Web](en-web.png) |

这些是 **Flutter 离屏文案和排版检查**。测试显式传入 web 开关，在真实的工作台和同款 SnackBar 上显示本地化字符串，未启动浏览器，也不能证明浏览器把文件保存到了磁盘。系统取消、写失败后重试与最终确收由独立的文件通道测试验证。真实 Linux 桌面落盘另见 [GTK 实测](../resize/linux)。

在对应代码版本的 app 目录复核行为。生成图时，可以在临时副本中使用 `test/writerstudio_dialog_test.dart` 内 `void main()` 之前的测试依赖及夹具，加上 [messages.dart](messages.dart) 中的入口，设置 `PANACHE_WRITERSTUDIO_GALLERY` 为已创建的空目录。

```bash
flutter test --no-pub test/writerstudio_dialog_test.dart --name 'native save|browser download'
```
