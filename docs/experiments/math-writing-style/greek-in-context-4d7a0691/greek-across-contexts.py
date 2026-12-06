"""Compare each Greek letter in isolation, a denominator and a subscript."""
import argparse
import asyncio
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image, ImageDraw, ImageFont

LETTERS = {"xi":"ξ", "zeta":"ζ", "nu":"ν"}
CONFIGS = {
    "li38": ("李国夫手写体.ttf", 38, 23),
    "li22": ("李国夫手写体.ttf", 22, 23),
    "qing22": ("青叶手写体.ttf", 22, 71),
}
MODES = ("neat", "loose")
CONTEXTS = ("裸字", "分母", "下标")
PAPER = {"width": 890, "height": 485, "left_margin": 38, "right_margin": 38,
         "top_margin": 30, "bottom_margin": 30, "line_spacing": 108, "paper": "plain"}

def case(letter):
    symbol = "\\" + letter
    expressions = (symbol, rf"\frac{{1}}{{{symbol}}}", rf"x_{{{symbol}}}")
    return "\n\n".join("$" + r"\quad ".join([entry] * 5) + "$" for entry in expressions)

def line_crops(mask):
    rows = [y for y in range(mask.height) if mask.crop((0,y,mask.width,y+1)).getbbox()]
    split = [0] + [(i+1) for i,(a,b) in enumerate(zip(rows,rows[1:])) if b-a > 28] + [len(rows)]
    assert len(split) == 4, (split,mask.getbbox())
    return [mask.crop((0, rows[a], mask.width, rows[b-1]+1)) for a,b in zip(split,split[1:])]

def plate(output, config, masks, fonts, scale=1):
    font, size, seed = CONFIGS[config]
    columns=[126,422,422]
    left=[16,143,565]
    row_data={}
    for key in LETTERS:
        for i in range(len(CONTEXTS)):
            row_data[key,i]=[
                masks[key,mode][i].crop(masks[key,mode][i].getbbox()) for mode in MODES
            ]
    heights={k: max(32, max(m.height for m in v)*scale+8) for k,v in row_data.items()}
    board=Image.new("RGB",(sum(columns)+31,135+sum(heights.values())+34*len(LETTERS)),"white")
    draw=ImageDraw.Draw(board)
    draw.text((16,10),"同一个字 · 裸字、分母与下标",font=fonts(29),fill="#203d4a")
    show = "原始像素" if scale==1 else f"按原像素放大 {scale}×"
    draw.text((16,48),f"{font[:-4]} · {size} px · 种子 {seed} · 每格连续写五次 · {show}",
              font=fonts(17),fill="#43626b")
    for x,mode in zip(left[1:],("工整","潦草")):
        draw.text((x,79),mode,font=fonts(22),fill="#254e62")
    y=113
    for key,letter in LETTERS.items():
        draw.line((16,y,board.width-16,y),fill="#bccbd1")
        draw.text((16,y+4),letter,font=fonts(23),fill="#203d4a")
        y+=34
        for i,label in enumerate(CONTEXTS):
            draw.text((20,y+4),label,font=fonts(17),fill="#43626b")
            for x,mask in zip(left[1:],row_data[key,i]):
                if scale>1:
                    mask=mask.resize((mask.width*scale, mask.height*scale),Image.Resampling.NEAREST)
                assert mask.width < columns[1]
                board.paste("#212427",(x,y+3),mask)
            y+=heights[key,i]
    board.crop((0,0,board.width,y+12)).save(output,optimize=True)

async def run(args):
    repo,binary,output=args.repo.resolve(),args.binary.resolve(),args.out.resolve()
    sys.path.insert(0,str(repo/'crates/panache-mcp/tests'))
    from mcp_client import call, isolated_session, open_db
    output.mkdir(parents=True,exist_ok=True)
    fonts=lambda size: ImageFont.truetype(str(repo/'assets/font_assets/霞鹜文楷.ttf'),size)
    manifest={"commit":args.commit,
              "sha256":sha256(binary.read_bytes()).hexdigest(),
              "paper":PAPER,"groups":{}}
    with TemporaryDirectory() as temp, ZipFile(output/'original-pages.zip','w') as pages:
        home=Path(temp)
        async with isolated_session(binary,home) as (client,_):
            for config,(font,size,seed) in CONFIGS.items():
                masks={}
                record={"font":font,"size":size,"seed":seed,"cases":{}}
                for letter in LETTERS:
                    markdown=case(letter)
                    inputs={"source":markdown}
                    for mode in MODES:
                        style={"font":font,"font_size":size,"seed":seed,"math_writing_style":mode,
                               "transparent_background":True}
                        draft=(await call(client,"save_section",markdown=markdown,style=style)).structuredContent["draft_id"]
                        rev=(await call(client,"tune_handwriting",draft_id=draft,expected_revision=1,
                                        changes=PAPER)).structuredContent["revision"]
                        export=(await call(client,"export_handwriting",draft_id=draft,revision=rev,format="zip")).structuredContent
                        assert export["pages"]==1
                        name=f"{config}/{letter}-{mode}.png"
                        with ZipFile(export["path"]) as z:
                            png=z.read("0.png")
                        with open_db(home) as db:
                            prepared,=db.execute("SELECT prepared FROM sections WHERE draft=? ORDER BY revision DESC LIMIT 1",[draft]).fetchone()
                        assert prepared.count(LETTERS[letter])==15 and "\\" not in prepared,prepared
                        ink=Image.open(BytesIO(png)).getchannel("A")
                        bounds=ink.getbbox()
                        assert bounds and bounds[0]>0 and bounds[2]<ink.width and bounds[3]<ink.height
                        masks[letter,mode]=line_crops(ink)
                        pages.writestr(name,png)
                        inputs[mode]={"prepared":prepared,"page":name,"bbox":list(bounds),
                                      "sha256":sha256(png).hexdigest()}
                    assert inputs["neat"]["prepared"]==inputs["loose"]["prepared"]
                    record["cases"][letter]=inputs
                plate(output/f"{config}.png",config,masks,fonts)
                if size==22:
                    plate(output/f"{config}-2x.png",config,masks,fonts,2)
                manifest["groups"][config]=record
    (output/"manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+"\n",encoding="utf8")

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    for flag in ("repo","binary","out"):
        parser.add_argument("--"+flag,type=Path,required=True)
    parser.add_argument("--commit",required=True)
    asyncio.run(run(parser.parse_args()))
