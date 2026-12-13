# 从照片分析

source.png 是同一张程序渲染的采集表，不是实拍。ui.png、sheet.png 和 edit.png 是 Flutter 真实组件的档案入口、采集入口和档案编辑页。before.png、after.png 为相同采集表的前两位候选，真实 Flutter 组件回放了本机 Windows FFI 的测量和试写响应。Android 风格的拍照按钮通过 Flutter 组件渲染，未在手机相机上实拍。

将 PANACHE_SHEET 指向 source.png，PANACHE_MEASURE_HTTP 指向测试引擎，PANACHE_MEASURE_LIBRARY 指向编译完成的同平台桥接动态库。从 app 运行 flutter test --no-pub test/handwriting_measurement_live_test.dart。未配置的传输方式会跳过。

true.json 是 FFI 测量，false.json 是 HTTP。true-0.png、true-1.png 是 FFI 试写，false-0.png、false-1.png 是 HTTP 试写。两个对应 PNG 的 SHA-256 一致。target_size 48，seed 0，正文为“明月照山河，天地入画。”。
