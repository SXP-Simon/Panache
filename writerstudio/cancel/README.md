# 网络慢时，停止到底有没有成功

真实 Flutter 对话框、Workspace 和任务状态模型，使用测试 API 延迟停止确认 3 秒。第一次请求模拟超时，第二次确认停止。没有让生产服务真的超时。

| 步骤 | 修正前 | 修正后 |
| --- | --- | --- |
| 超过一次轮询，仍在等确认 | [手机](before/mobile-zh-01-wait.png) · [桌面](before/desktop-en-01-wait.png) | [手机](after/mobile-zh-01-wait.png) · [桌面](after/desktop-en-01-wait.png) |
| 第一次停止超时 | [手机](before/mobile-zh-02-failed.png) · [桌面](before/desktop-en-02-failed.png) | [手机](after/mobile-zh-02-failed.png) · [桌面](after/desktop-en-02-failed.png) |
| 再次停止得到确认 | 入口已消失 | [手机](after/mobile-zh-03-stopped.png) · [桌面](after/desktop-en-03-stopped.png) |

运行 `flutter test --no-pub test/writerstudio_cancel_test.dart test/writerstudio_dialog_test.dart` 可核对两种时序。一种是第一条请求迟到后成功，另一种是第一条请求超时、第二条成功。两个场景都只提交一份生成任务，确认停止前禁用更新。
