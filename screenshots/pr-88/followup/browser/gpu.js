// Instrument a single rendered frame at a time on each active WebGL2 context.
const contexts = [], queries = [], samples = [];
let active = false, frame = -1;
for (const ctor of [globalThis.OffscreenCanvas, globalThis.HTMLCanvasElement]) {
  if (!ctor) continue;
  const orig = ctor.prototype.getContext;
  ctor.prototype.getContext = function(...args) {
    const gl = orig.apply(this, args);
    if (gl && args[0] === "webgl2" && !contexts.some(c => c.gl === gl)) {
      const ext = gl.getExtension("EXT_disjoint_timer_query_webgl2");
      const debug = gl.getExtension("WEBGL_debug_renderer_info");
      contexts.push({gl, ext, renderer:debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL)});
    }
    return gl;
  };
}
function collect() {
  for (let i=queries.length-1;i>=0;i--) {
    const {g,ext,q,id} = queries[i];
    if (g.isContextLost() || g.getParameter(ext.GPU_DISJOINT_EXT)) {
      g.deleteQuery(q); queries.splice(i,1); continue;
    }
    if (!g.getQueryParameter(q,g.QUERY_RESULT_AVAILABLE)) continue;
    const ns = g.getQueryParameter(q,g.QUERY_RESULT);
    if (ns > 0) samples.push([id,ns/1e6]);
    g.deleteQuery(q); queries.splice(i,1);
  }
}
const nativeRaf = globalThis.requestAnimationFrame.bind(globalThis);
globalThis.requestAnimationFrame = cb => nativeRaf(t => {
  if (!active) return cb(t);
  const id = ++frame;
  collect();
  const started = [];
  for (const c of contexts) {
    const g=c.gl, ext=c.ext;
    if (!ext || g.isContextLost() || g.getQuery(ext.TIME_ELAPSED_EXT,g.CURRENT_QUERY)) continue;
    const q = g.createQuery();
    g.beginQuery(ext.TIME_ELAPSED_EXT,q);
    started.push({g,ext,q,id});
  }
  try {return cb(t);}
  finally {
    for (const s of started) {
      s.g.endQuery(s.ext.TIME_ELAPSED_EXT);
      queries.push(s);
    }
  }
});
globalThis.benchStart = () => {active = new URLSearchParams(location.search).get("timer") === "1";};
globalThis.benchFinish = result => {
  active=false;
  setTimeout(()=>{collect();globalThis.benchResult={...JSON.parse(result),gpu:samples,contexts:contexts.map(c=>({renderer:c.renderer,timer:!!c.ext})),pending:queries.length};},350);
};
