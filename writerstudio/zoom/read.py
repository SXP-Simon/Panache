from pathlib import Path
import json,statistics,sys
for group in sys.argv[1:]:
 d=Path(__file__).parent/group
 data=json.loads((d/'data.json').read_text())
 lines=['type   pen DPR   zoom pxPen gapPx  minink maxgap medianContrast minContrast contrast>0.5 rasterMs']
 for row in data:
  s=row['samples']
  pen=min(min(a,b) for a,g,b in s)
  gap=max(g for a,g,b in s)
  contrasts=[min(a,b)-g for a,g,b in s]
  lines.append(f"""{row['name']:<5} {row['pen']:.2f} {row['dpr']:1.0f}    {row['zoom']:5.2f} {row['penPx']:5.2f} {row['gapPx']:5.2f}   {pen:.2f}   {gap:.2f}       {statistics.median(contrasts):.2f}          {min(contrasts):.2f}          {sum(1 for v in contrasts if v>=.5)}/5    {row['rasterMs']:5.1f}""")
 print(group+'\n'+'\n'.join(lines))
 (d/'summary.txt').write_text('\n'.join(lines)+'\n')
