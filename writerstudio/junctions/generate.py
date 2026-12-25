"""Run once per server build in a fresh output directory."""
from backend import serve,send
from pathlib import Path

def crossing(mark):
    return (r'\begin{circuitikz}\draw (0,0) -- (4,0);\draw (2,-2) -- (2,2);'
            + (r'\draw (2,0) node['+mark+r']{};' if mark else '')
            + r'\end{circuitikz}')

opts=dict(width=1480,height=950,font_size=62,line_spacing=105,ink_depth_sigma=0)
with serve():
    for flag in ("","circ","ocirc"):
        src = crossing(flag)
        k = flag or "cross"
        assert send(k,src,**opts)
        assert send(k,src,mode=None,transparent_background="true",preview="true",full_preview="false",**opts)
    for w in (.1,.25,.5,.7,1.,2.):
        assert send("nib-"+str(w), crossing("circ"), pen_mm=w, **opts)
    for mark, name in [("*-*","solid"),("*-o","pair"),("o-o","open")]:
        src=r'\begin{circuitikz}\draw (0,0) to[short,'+mark+r'] (4,0);\end{circuitikz}'
        assert send(name,src,**opts)
        assert send(name+"-fine",src,fine_edit="true",ink_layers="true",**opts)
    assert send("circ-full",crossing('circ'),compensation="full",**opts)
    assert send("circ-center",crossing('circ'),mode="centerline",**opts)
    assert send("page","电路接点  Lab  01\n\n"+crossing("")+"\n\n"+crossing("circ")+"\n\n"+crossing("ocirc"), **{**opts,"height":2100})
