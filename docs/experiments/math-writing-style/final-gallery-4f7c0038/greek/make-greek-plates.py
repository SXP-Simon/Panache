"""Compose the Greek comparison plates from unchanged, exported masks and checked layout bounds."""
import argparse
import hashlib
import json
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

PAPER="#ffffff";INK="#242729";TYPE="#263b43";MUTED="#4f666c";RULE="#c0cdd0"
MODES=["neat","loose"]; WORD={"neat":"工整","loose":"潦草"}
class Book:
    def __init__(self,args):
        self.data=json.loads((args.out/"parameters.json").read_text(encoding="utf8"))
        self.out=args.out
        self.face=args.repo/"assets/font_assets/霞鹜文楷.ttf"
        self.cache={}
        self.names=dict(zip(self.data["lower"]+self.data["upper"],self.data["names"]*2))
        self.names.update(self.data["variants"])
        self.chars=self.data["lower"]+self.data["upper"]+"".join(self.data["variants"])
        self.configs={key:(Path(file).stem,size) for key,file,size in self.data["configs"]}
    def mask(self,k):
        entry=self.data["pages"][k]
        if k not in self.cache:
            with Image.open(self.out/entry["file"]) as im:
                assert hashlib.sha256(im.tobytes()).hexdigest()==entry["pixel_sha256"],k
                self.cache[k]=im.getchannel("A")
        return self.cache[k]
    def letter(self,key,mode,c):
        k=f"{key}-{mode}-single"; row=self.data["pages"][k]
        return self.mask(k).crop(row["tight_xyxy"][row["glyphs"].index(c)])
    def five(self,key,mode,c):
        number=self.chars.index(c); k=f"{key}-{mode}-repeat-{number//8+1:02}"; row=self.data["pages"][k]
        a=(number%8)*5
        assert row["glyphs"][a:a+5]==c*5
        return self.mask(k).crop(row["row_xyxy"][number%8])
    def formula(self,key,mode,slug):
        k=f"{key}-{mode}-{slug}";return self.mask(k).crop(self.data["pages"][k]["ink_bounds"])
    def text(self,sheet,xy,s,n=18,fill=TYPE):
        ImageDraw.Draw(sheet).text(xy,s,font=ImageFont.truetype(str(self.face),n),fill=fill)
    def sheet(self,w,h,title,caption):
        s=Image.new("RGB",(w,h),PAPER)
        self.text(s,(20,9),title,29);self.text(s,(21,53),caption,16,MUTED)
        return s
    def line(self,s,x,y,r):
        ImageDraw.Draw(s).line((x,y,r,y),fill=RULE)
    def ink(self,s,im,x,cy,scale=1,center=False):
        if scale!=1:
            im=im.resize((round(im.width*scale),round(im.height*scale)),Image.Resampling.LANCZOS)
        left=round(x-im.width/2) if center else round(x)
        top=round(cy-im.height/2)
        assert left>=0 and top>=0 and left+im.width<=s.width and top+im.height<=s.height
        s.paste(INK,(left,top),im)
    def save(self,s,p):
        p=self.out/p;p.parent.mkdir(exist_ok=True,parents=True)
        s.save(p,optimize=True)
    def alphabet(self,key,group,path):
        f,size=self.configs[key];symbols=self.data[group]
        kind="小写" if group=="lower" else "大写";scale=1.65 if size==46 else (2 if size==22 else 1.7)
        width=980;cw=236;ch=133
        s=self.sheet(width,90+ch*6+12,f"希腊{kind}字母 · 24 个",f"{f} · {size} px · 种子 23。每格左为工整，右为潦草。关闭整字扰动，以相同倍率比较字形。")
        for i,c in enumerate(symbols):
            x=18+(i%4)*cw;y=89+(i//4)*ch
            self.line(s,x,y,x+cw-12)
            self.text(s,(x+2,y+7),f"{c}  {self.names[c]}",18)
            self.text(s,(x+137,y+10),f"U+{ord(c):04X}",13,MUTED)
            for j,m in enumerate(MODES):
                im=self.letter(key,m,c);cx=x+50+j*109
                self.ink(s,im,cx,y+64,scale,True)
                self.text(s,(cx-13,y+105),WORD[m],14,MUTED)
        self.save(s,path)
    def variants(self,key,path):
        f,size=self.configs[key]; symbols=list(self.data["variants"])
        boxes=[("σ","ς"),("θ","ϑ"),("φ","ϕ"),("ε","ϵ"),("ρ","ϱ"),("π","ϖ"),("κ","ϰ"),("β","ϐ"),("Θ","ϴ")]
        assert [v for _,v in boxes]==symbols
        s=self.sheet(980,732,"词尾和变体 · 9 组逐对看",f"{f} · {size} px · 种子 23。每栏并排显示同一组的常见形和变体；两种笔形倍率一致。")
        for i,(regular,variant) in enumerate(boxes):
            x=20+(i%3)*318;y=90+(i//3)*208
            self.line(s,x,y,x+296)
            self.text(s,(x,y+5),f"{regular}  /  {variant}     {self.names[variant]}",18)
            self.text(s,(x,y+36),f"U+{ord(regular):04X}    U+{ord(variant):04X}",14,MUTED)
            for j,m in enumerate(MODES):
                k=x+69+j*149
                for shift,ch in [(-25,regular),(25,variant)]:
                    self.ink(s,self.letter(key,m,ch),k+shift,y+112,1.4 if size==46 else 1.8,True)
                self.text(s,(k-16,y+165),WORD[m],16,MUTED)
        self.save(s,path)
    def repeat(self,key,cases,path,title):
        f,size=self.configs[key];rh=78
        s=self.sheet(980,126+len(cases)*rh+12,title,f"{f} · {size} px · 种子 23 · 默认笔迹扰动。每格来自同一行连续写五次，保留原字距和相对高低。")
        self.text(s,(196,86),"工整",19);self.text(s,(594,86),"潦草",19)
        for i,c in enumerate(cases):
            y=120+rh*i;self.line(s,20,y,960)
            self.text(s,(21,y+13),f"{c}   {self.names[c]}",17)
            self.text(s,(21,y+42),f"U+{ord(c):04X}",13,MUTED)
            im=[self.five(key,m,c) for m in MODES]
            scale=min(1.25 if size==46 else 1.75,365/max(v.width for v in im),62/max(v.height for v in im))
            for j,v in enumerate(im):self.ink(s,v,194+j*396,y+rh/2,scale)
        self.save(s,path)
    def latin(self,key,path):
        f,size=self.configs[key]; pairs=["ΑA","ΒB","ΕE","ΖZ","ΗH","ΙI","ΚK","ΜM","ΝN","ΟO","ΡP","ΤT","ΥY","ΧX","νv","υu","ρp","οo"]
        s=self.sheet(980,93+6*120,"希腊与拉丁 · 18 对参照",f"{f} · {size} px · 种子 23。每格有工整、潦草两对，每对先希腊后拉丁。")
        for i,pair in enumerate(pairs):
            x=20+(i%3)*318;y=86+(i//3)*120;self.line(s,x,y,x+294)
            self.text(s,(x,y+4),"  ".join(f"{c} U+{ord(c):04X}" for c in pair),14)
            for j,m in enumerate(MODES):
                cx=x+60+j*149
                for k,c in enumerate(pair):self.ink(s,self.letter(key,m,c),cx-22+k*46,y+57,1.28 if size==46 else 1.55,True)
                self.text(s,(cx-15,y+91),WORD[m],14,MUTED)
        self.save(s,path)
    def formulas(self,key,path):
        f,size=self.configs[key];cases=self.data["formula_rows"];h=136 if size==46 else 101
        s=self.sheet(980,127+h*len(cases),"公式里怎样读希腊字母",f"{f} · {size} px · 种子 23 · 默认笔迹扰动。两栏写相同的式子，按每行共同倍率显示。")
        self.text(s,(37,84),"工整",19);self.text(s,(522,84),"潦草",19)
        for i,(slug,label,src) in enumerate(cases):
            y=119+i*h;self.line(s,20,y,960);self.text(s,(22,y+4),label,16,MUTED)
            ims=[self.formula(key,m,slug) for m in MODES]
            scale=min(1.25 if size==46 else 1.3,449/max(im.width for im in ims),(h-45)/max(im.height for im in ims))
            for j,im in enumerate(ims):self.ink(s,im,32+j*484,y+29+(h-29)/2,scale)
        self.save(s,path)
    def sizes(self):
        cases=[("confusions","ν、v、υ、u 和 ρ、p、ϱ"),("series","大写 Σ、小写 σ、词尾 ς 与求和号"),("tensor","上下标中的 μ、ν、ε")]
        s=self.sheet(980,96+len(cases)*219,"同一字体写到 22 px", "李国夫手写体 · 种子 23 · 默认笔迹扰动。两档各按同一纸面像素比例显示，保留实际字号差。")
        for i,(slug,label) in enumerate(cases):
            y=90+i*219;self.line(s,18,y,962);self.text(s,(20,y+8),label,18)
            for j,m in enumerate(MODES):self.text(s,(150+j*413,y+42),WORD[m],16,MUTED)
            ims=[self.formula(k,m,slug) for k in ["li46","li22"] for m in MODES]
            scale=min(1,390/max(im.width for im in ims),80/max(im.height for im in ims))
            for z,(k,dyy) in enumerate([("li46",103),("li22",170)]):
                self.text(s,(20,y+dyy-13),str(self.configs[k][1])+" px",17,MUTED)
                for j,m in enumerate(MODES):
                    self.ink(s,ims[z*2+j],150+j*413,y+dyy,scale)
        self.save(s,"small-size.png")
    def run(self):
        stats={}
        for key in self.configs:
            base=Path(".") if key=="li46" else Path("sizes",key)
            for k,n in [("lower","lowercase.png"),("upper","uppercase.png")]:self.alphabet(key,k,base/n)
            self.variants(key,base/"variants.png");self.latin(key,base/"latin.png")
            diff={};duplicate={}
            for c in self.chars:
                a,b=[self.letter(key,m,c) for m in MODES]
                diff[c]=a.size!=b.size or a.tobytes()!=b.tobytes()
            for mode in MODES:
                grouped={}
                for c in self.chars:
                    a=self.letter(key,mode,c)
                    grouped.setdefault((a.size,a.tobytes()),[]).append(c)
                duplicate[mode]=["".join(v) for v in grouped.values() if len(v)>1]
                if mode=="loose": assert not duplicate[mode],(key,duplicate[mode])
            stats[key]={"compared":len(diff),"different":"".join(c for c in self.chars if diff[c]),"identical_neat_loose":"".join(c for c in self.chars if not diff[c]),"within_mode_identical":duplicate}
            if key in ("li46","li22"):
                self.formulas(key,base/"in-formulas.png")
                for no,i in enumerate(range(0,len(self.chars),8),1):
                    self.repeat(key,self.chars[i:i+8],Path("repeats",key,f"{no:02}.png"),"同一字母连写五次")
        self.repeat("li46","βγθξρσΣω","repeated.png","八个希腊字母，各在同一行连写五次")
        self.sizes()
        (self.out/"stats.json").write_text(json.dumps(stats,ensure_ascii=False,indent=2),encoding="utf8")
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for key in ("repo","out"):p.add_argument("--"+key,type=Path,required=True)
    Book(p.parse_args()).run()
