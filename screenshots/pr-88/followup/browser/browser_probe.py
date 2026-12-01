"""Run the release CanvasKit painter fixture through Chrome using a local server."""
import argparse
import functools
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
from urllib.request import urlopen

import websocket

class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        super().end_headers()
    def log_message(self, *args):
        pass

class Devtools:
    def __init__(self, endpoint):
        self.ws = websocket.create_connection(endpoint, suppress_origin=True, timeout=30)
        self.seq = 0
    def cmd(self, method, params=None):
        self.seq += 1
        seq = self.seq
        self.ws.send(json.dumps({"id":seq,"method":method,"params":params or {}}))
        while True:
            packet = json.loads(self.ws.recv())
            if packet.get("id") == seq:
                if "error" in packet:
                    raise RuntimeError(packet["error"])
                return packet["result"]
    def value(self, expression):
        value = self.cmd("Runtime.evaluate", {"expression":expression,"returnByValue":True})
        return value["result"].get("value")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("modes", nargs="*", default=["near","far"])
    parser.add_argument("--chrome", default="C:/Program Files/Google/Chrome/Application/chrome.exe")
    parser.add_argument("--timer", action="store_true")
    parser.add_argument("--pair", type=Path, help="alternate against this build in the same Chrome process")
    parser.add_argument("--rounds", type=int, default=4)
    args = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1",0),functools.partial(Handler,directory=str(args.build)))
    threading.Thread(target=server.serve_forever,daemon=True).start()
    base = "http://127.0.0.1:%d" % server.server_port
    pair_server=None
    trials=[("baseline",mode,base) for mode in args.modes]
    if args.pair:
        pair_server=ThreadingHTTPServer(("127.0.0.1",0),functools.partial(Handler,directory=str(args.pair)))
        threading.Thread(target=pair_server.serve_forever,daemon=True).start()
        venues=[("baseline",base),("final","http://127.0.0.1:%d" % pair_server.server_port)]
        trials=[(revision,mode,url) for i in range(args.rounds)
                for j,mode in enumerate(args.modes[::1 if i%2==0 else -1])
                for revision,url in venues[::1 if (i+j)%2==0 else -1]]
    root = Path(tempfile.mkdtemp(prefix="panache-drag-cdp-"))
    flags = ["--headless=new","--enable-gpu","--use-angle=d3d11","--disable-background-timer-throttling",
             "--disable-renderer-backgrounding","--disable-background-networking","--no-first-run",
             "--no-default-browser-check","--no-proxy-server","--force-device-scale-factor=1",
             "--window-size=1100,1100","--remote-debugging-port=0","--user-data-dir="+str(root)]
    proc = subprocess.Popen([args.chrome,*flags,"about:blank"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        for _ in range(100):
            if (root/"DevToolsActivePort").is_file():
                break
            time.sleep(.1)
        port = (root/"DevToolsActivePort").read_text().splitlines()[0]
        endpoint="http://127.0.0.1:"+port
        version=json.load(urlopen(endpoint+"/json/version"))
        chrome=Devtools(version["webSocketDebuggerUrl"])
        info=chrome.cmd("SystemInfo.getInfo")["gpu"]
        target=next(t for t in json.load(urlopen(endpoint+"/json/list")) if t["type"]=="page")
        page=Devtools(target["webSocketDebuggerUrl"])
        results=[]
        for serial,(revision,mode,venue) in enumerate(trials):
            url=venue+"/?mode="+mode+"&timer="+str(int(args.timer))+"&trial="+str(serial)
            page.cmd("Page.navigate",{"url":url})
            for _ in range(480):
                time.sleep(.25)
                result=page.value("location.href==="+json.dumps(url)+" && globalThis.benchResult")
                if result and result["mode"]==mode:
                    result["revision"]=revision
                    results.append(result)
                    break
            else:
                raise RuntimeError("fixture timed out: "+str(page.value("document.body.innerText.slice(0,500)")))
        args.output.write_text(json.dumps({"chrome":version["Browser"],"gpu_devices":info["devices"],
            "gpu_features":info["featureStatus"],"runs":results},ensure_ascii=False,indent=2),encoding="utf-8")
        print(args.output)
        for item in results:
            import statistics
            iv=item["interval_ms"]
            print(item["mode"],len(iv),statistics.median(iv),"p95",sorted(iv)[int(.95*len(iv))],
                  item["contexts"],"timer samples",len(item["gpu"]),flush=True)
    finally:
        if "chrome" in locals():
            try:
                chrome.cmd("Browser.close")
            except (TimeoutError, websocket.WebSocketException, OSError):
                pass
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.terminate()
        server.shutdown()
        if pair_server:
            pair_server.shutdown()
        shutil.rmtree(root,ignore_errors=True)
if __name__=="__main__":
    main()
