(() => {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  const revealIO = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      e.target.classList.add("is-in");
      revealIO.unobserve(e.target);
    }
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
  $$("[data-reveal]").forEach((el) => revealIO.observe(el));

  const typed = new WeakSet();
  const runTyper = (el) => {
    if (typed.has(el) || reduce) return;
    typed.add(el);
    const lines = $$("[data-line]", el);
    const outs = lines.map((l) => l.querySelector("[data-out]"));
    outs.forEach((o) => (o.textContent = ""));
    lines.forEach((l) => (l.style.visibility = "hidden"));
    (async () => {
      await sleep(350);
      for (let i = 0; i < lines.length; i++) {
        lines[i].style.visibility = "";
        lines[i].classList.add("is-typing");
        const text = Array.from(lines[i].dataset.line);
        for (let c = 1; c <= text.length; c++) {
          outs[i].textContent = text.slice(0, c).join("");
          await sleep(text.length > 40 ? 24 : 42);
        }
        lines[i].classList.remove("is-typing");
        await sleep(320);
      }
    })();
  };

  const tracks = $$("[data-track]");
  const syncs = [];
  const span = (el) => {
    const r = el.getBoundingClientRect();
    return [r.top + scrollY, r.top + scrollY + r.height - innerHeight];
  };

  // Scroll position picks the step, then the beat inside it.
  $$("[data-tour]").forEach((tour) => {
    const track = tour.querySelector("[data-track]");
    const tabs = $$(".step", tour);
    const frame = tour.querySelector("[data-frame]");
    const layer = tour.querySelector("[data-layer]");
    const spot = tour.querySelector("[data-spot-el]");
    const tap = tour.querySelector("[data-tap-el]");
    const imgs = $$("img[data-shot]", tour);
    const asides = $$("[data-aside-el]", tour);
    const n = tabs.length;
    let shot = imgs[0].dataset.shot;
    // A beat without its own screenshot keeps the one before it.
    const scenes = tabs.map((t) => JSON.parse(t.dataset.beats).map((b) => ({ ...b, shot: (shot = b.shot || shot) })));
    const chips = tabs.map((t) => $$("[data-chip]", t));
    const weights = tabs.map((t) => Number(t.dataset.weight) || 1);
    const starts = [];
    const units = weights.reduce((a, w) => (starts.push(a), a + w), 0);
    let index = -1;
    let beat = -1;
    let swapTimer = 0;

    const shotOf = (b) => imgs.find((i) => i.dataset.shot === b?.shot) ?? imgs[0];
    const fill = (im) => { if (!im.getAttribute("src")) im.src = im.dataset.src; };
    const load = (k) => scenes[k]?.forEach((b) => fill(shotOf(b)));

    const place = () => {
      const b = scenes[index]?.[beat];
      const img = shotOf(b);
      if (!b || !img) return;
      const FW = frame.clientWidth;
      const FH = frame.clientHeight;
      const W = FW;
      const H = (W * Number(img.dataset.h)) / Number(img.dataset.w);
      const target = b.zoom ?? b.spot;
      let s = 1, tx = 0, ty = (FH - H) / 2;
      if (target) {
        const rw = (target[2] / 100) * W;
        const rh = (target[3] / 100) * H;
        if (b.zoom) s = Math.max(1, Math.min(FW / rw, FH / rh) * 0.92);
        const cx = ((target[0] + target[2] / 2) / 100) * W;
        const cy = ((target[1] + target[3] / 2) / 100) * H;
        tx = clamp(FW / 2 - s * cx, FW - s * W, 0);
        ty = s * H > FH ? clamp(FH / 2 - s * cy, FH - s * H, 0) : (FH - s * H) / 2;
      }
      layer.style.height = `${H}px`;
      layer.style.transform = `translate3d(${tx}px, ${ty}px, 0) scale(${s})`;
      layer.style.setProperty("--s", String(s));
      if (b.spot) {
        const [x, y, w, h] = b.spot;
        Object.assign(spot.style, { left: `${x}%`, top: `${y}%`, width: `${w}%`, height: `${h}%` });
      }
      spot.classList.toggle("is-on", !!b.spot && !b.aside);
    };

    // The tap that caused the next frame lands on the current screenshot.
    const gesture = (b) => {
      if (reduce || !b.tap) return false;
      tap.style.left = `${b.tap[0]}%`;
      tap.style.top = `${b.tap[1]}%`;
      tap.classList.remove("is-tap");
      void tap.offsetWidth;
      tap.classList.add("is-tap");
      return true;
    };

    const show = (b, within) => {
      const next = shotOf(b);
      imgs.forEach((im) => {
        const on = im === next;
        if (on) fill(im);
        im.style.transitionDuration = within ? "420ms" : "";
        im.classList.toggle("is-on", on);
      });
      place();
      asides.forEach((a) => {
        const on = a.dataset.asideEl === b.aside;
        a.classList.toggle("is-on", on);
        if (!on) return;
        $$("img[data-src]", a).forEach(fill);
        $$("[data-typer]", a).forEach(runTyper);
      });
      if (b.aside) tour.dataset.asideOn = b.aside;
      else delete tour.dataset.asideOn;
      if (b.mark) tour.dataset.mark = b.mark;
      else delete tour.dataset.mark;
    };

    const render = (k, bi) => {
      if (k === index && bi === beat) return;
      const within = k === index;
      const forward = within && bi > beat;
      index = k;
      beat = bi;
      if (!within) {
        tabs.forEach((t, j) => t.setAttribute("aria-current", j === k ? "step" : "false"));
        load(k);
        load(k + 1);
      }
      const nb = scenes[k].length;
      chips[k].forEach((c, j) => {
        c.classList.toggle("is-on", j === bi);
        c.classList.toggle("is-past", j < bi);
      });
      tour.style.setProperty("--beat", ((bi + 1) / nb).toFixed(3));
      const b = scenes[k][bi];
      clearTimeout(swapTimer);
      if (forward && gesture(b)) swapTimer = setTimeout(() => show(b, true), 320);
      else show(b, within);
    };

    const metrics = () => {
      const r = track.getBoundingClientRect();
      const total = Math.max(1, r.height - innerHeight);
      return { top: r.top + scrollY, total, unit: total / units };
    };

    let raf = 0;
    const update = () => {
      raf = 0;
      const { top, total, unit } = metrics();
      const y = clamp(scrollY - top, 0, total);
      const u = clamp(y / unit, 0, units - 1e-4);
      let k = n - 1;
      while (k > 0 && starts[k] > u) k--;
      const nb = scenes[k].length;
      const bi = clamp(Math.floor(((u - starts[k]) / weights[k]) * nb), 0, nb - 1);
      tour.style.setProperty("--p", clamp(u / units, 0, 1).toFixed(4));
      render(k, bi);
    };

    // Every beat has a resting point; the first and last sit on the tour's edges.
    const firsts = [];
    const marks = scenes.flatMap((s, k) => (firsts.push(firsts.length ? firsts.at(-1) + scenes[k - 1].length : 0),
      s.map((_, j) => starts[k] + (weights[k] * (j + 0.5)) / s.length)));
    const last = marks.length - 1;
    const restAt = (i, { top, total, unit } = metrics()) =>
      Math.round(i <= 0 ? top : i >= last ? top + total : top + unit * marks[i]);
    const here = () => {
      const m = metrics();
      if (scrollY < m.top - 2 || scrollY > m.top + m.total + 2) return -1;
      let best = 0;
      for (let i = 1; i <= last; i++) if (Math.abs(restAt(i, m) - scrollY) < Math.abs(restAt(best, m) - scrollY)) best = i;
      return best;
    };

    let busy = false;
    let doneTimer = 0;
    const go = (i) => {
      busy = true;
      clearTimeout(doneTimer);
      const done = () => { clearTimeout(doneTimer); busy = false; };
      doneTimer = setTimeout(done, 900);
      addEventListener("scrollend", () => setTimeout(done, 60), { once: true });
      scrollTo({ top: restAt(clamp(i, 0, last)), behavior: reduce ? "auto" : "smooth" });
    };

    // One wheel gesture moves one beat; its inertia tail is swallowed.
    let lastT = 0, lastAbs = 0, stepT = 0, acc = 0, used = false, free = false;
    addEventListener("wheel", (e) => {
      if (e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
      const d = e.deltaY * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? innerHeight : 1);
      const now = performance.now();
      const abs = Math.abs(d);
      if (now - lastT > 180 || (abs > lastAbs * 1.5 + 4 && now - stepT > 400)) { used = false; free = false; acc = 0; }
      lastT = now;
      lastAbs = abs;
      const i = here();
      if (i < 0) { used = true; return; }
      if (free) return;
      if (busy || used) { e.preventDefault(); return; }
      const dir = Math.sign(d);
      if (!dir) return;
      if ((dir > 0 && i >= last) || (dir < 0 && i <= 0)) { free = true; return; }
      e.preventDefault();
      acc += d;
      if (Math.abs(acc) < 24) return;
      used = true;
      stepT = now;
      go(i + dir);
    }, { passive: false });

    let touch = null;
    addEventListener("touchstart", (e) => {
      touch = e.touches.length === 1 ? { y: e.touches[0].clientY, dir: 0, done: false } : null;
    }, { passive: true });
    addEventListener("touchmove", (e) => {
      if (!touch || e.touches.length !== 1) return;
      const i = here();
      if (i < 0 || touch.dir === 2) return;
      const dy = touch.y - e.touches[0].clientY;
      if (!touch.dir) {
        if (Math.abs(dy) < 6) return;
        touch.dir = Math.sign(dy);
        if ((touch.dir > 0 && i >= last) || (touch.dir < 0 && i <= 0)) { touch.dir = 2; return; }
      }
      e.preventDefault();
      if (touch.done || busy || Math.abs(dy) < 36) return;
      touch.done = true;
      go(i + touch.dir);
    }, { passive: false });

    const keys = { ArrowDown: 1, PageDown: 1, ArrowUp: -1, PageUp: -1, " ": 1 };
    addEventListener("keydown", (e) => {
      if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || !(e.key in keys)) return;
      if (e.target.closest?.("input, textarea, select, [contenteditable]")) return;
      if (e.key === " " && e.target.closest?.("a, button")) return;
      const i = here();
      const dir = e.key === " " && e.shiftKey ? -1 : keys[e.key];
      if (i < 0 || (dir > 0 && i >= last) || (dir < 0 && i <= 0)) return;
      e.preventDefault();
      if (!busy) go(i + dir);
    });

    // A fling from outside stops at the tour's edge instead of sailing through it.
    // Touch momentum ignores scrollTo, so the root is frozen until the finger lifts.
    const root = document.documentElement;
    let fingers = 0, touchy = false, frozen = false, thawTimer = 0;
    const thaw = () => {
      clearTimeout(thawTimer);
      thawTimer = setTimeout(() => {
        if (fingers) return;
        root.style.overflow = "";
        frozen = false;
        lastY = scrollY;
      }, 160);
    };
    const halt = (y) => {
      if (touch) touch.done = true;
      if (fingers || touchy) {
        frozen = true;
        root.style.overflow = "hidden";
        thaw();
      }
      scrollTo({ top: y, behavior: "instant" });
      lastY = y;
    };
    const count = (e) => {
      fingers = e.touches.length;
      touchy = true;
      if (frozen && !fingers) thaw();
    };
    addEventListener("touchstart", count, { passive: true });
    addEventListener("touchend", count, { passive: true });
    addEventListener("touchcancel", count, { passive: true });
    addEventListener("wheel", () => (touchy = false), { passive: true });

    let lastY = scrollY;
    addEventListener("scroll", () => {
      const y = scrollY;
      const from = lastY;
      lastY = y;
      if (busy || frozen) return;
      const { top, total } = metrics();
      const end = top + total;
      if (from < top - 2 && y > top + 2 && y <= end) halt(top);
      else if (from > end + 2 && y < end - 2 && y >= top) halt(end);
    }, { passive: true });

    tabs.forEach((t, i) => t.addEventListener("click", () => go(firsts[i])));
    addEventListener("scroll", () => (raf ||= requestAnimationFrame(update)), { passive: true });
    addEventListener("resize", update);
    new ResizeObserver(place).observe(frame);
    imgs.forEach((im) => im.addEventListener("load", place));
    syncs.push(update);
    tour.classList.add("is-ready");
    update();
  });

  // Links that would scroll through a tour jump past it instead of replaying every step.
  $$('a[href^="#"]').forEach((a) => a.addEventListener("click", (e) => {
    const id = a.getAttribute("href").slice(1);
    const el = id ? document.getElementById(id) : null;
    if (!el || e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
    const to = Math.round(el.getBoundingClientRect().top + scrollY);
    const lo = Math.min(scrollY, to);
    const hi = Math.max(scrollY, to);
    if (!tracks.some((t) => { const [s, end] = span(t); return s < hi - 2 && end > lo + 2; })) return;
    e.preventDefault();
    history.pushState(null, "", `#${id}`);
    const cut = () => {
      scrollTo({ top: to, behavior: "instant" });
      syncs.forEach((f) => f());
      el.focus({ preventScroll: true });
    };
    if (document.startViewTransition && !reduce) document.startViewTransition(cut);
    else cut();
  }));
})();
