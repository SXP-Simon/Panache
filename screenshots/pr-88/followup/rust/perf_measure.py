import ast,json, psutil, statistics,subprocess,time
from pathlib import Path

root=Path(__file__).parent
results={}
for case in ["page","fine-page"]:
    for run in range(4):
        for revision in (["old", "prof-before", "perf-final"] if run%2==0 else ["perf-final", "prof-before", "old"]):
            key=f"{revision}/{case}"
            proc=subprocess.Popen([str(root/f"{revision}-release.exe"),str(root/"perf-pr88-bench"/revision),case],stdout=subprocess.PIPE)
            ps=psutil.Process(proc.pid)
            peak=0
            while proc.poll() is None:
                try:
                    peak=max(peak,ps.memory_info().peak_wset)
                except (psutil.NoSuchProcess,psutil.AccessDenied):
                    break
                time.sleep(.005)
            assert proc.wait()==0
            msg=proc.stdout.read().decode().strip()
            times=ast.literal_eval(msg.split("ms=")[-1])[1:]
            state=results.setdefault(key,{"hot":[],"peak_mib":[]})
            state["hot"].extend(times)
            state["peak_mib"].append(round(peak/2**20,1))
for key,r in results.items():
    print(key,"median_ms",statistics.median(r["hot"]),"median_peak_mib",statistics.median(r["peak_mib"]))
(root/"perf-pr88-bench"/"measure.json").write_text(json.dumps(results,indent=2))
