"""Use Panache's mcp_client.py in PYTHONPATH, PANACHE_FONT_DIR pointing at pinned OFL sources."""
import asyncio,sys,json,os,time,hashlib
from zipfile import ZipFile
from tempfile import TemporaryDirectory
from pathlib import Path
from mcp_client import call,isolated_session

root=Path(__file__).resolve().parent
texts={
'morning':"""自然觀察　雨後的山路
四月十二日　早上七時　小雨轉晴

山上的雨停了，木橋下的水還在流。
我和小明站在橋上，一人看水，一人看表。
小明把葉子放在水中，我記下時間。

第一次　十秒走了三公尺。
第二次　十二秒走了三公尺。
第三次　八秒走了三公尺。
三次的平均時間是十秒。
總路程除以總時間　$v=\\frac{3}{10}=0.3$ 公尺每秒

下山時，風從水面吹來。第一片葉子
早已不見，第二片還在石頭旁打轉。""",
'evening':"""晚自習　月光下的影子
今天在操場上，我們玩了一個小遊戲。

兩個人在地上標出影子的末端。
一人站在原地，另一人慢慢向前走。
月光和路燈的光落在同一塊地上，
人的影子有時很長，有時又很短。

假設地面水平，身高一點六公尺，
影長是一點二公尺，從頭頂到影子的
末端有多遠？
$d=\\sqrt{1.6^2+1.2^2}=2$ 公尺

回到教室時，月亮已在窗的另一邊。
明天再去看看，影子會留在原地嗎？"""
}
fonts={'morning':'JasonHandwriting1.ttf','evening':'ChenYuluoyan-2.0-Thin.ttf'}
async def run(name,modes):
    source=dict(markdown=texts[name].replace('\n','  \n'),style=dict(font=fonts[name],font_size=(43 if name=="morning" else 50),seed=71,ink='#233957',math_writing_style='loose'))
    paper=dict(width=1040,height=1210,top_margin=42,bottom_margin=42,left_margin=72,right_margin=54,line_spacing=82,word_spacing=2,paper='plain',font_size_sigma=1,line_spacing_sigma=2,word_spacing_sigma=0.6,perturb_theta_sigma=0.024,perturb_x_sigma=0.6,perturb_y_sigma=0.7,ink_depth_sigma=4,strikethrough_probability=0)
    steps={'base':(0,0,False,False),'flow':(54,48,True,False),'daily':(54,48,True,True),'strong':(100,100,True,True)}
    if 'audit' in modes:
        source['markdown']='  \n'.join(' '.join(c*5 for c in '的明月人山水木一二三大小天地在字和中下雨光年來日風'[i:i+3]) for i in range(0,25,3))
        steps['audit']=(54,48,True,True)
    manifest={'save_section':source,'paper':paper,'modes':{},'pack':name+'.panache-hand.json'}
    with TemporaryDirectory() as temp:
        async with isolated_session(Path(sys.argv[1]).resolve(),Path(temp)) as (client,_):
            result=await call(client,'save_section',**source)
            key=dict(draft_id=result.structuredContent['draft_id'])
            rev=1
            for mode,(rhythm,space,pressure,pack) in steps.items():
                if mode not in modes:continue
                patch=dict(writing_rhythm=rhythm,optical_spacing=space,math_pen_dynamics=pressure)
                manifest['modes'][mode]=dict(changes=patch,samples=pack)
                data=dict(hand_samples_path=str(root/manifest['pack'])) if pack else {}
                result=await call(client,'tune_handwriting',**key,expected_revision=rev,changes=paper|patch,**data)
                rev=result.structuredContent['revision']
                start=time.perf_counter()
                export=await call(client,'export_handwriting',**key,revision=rev,format='zip')
                with ZipFile(export.structuredContent['path']) as z:
                    print(name,mode,z.namelist(),flush=True)
                    png=z.read("0.png")
                    (root/f'{name}-{mode}.png').write_bytes(png)
                    manifest['modes'][mode].update(png_bytes=len(png),pages=len(z.namelist()),sha256=hashlib.sha256(png).hexdigest())
            if 'audit' not in modes:
                (root/f'{name}.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding='utf8')
async def main():
    for name in fonts:
        if name in sys.argv:await run(name,sys.argv[2:])
asyncio.run(main())
