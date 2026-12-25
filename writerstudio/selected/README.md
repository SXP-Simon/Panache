# 单独导出下一页

极端排版样本，不建议用它试写。画布 1940 × 1780 px，6 px 字号，行距 9 px，种子 23，纸宽 148 mm。第一页有五幅密集虚线电路图，每幅 6032 条原生线，共 30160 条，超过单页限制 25000。第二页只有一个字母和一条导线。

![排版压力样本](dense.png)

| 调用 | 修复前 | 修复后 |
| --- | --- | --- |
| 选第 2 页，普通排版 | writerstudio_limit | [选中的页](second-false.wsproj)，共两条路径 |
| 选第 2 页，逐字精调 | writerstudio_limit | [选中的页](second-true.wsproj)，共两条路径 |

![第二页原稿与回放](pick.png)

图为局部放大。两次导出都保留原稿页码 2，WriterStudio 0.4.5 回读后各有两段落笔。字母太小，0.35 mm 实物笔宽模拟后几乎成了一个点。这里用它验证选页和笔宽极限，日常使用请放大字号。

Rust 的最小回归用例把第二页简化为单个 A。整稿超限时，只选第 2 页应能成功，且混合输出与该页中心线几何逐点相同。

```sh
cargo test --locked -p handwriting-core --test writerstudio_hybrid dense_previous_pages
```
