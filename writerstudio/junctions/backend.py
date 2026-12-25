import tempfile, subprocess, os, time, json, socket, urllib.request, pathlib, contextlib
from pathlib import Path
L=Path.cwd()
server=Path(os.environ['WS_SERVER']).resolve()
fonts=os.environ['PANACHE_FONT_DIR']
@contextlib.contextmanager
def serve():
    global base
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port=s.getsockname()[1]
    base='http://127.0.0.1:'+str(port)
    with tempfile.TemporaryDirectory(dir=L) as tmp, open(L/'server.log','a') as log:
        p=subprocess.Popen([str(server)], env={**os.environ,'HANDWRITING_LISTEN_ADDR':base[7:],'HANDWRITING_DATA_DIR':tmp,'HANDWRITING_FONT_DIR':fonts,'HANDWRITING_WEB_DIR':''},stdout=log,stderr=subprocess.STDOUT)
        try:
            for i in range(100):
                if p.poll() is not None:raise RuntimeError('server failed')
                try:
                    if json.load(urllib.request.urlopen(base+'/api/version',timeout=2))['capabilities']['writerstudio']:break
                except OSError:time.sleep(.05)
            yield
        finally:
            p.terminate()
            p.wait(timeout=10)
defaults=dict(font_option='李国夫手写体.ttf',font_size=40,seed=23,hand_drawn_tables='true',width=740,height=1050,line_spacing=80,left_margin=75,right_margin=65,top_margin=100,bottom_margin=80,
            perturb_theta_sigma=0,perturb_x_sigma=0,perturb_y_sigma=0,word_spacing_sigma=0,font_size_sigma=0,strikethrough_probability=0,preview='false',pdf_save='false')
def fields_for(text,mode='hybrid',page=None,width_mm=148,pen_mm=.35,compensation='off',**fields):
    args={**defaults,'text':text,**fields}
    if mode:
        opts={'width_mm':width_mm,'mode':mode,'pen_mm':pen_mm,'compensation':compensation}
        if page:opts['page']=page
        args['writerstudio']=json.dumps(opts)
    return args
def send(name,text,**fields):
    args=fields_for(text,**fields)
    boundary='Pana-local-validation'
    body=(''.join(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{val}\r\n' for key,val in args.items())+'--'+boundary+'--\r\n').encode()
    req=urllib.request.Request(base+'/api/generate_handwriting',data=body,headers={'Content-type':f'multipart/form-data; boundary={boundary}'})
    start=time.monotonic()
    try:
        task=json.load(urllib.request.urlopen(req,timeout=5))
    except urllib.error.HTTPError as exc:
        print(name,exc.read().decode(),flush=True)
        return {}
    path=base+'/api/generate_handwriting/task/'+task['task_id']
    for i in range(600):
        state=json.load(urllib.request.urlopen(path,timeout=3))
        if state['task_status'] in ['pending','processing']:time.sleep(.20)
        else:break
    if state['task_status']!='completed':
        print(name,round(time.monotonic()-start,2),state.get('error_code'), state.get('error_message'),flush=True)
        return {}
    data=urllib.request.urlopen(path+'/result',timeout=10).read()
    (L/(name+('.wsproj' if 'writerstudio' in args else '.png'))).write_bytes(data)
    try:result=json.loads(data)
    except Exception:
        print(name,len(data),'binary',flush=True)
        return data
    if 'writerstudio' in args:
        print(name,round(time.monotonic()-start,2),result['metadata']['panache']['pages'],flush=True)
    else: print(name,result.keys(),flush=True)
    return result
