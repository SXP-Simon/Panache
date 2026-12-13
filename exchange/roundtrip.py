"""Round trip through the Flutter profile test using synthetic data only."""
import asyncio, hashlib, json, sys
from pathlib import Path
from tempfile import TemporaryDirectory
from handwriting_profiles import manage, page
from mcp_client import call, isolated_session

folder = Path(__file__).resolve().parent
assets = folder.parent

def read(path):
    return json.loads(path.read_bytes())

async def check(client, name, phase):
    opened = name != 'guided'
    group = assets / 'opensource'
    if opened:
        reproduction = read(group / (name+'.json'))
        source = reproduction['save_section']
        layout = reproduction['paper'].copy()
        changes = {k:layout.pop(k) for k in list(layout) if k.endswith('_sigma') or k in ['word_spacing','line_spacing']}
        changes.update(reproduction['modes']['daily']['changes'])
        changes['font'] = source['style']['font']
        changes['hand_samples'] = read(group / reproduction['pack'])
        changes['ink'] = source['style']['ink']
        changes['font_size'] = source['style']['font_size']
    else:
        changes = read(assets/'guided/selected.json')['changes']
        changes.update(writing_rhythm=54, optical_spacing=48, math_pen_dynamics=True)
        source = dict(markdown="明月照山河，天地入画。  \n明月在天上，月光落在河面上。  \n月亮的高度　$h=\\sqrt{3^2+4^2}=5$", style=dict(seed=71,font_size=48))
        layout = dict(width=1060,height=416,top_margin=16,left_margin=40,right_margin=40,bottom_margin=16,paper="plain",strikethrough_probability=0)
    original = folder / (name+'-mcp.panache-profile.json')
    imported = folder / (name+'-flutter.panache-profile.json')
    if phase == "export":
        item = await manage(client,"create",name=name,changes=changes)
        await manage(client,'export',profile=item['profile'],path=str(original))
    else:
        assert read(original)==read(imported)
        item = await manage(client,'import',path=str(imported))
    saved = await call(client,'save_section',**source)
    key = dict(draft_id=saved.structuredContent['draft_id'])
    reply = await call(client,'tune_handwriting',**key,expected_revision=1,profile=item['profile'],changes=layout)
    assert 'glyphs' not in str(reply)
    content = await page(client,key,2)
    output = folder / (name+'-'+phase+'.png')
    output.write_bytes(content)
    print(name,phase,len(content),hashlib.sha256(content).hexdigest(),flush=True)
    if phase == 'import':
        assert content == (folder / (name+'-export.png')).read_bytes()
    if opened:
        assert content == (group / (name+'-daily.png')).read_bytes()

async def main():
    with TemporaryDirectory() as home:
        async with isolated_session(Path(sys.argv[1]).resolve(),Path(home)) as (client,_):
            for name in sys.argv[3:]:
                await check(client,name,sys.argv[2])
asyncio.run(main())
