"""Rebuild the PR's frame-interval figure from the published measurements."""
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

root=Path(__file__).resolve().parent
raw=json.loads((root/"results-browser.json").read_text(encoding="utf-8"))
def quantiles(values):
    return round(statistics.median(values),2),round(sorted(values)[math.ceil(.95*len(values))-1],2)
modes=[("near","2 adjacent glyphs"),("far","2 opposite corners"),("dense","512 contiguous glyphs")]
summary={}
fig,ax=plt.subplots(figsize=(8.9,4.15),layout="constrained")
for label,color,offset in [("before","#737984",.17),("after","#007d70",-.17)]:
    for i,(mode,name) in enumerate(modes):
        frames=[v for run in raw["intervals"][label] for case in run["runs"] if case["mode"]==mode for v in case["interval_ms"]]
        med,p95=quantiles(frames)
        y=len(modes)-1-i+offset
        ax.barh(y,med,height=.27,color=color,label=label.title() if i==0 else None,zorder=3)
        ax.plot([med,p95],[y,y],color=color,lw=1.8,zorder=4)
        ax.plot([p95,p95],[y-.07,y+.07],color=color,lw=1.8,zorder=4)
        ax.text(p95+1.3,y,f"{med:.1f} / {p95:.1f}",va="center",fontsize=9)
        case=next(r for r in raw["gpu"][label]["runs"] if r["mode"]==mode)
        grouped=defaultdict(list)
        for id,elapsed in case["gpu"]:
            grouped[id].append(elapsed)
        complete=[max(queries) for queries in grouped.values() if len(queries)==len(case["contexts"])]
        summary[label+"/"+mode]={"frames":len(frames),"frame_interval_ms":[med,p95],
            "complete_timer_frames":len(complete),"longest_context_query_ms":quantiles(complete)}
ax.set_yticks([2,1,0],[name for _,name in modes])
ax.set_xlabel("Flutter frame interval (ms)    |    bar = median, whisker = 95th percentile")
ax.set_xlim(0,ax.get_xlim()[1]+20)
ax.legend(loc="upper right",frameon=False,ncols=2)
ax.spines[["left","right","top"]].set_visible(False)
ax.tick_params(axis="y",length=0)
ax.grid(axis="x",alpha=.19,zorder=0)
ax.set_title("Dragging a selection on a 750-glyph page",loc="left",fontweight="bold",fontsize=15,pad=14)
fig.savefig(root/"browser-frame-times.png",dpi=160)
print(json.dumps(summary,indent=2))
