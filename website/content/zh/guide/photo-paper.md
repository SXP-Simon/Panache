# 写在拍下的纸上

练习纸、信纸、作业本，拍一张照片就能当底纸。字迹落在原纸的横线上，导出的图片也保留照片里的纸色和质感。

| 斜拍的无横线白纸 | 花影下的白纸 |
| --- | --- |
| [![木桌上的斜拍白纸，手写代码、基本块与流程图沿纸边排列](asset:examples/angled-sheet-5ad065421e7c.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/922b6c7303c6a1d86271e42929bb316eb9c953bb/screenshots/worksheet-lettering/round-7/worksheet.png) | [![花头遮住部分右侧纸边，手写作业与流程图避开花头](asset:examples/flower-shadow-a07835481c3a.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/1aea40070e551868368842392ca349a823d95de0/screenshots/worksheet-lettering/round-8/worksheet.png) |

底图摄影 · [Kaboompics](https://www.pexels.com/photo/empty-paper-sheet-on-wooden-table-4207708/) · [Andrzej Gdula](https://www.pexels.com/photo/white-printer-paper-on-brown-wooden-table-11485123/)

## 上传并识别

1. 在「纸张」点「上传背景」，选一张 PNG 或 JPG。尽量让整张纸入画，光线均匀，横线清楚。
2. 上传后会自动识别横线，设置边距和行距；纸面较斜时会先校正。换了参数想重来，点「识别边距和行距」。
3. 生成预览。字落的位置不合适时，在预览里点「不满意排版？」，用「框选」或「自由圈选」圈出可以书写的区域。上下边对准第一条和最后一条可写横线，核对「书写行数」后选「应用书写区域」。

## 精修个别字

生成预览后打开「精细编辑」，点选单字，或用框选、圈选选中一组字：

- 「移动」挪位置，「浓淡」和「局部墨色」让新字更贴近原纸上的笔迹。
- 「四角透视」拖动四角，整组字随外框变形，适合贴合斜拍的纸面。
- 打开「吸附横线」后，移动的字会对齐纸上的横线。

手机上可以点「全屏编辑」。

## 交付前

打开「导出设置」，按需要调整以下选项。

- **PNG 成稿柔化**：照片远处常常有些失焦。选「均匀」整体柔化，或选「两点渐变」，在纸面上点出「起点 A」和「终点 B」，让柔化从清楚过渡到模糊。它作用于预览、单页 PNG 和图片 ZIP，PDF 不受影响。要精修单字时，先把它设为「关闭」。
- **只要墨迹**：打开「透明 PNG（仅保留墨迹）」，得到去掉底纸的字迹，可以叠进海报或其他图片。
- **相机信息**：导出会保留照片的相机与曝光信息，GPS 和拍摄时间不会带出。缺失的项目可在「底纸拍摄设备」补录，详见[预览、精修与导出](site:guide/preview-export)。

## 交给 AI 客户端做更细的排版

上面两张样张由 AI 客户端调用 Panache 排出。桌面版的本地 MCP 可以逐行标出横线的起止点和弯折处，让字迹按透视排列；新落的墨迹可以随局部纸色和远近焦点变化；成品还能和底纸逐行对照，检查有没有压线。连接方法见[连接 AI 客户端](site:guide/ai-client)。
