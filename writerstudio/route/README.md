# 同样的墨迹，少走多少空程

![绿色为落笔，橙色为相邻落笔段间的移动](route.png)

左图和 [weight](../weight/) 使用相同工程，右图为优化后工程。样张 a 和 b 分别是李国夫手写体配 Kalam、云烟体配 Patrick Hand。off、light、full 代表单线、轻补、充分补偿。两边都用 WriterStudio 0.4.5 的 generate_from_document 默认参数。图内只连接相邻笔画的结束点与起始点，标题里的长度按 WriterStudio 的 travel_length 统计。没有实机计时。

travel.json 中 down 是最终落笔段数，ink 是落笔长度，air_before 和 air_after 是前后空程，单位毫米。将两边的工程路径和回放路径分别转为保留重复次数的集合。每个元素为一整条有方向的点列，六组全部相等。运行下面的脚本复核，需安装对应版本的 WriterStudio 及依赖。

```sh
python check.py
```
