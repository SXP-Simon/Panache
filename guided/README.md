# 屏幕引导采集

采用自编的自动化手势测试字形，不代表真人生物特征。Flutter 的 24 次输入实际经过录字画板，模拟时序仅用于测试。start.png、ui.png、review.png 和 library.png 分别为开始、写到第 7 字、查看和保存。input.json 为保存的档案，不含时间或笔压。

sheet.png 是录入数据在 Flutter 画布上生成的 1200×800 透明图，经本机 Windows C ABI 分析，mode 为 guided，target_size 为 48。返回值为 result.json，将首选 changes 覆盖到原档案获得 selected.json。两张预览都使用应用的 renderProfilePreview 方法、霞鹜文楷.ttf、seed 0 和“明月照山河，天地入画。”。after.png 使用 selected.json，before.png 只移除其中的 hand_samples。原稿、字号和其他设置一致。

从 app 运行 flutter test --no-pub test/guided_handwriting_test.dart，可验证采集 24 字、撤销和回退、保留增补、时间与笔压、本机存储及导出隔离。自动化测试使用更简单的笔画，不复刻本图形状。
