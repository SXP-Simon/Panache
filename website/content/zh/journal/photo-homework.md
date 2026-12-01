# 在拍下的纸上写一份作业

一份手写作业要看起来自然，字不能只是“印”在照片上。它得从每行横线的左端起笔，跟着拍摄角度一起倾斜，在照片远处的失焦里一起变软。表格的格线要落在纸上的横线之间，流程图的箭头和电路里的元件也要像同一支笔画出来的。

下面四张样张都由 AI 客户端调用 Panache 写在手机拍的作业纸上，字体为李国夫手写体。

| 进程状态转换图 | 银行家算法 |
| --- | --- |
| [![横线纸照片上的进程状态转换图和逐条说明，字迹逐行落在横线上](asset:examples/process-states-dcae4fb2a3de.webp)](asset:examples/process-states-dcae4fb2a3de.webp) | [![横线纸照片上的银行家算法资源分配表和安全序列推算，表格行与纸上横线对齐](asset:examples/bankers-algorithm-50dc74821414.webp)](asset:examples/bankers-algorithm-50dc74821414.webp) |

## 每一行都从横线起笔

纸张照片很少是正的。Panache 先找出纸上的横线，再按每条线自己的起点、终点和弯折排字。字距和字高跟着格子走，所以近处的行宽一些，远处的行窄一些。整页排完后，还会逐行检查墨迹有没有压到印好的横线上。

## 图也用同一支笔

表格、流程图和电路图不是贴上去的图片，而是由手写引擎按正文字体的笔宽画出来，线条中段带一点手写的起伏。节点文字、元件标注和单位里的 Ω、μ 也都用同一套笔迹写成。

| 流程图近景 | 电路图近景 |
| --- | --- |
| [![流程图近景：节点、箭头和标签随纸面透视倾斜](asset:examples/process-states-detail-4d6d2092bf9d.webp)](asset:examples/process-states-detail-4d6d2092bf9d.webp) | [![电路图近景：开关、电阻、电容和电源落在点线之间](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp)](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp) |

## 让墨迹融进照片

新写的字可以随周围的纸色和清晰度变化：墨色贴近局部的光照，失焦的角落一起变软，原照片本身不改动。导出前，还可以用「PNG 成稿柔化」的两点渐变，让整页从清楚过渡到模糊。

想自己试试，工作台里的做法见[写在拍下的纸上](site:guide/photo-paper)；想让 AI 客户端代劳，见[连接 AI 客户端](site:guide/ai-client)。
