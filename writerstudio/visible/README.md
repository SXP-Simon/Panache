# 极淡笔迹和不可见的导线

![原稿与离线回放](alpha.png)

同一条导线，用 Panache 导出透明 PNG 核对全页 Alpha，再送 WriterStudio 0.4.5 生成 G-code 并用 0.35 mm 圆头笔模拟。

| 输入 | 原稿 | 旧混合模式 | 修复后 |
| --- | --- | --- | --- |
| 浓度扰动 200，种子 9，纸面 460 × 310 px | 全透明 | 67.5653 mm 导线 | writerstudio_blank |
| 不透明度 1%，颜色 Alpha 为 1，普通及精调两种布局 | 全透明 | 42 mm 导线 | writerstudio_blank |
| 常规浓度和不透明度 | 可见 | 42 mm 导线 | 工程内容一致 |

原稿全透明时不生成工程。图中相应位置的留白代表生成被拒绝。修复前会错误落笔的工程不作为试写样稿提供。

运行 `cargo test --locked -p handwriting-core --test writerstudio_hybrid`。对照用例分别是 `sampled_zero_concentration_does_not_turn_into_a_wire` 和 `transparent_ink_does_not_turn_into_solid_wires`。
