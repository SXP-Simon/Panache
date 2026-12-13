from pathlib import Path
from ctypes import CDLL,c_void_p,c_char_p,string_at
from tempfile import TemporaryDirectory
from threading import Thread
import json, subprocess, os, time
root=Path(__file__).resolve().parent
dll=CDLL(str(Path("target/debug/handwriting_bridge.dll").resolve()))
dll.handwriting_bridge_call.argtypes=[c_char_p]
dll.handwriting_bridge_call.restype=c_void_p
dll.handwriting_bridge_free.argtypes=[c_void_p]
dll.handwriting_bridge_free.restype=None
with TemporaryDirectory() as tmp:
    path=Path(tmp)/"private.jpg"
    path.write_bytes((root/"photo.jpg").read_bytes())
    base={"data_dir":tmp,"font_dir":str(Path("assets/font_assets").resolve())}
    def call(command,**kwargs):
        ptr=dll.handwriting_bridge_call(json.dumps(dict(**base,command=command,**kwargs)).encode())
        try: return json.loads(string_at(ptr))
        finally: dll.handwriting_bridge_free(ptr)
    result=[]
    def measure():
        result.append(call("measure_handwriting",fields={"request_id":"cancel-demo","target_size":"38"},files={"file":{"name":path.name,"path":str(path)}}))
    worker=Thread(target=measure)
    worker.start()
    while worker.is_alive():
        c=call("cancel_measure_handwriting",task_id="cancel-demo")
        if c["data"]["cancelled"]:break
        time.sleep(.005)
    worker.join()
    print(result,flush=True)
    assert result[0]["code"]=="cancelled"
    t=time.perf_counter()
    measure()
    elapsed=1000*(time.perf_counter()-t)
    peak=int(subprocess.check_output(["powershell.exe","-NoProfile","-Command",f"(Get-Process -Id {os.getpid()}).PeakWorkingSet64"]).decode().strip())
    assert result[1]["ok"] and len(list(Path(tmp).iterdir()))==1
    assert result[1]["data"]["changes"]==json.loads((root/"photo-mcp.json").read_text(encoding="utf-8"))["changes"]
    assert not call("cancel_measure_handwriting",task_id="cancel-demo")["data"]["cancelled"]
    info={"mode":"Windows debug DLL via Python ctypes. Cancelled in-flight photo analysis then retried using same ID. Peak for Python+DLL process since launch.","peak_working_set_bytes":peak,"retry_elapsed_ms":round(elapsed,1),"saved_file_count":0,"changes_match_mcp":True,"cancelled":True}
    (root/"abi.json").write_text(json.dumps(info,indent=2),encoding="utf-8")
    print(info,flush=True)
