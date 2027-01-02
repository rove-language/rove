// The browser's half of the game package: WebGL 2, keys, touch and sound.
// game.h is the same for a computer. Both only do what game.rv asks.

const G = { gl: null, programs: [null], textures: [null], targets: [null], meshes: [null], batches: [null], mats: [], shared: new Map(), sharedMats: new Map(), sharedTex: new Map(), problem: "", now: 0, dpr: 1, scale: 1 };
const K = { down: new Set(), pressed: new Set(), fresh: new Set(), mouse: [0, 0, 0, 0, 0], stick: [0, 0], look: [0, 0], buttons: [], touches: new Map(), touchy: false, locked: false, wants: false };

function rg_problem() { return G.problem; }

function rg_open(title, wide, high) {
  document.title = title;
  const box = document.createElement("div");
  box.style.cssText = "position:fixed;inset:0;background:#000;overflow:hidden;touch-action:none;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none";
  const canvas = document.createElement("canvas"), over = document.createElement("canvas");
  canvas.style.cssText = over.style.cssText = "position:absolute;inset:0;width:100%;height:100%;display:block";
  over.style.pointerEvents = "none";
  box.append(canvas, over);
  document.body.append(box);
  const gl = canvas.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "high-performance" });
  if (!gl) { G.problem = "this browser has no WebGL 2, which the game's graphics need"; return false; }
  G.float = !!gl.getExtension("EXT_color_buffer_float");
  if (!G.float) G.half = !!gl.getExtension("EXT_color_buffer_half_float");
  gl.getExtension("OES_texture_float_linear");
  const who = gl.getExtension("WEBGL_debug_renderer_info"), by_hand = /swiftshader|llvmpipe|softpipe|basic render|software/i.test(who ? gl.getParameter(who.UNMASKED_RENDERER_WEBGL) : "");
  Object.assign(G, { by_hand, gl, canvas, over, pen: over.getContext("2d"), empty: gl.createVertexArray() });
  fit();
  addEventListener("resize", fit);
  listen(box);
  return true;
}

function fit() {
  G.dpr = Math.min(window.devicePixelRatio || 1, 2);
  G.w = Math.max(innerWidth, 1); G.h = Math.max(innerHeight, 1);
  const w = Math.round(G.w * G.dpr), h = Math.round(G.h * G.dpr);
  if (G.over.width !== w || G.over.height !== h) { G.over.width = w; G.over.height = h; }
  if (G.canvas.width !== w || G.canvas.height !== h) { G.canvas.width = w; G.canvas.height = h; }
}
function rg_width() { return G.canvas.width; }
function rg_height() { return G.canvas.height; }
function rg_wide() { return G.w; }
function rg_high() { return G.h; }
function rg_time() { return performance.now() / 1000; }
function rg_next() {
  K.pressed = K.fresh; K.fresh = new Set();
  K.moved = [K.mouse[2], K.mouse[3], K.mouse[4]]; K.mouse[2] = K.mouse[3] = K.mouse[4] = 0;
  K.turned = K.look; K.look = [0, 0];
  G.pen.setTransform(G.dpr, 0, 0, G.dpr, 0, 0);
  G.pen.clearRect(0, 0, G.w, G.h);
  pads();
  return true;
}
function rg_swap() { if (K.touchy) draw_touch(); const wait = document.getElementById("loading"); if (wait) wait.remove(); }

// ---- Keys, mouse, touch, gamepad ----
const NAMES = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", " ": "space", Enter: "enter", Shift: "shift", Control: "ctrl", Escape: "escape", Tab: "tab", Backspace: "backspace" };
function key_name(e) { return NAMES[e.key] || (e.code.startsWith("Key") ? e.code.slice(3).toLowerCase() : e.key.toLowerCase()); }
function go_down(name) { if (!K.down.has(name)) K.fresh.add(name); K.down.add(name); wake_sound(); }
function listen(box) {
  addEventListener("keydown", (e) => { if (e.metaKey || e.ctrlKey) return; go_down(key_name(e)); if (/^(Arrow| $|Tab)/.test(e.key)) e.preventDefault(); });
  addEventListener("keyup", (e) => K.down.delete(key_name(e)));
  addEventListener("blur", () => { K.down.clear(); });
  const at = (e) => { K.mouse[0] = e.clientX; K.mouse[1] = e.clientY; };
  box.addEventListener("mousemove", (e) => {
    at(e);
    // Just after the mouse is caught, browsers can report one huge jump.
    const caught = !!document.pointerLockElement, jump = Math.hypot(e.movementX, e.movementY) > 150 && caught;
    if (jump || caught !== K.caught) { K.caught = caught; return; }
    K.mouse[2] += e.movementX; K.mouse[3] += e.movementY;
  });
  box.addEventListener("mousedown", (e) => { at(e); go_down(["mouse", "middle", "mouse2"][e.button] || "mouse"); if (K.wants && !document.pointerLockElement && box.requestPointerLock) { const p = box.requestPointerLock(); if (p && p.catch) p.catch(() => {}); } });
  addEventListener("mouseup", (e) => K.down.delete(["mouse", "middle", "mouse2"][e.button] || "mouse"));
  box.addEventListener("contextmenu", (e) => e.preventDefault());
  box.addEventListener("wheel", (e) => { K.mouse[4] += Math.sign(e.deltaY); e.preventDefault(); }, { passive: false });
  const each = (e, f) => { for (const t of e.changedTouches) f(t); e.preventDefault(); };
  box.addEventListener("touchstart", (e) => { K.touchy = true; each(e, (t) => {
    const x = t.clientX, y = t.clientY;
    const b = spots().find((s) => Math.hypot(x - s.x, y - s.y) < s.r * 1.25);
    if (b) { go_down(b.key); K.touches.set(t.identifier, { key: b.key }); return; }
    K.mouse[0] = x; K.mouse[1] = y;
    const stick = x < G.w * .45 && y > G.h * .3 && ![...K.touches.values()].some((q) => q.stick);
    K.touches.set(t.identifier, { stick, x0: x, y0: y, x, y });
    if (!stick) go_down("mouse"); else K.fresh.add("mouse");
    wake_sound();
  }); }, { passive: false });
  box.addEventListener("touchmove", (e) => each(e, (t) => {
    const q = K.touches.get(t.identifier);
    if (!q || q.key) return;
    if (q.stick) { const dx = (t.clientX - q.x0) / 52, dy = (t.clientY - q.y0) / 52, n = Math.max(1, Math.hypot(dx, dy)); K.stick = [dx / n, -dy / n]; }
    else { K.look[0] += t.clientX - q.x; K.look[1] += t.clientY - q.y; K.mouse[0] = t.clientX; K.mouse[1] = t.clientY; }
    q.x = t.clientX; q.y = t.clientY;
  }), { passive: false });
  const up = (e) => (wake_sound(), each(e, (t) => { const q = K.touches.get(t.identifier); if (!q) return; if (q.key) K.down.delete(q.key); else if (q.stick) K.stick = [0, 0]; else K.down.delete("mouse"); K.touches.delete(t.identifier); }));
  box.addEventListener("touchend", up, { passive: false });
  box.addEventListener("touchcancel", up, { passive: false });
}
function pads() {
  K.pad = [0, 0, 0, 0];
  const list = navigator.getGamepads ? navigator.getGamepads() : [];
  for (const p of list) {
    if (!p) continue;
    const dead = (v) => (Math.abs(v) < .16 ? 0 : v);
    K.pad = [dead(p.axes[0] || 0), -dead(p.axes[1] || 0), dead(p.axes[2] || 0), dead(p.axes[3] || 0)];
    ["space", "e", "f", "r", "q", "tab", "brake", "gas"].forEach((name, i) => {
      const on = p.buttons[i] && p.buttons[i].pressed, id = "pad" + i;
      if (on && !K[id]) go_down(name); if (!on && K[id]) K.down.delete(name); K[id] = on;
    });
    break;
  }
}
function rg_down(name) { return K.down.has(name); }
function rg_pressed(name) { return K.pressed.has(name); }
function rg_axis(i) { if (i === 5) K.sticky = 4; return i < 2 ? K.mouse[i] : i < 5 ? (K.moved || [0, 0, 0])[i - 2] : i < 7 ? K.stick[i - 5] || (K.pad || [0, 0, 0, 0])[i - 5] : i < 9 ? (K.turned || [0, 0])[i - 7] : i < 11 ? (K.pad || [0, 0, 0, 0])[i - 7] : i === 13 ? (G.by_hand ? 1 : 0) : i === 12 ? (matchMedia("(pointer: coarse)").matches ? 1 : 0) : K.touchy || matchMedia("(pointer: coarse)").matches ? 1 : 0; }
function rg_button(key, label) { if (!K.buttons.some((b) => b.key === key)) K.buttons.push({ key, label }); else K.buttons.find((b) => b.key === key).label = label; }
function rg_grab(on) {
  // Given up for a moment, for a list to click in, and wanted again: no new click is needed.
  if (!on && document.pointerLockElement) { K.again = document.pointerLockElement; document.exitPointerLock(); }
  if (on && !K.wants && K.again) { const p = K.again.requestPointerLock(); if (p && p.catch) p.catch(() => {}); K.again = null; }
  K.wants = on;
}
function spots() {
  const r = Math.min(38, G.w * .085);
  return K.buttons.filter((b) => b.label).map((b, i) => ({ ...b, r, x: G.w - r * 1.5 - (i % 2) * r * 2.4, y: G.h - r * 1.7 - Math.floor(i / 2) * r * 2.4 - (i % 2) * r * .6 }));
}
function draw_touch() {
  const p = G.pen;
  p.textAlign = "center"; p.textBaseline = "middle";
  for (const s of spots()) {
    p.beginPath(); p.arc(s.x, s.y, s.r, 0, 7);
    p.fillStyle = K.down.has(s.key) ? "rgba(255,255,255,.45)" : "rgba(15,20,30,.38)"; p.fill();
    p.lineWidth = 1.5; p.strokeStyle = "rgba(255,255,255,.55)"; p.stroke();
    p.fillStyle = "#fff"; p.font = `600 ${s.r * .42}px system-ui,sans-serif`; p.fillText(s.label, s.x, s.y);
  }
  if (!(K.sticky-- > 0)) return;
  const q = [...K.touches.values()].find((t) => t.stick), x = q ? q.x0 : 84, y = q ? q.y0 : G.h - 92;
  p.beginPath(); p.arc(x, y, 52, 0, 7); p.fillStyle = "rgba(15,20,30,.28)"; p.fill(); p.lineWidth = 1.5; p.strokeStyle = "rgba(255,255,255,.4)"; p.stroke();
  p.beginPath(); p.arc(x + K.stick[0] * 38, y - K.stick[1] * 38, 23, 0, 7); p.fillStyle = "rgba(255,255,255,.55)"; p.fill();
}

// ---- Shaders ----
function rg_program(vs, fs) {
  const gl = G.gl, head = "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\nprecision highp sampler2DShadow;\nprecision highp sampler2DArray;\n";
  const p = gl.createProgram(), made = [];
  for (const [kind, text] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
    const s = gl.createShader(kind); gl.shaderSource(s, head + text); gl.compileShader(s); gl.attachShader(p, s); made.push(s);
  }
  gl.linkProgram(p);
  G.programs.push({ p, made, places: null });
  return G.programs.length - 1;
}
// Looked at after all are started, so the browser can build them side by side.
function rg_built(i) {
  const gl = G.gl, q = G.programs[i];
  if (!gl.getProgramParameter(q.p, gl.LINK_STATUS)) { G.problem = q.made.map((s) => gl.getShaderInfoLog(s)).join("\n") + gl.getProgramInfoLog(q.p); return false; }
  q.places = [];
  let unit = 0;
  gl.useProgram(q.p);
  const n = gl.getProgramParameter(q.p, gl.ACTIVE_UNIFORMS);
  for (let k = 0; k < n; k++) {
    const u = gl.getActiveUniform(q.p, k), name = u.name.replace("[0]", "");
    if (u.type === gl.SAMPLER_2D || u.type === gl.SAMPLER_2D_SHADOW || u.type === gl.SAMPLER_2D_ARRAY) { gl.uniform1i(gl.getUniformLocation(q.p, u.name), unit); q.places.push({ kind: u.type === gl.SAMPLER_2D_ARRAY ? 3 : 2, name, unit: unit++ }); }
    else if (u.type === gl.FLOAT_MAT4) q.places.push({ kind: 1, name, at: gl.getUniformLocation(q.p, u.name) });
    else for (let j = 0; j < u.size; j++) q.places.push({ kind: 0, name: u.size > 1 ? `${name}[${j}]` : name, at: gl.getUniformLocation(q.p, u.size > 1 ? `${name}[${j}]` : name) });
  }
  return true;
}
function rg_use(i) {
  const gl = G.gl, q = G.programs[i];
  gl.useProgram(q.p);
  for (const u of q.places) {
    if (u.kind === 0) { const v = G.shared.get(u.name); if (v) gl.uniform4f(u.at, v[0], v[1], v[2], v[3]); }
    else if (u.kind === 1) { const m = G.sharedMats.get(u.name); if (m !== undefined) gl.uniformMatrix4fv(u.at, false, G.mats[m]); }
    else { const t = G.sharedTex.get(u.name); if (t) { gl.activeTexture(gl.TEXTURE0 + u.unit); gl.bindTexture(u.kind === 3 ? gl.TEXTURE_2D_ARRAY : gl.TEXTURE_2D, G.textures[t]); } }
  }
}
function rg_share(name, a, b, c, d) { const v = G.shared.get(name); if (v) { v[0] = a; v[1] = b; v[2] = c; v[3] = d; } else G.shared.set(name, [a, b, c, d]); }
function rg_share_list(name, i, a, b, c, d) { rg_share(`${name}[${i}]`, a, b, c, d); }
function rg_share_matrix(name, m) { G.sharedMats.set(name, m); }
function rg_share_texture(name, t) { G.sharedTex.set(name, t); }

// ---- Matrices, kept by number ----
const mat = (i) => G.mats[i] || (G.mats[i] = new Float32Array(16));
function rg_eye(i, fov, wide, near, far, ox, oy) { const m = mat(i).fill(0), f = 1 / Math.tan(fov / 2); m[0] = f / wide; m[5] = f; m[8] = ox; m[9] = oy; m[10] = (far + near) / (near - far); m[11] = -1; m[14] = 2 * far * near / (near - far); }
function rg_flat(i, w, h, near, far) { const m = mat(i).fill(0); m[0] = 1 / w; m[5] = 1 / h; m[10] = -2 / (far - near); m[14] = -(far + near) / (far - near); m[15] = 1; }
function rg_look(i, ex, ey, ez, fx, fy, fz, ux, uy, uz) { // from, forward (length 1), up
  let sx = fy * uz - fz * uy, sy = fz * ux - fx * uz, sz = fx * uy - fy * ux; const n = 1 / (Math.hypot(sx, sy, sz) || 1); sx *= n; sy *= n; sz *= n;
  const vx = sy * fz - sz * fy, vy = sz * fx - sx * fz, vz = sx * fy - sy * fx;
  mat(i).set([sx, vx, -fx, 0, sy, vy, -fy, 0, sz, vz, -fz, 0, -(sx * ex + sy * ey + sz * ez), -(vx * ex + vy * ey + vz * ez), fx * ex + fy * ey + fz * ez, 1]);
}
function rg_times(i, a, b) { const A = mat(a), B = mat(b), o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = A[r] * B[c * 4] + A[4 + r] * B[c * 4 + 1] + A[8 + r] * B[c * 4 + 2] + A[12 + r] * B[c * 4 + 3]; mat(i).set(o); }
function rg_undo(i, a) { // the inverse
  const m = Array.from(mat(a)), o = new Array(16).fill(0); for (let k = 0; k < 4; k++) o[k * 5] = 1;
  for (let c = 0; c < 4; c++) {
    let p = c; for (let r = c + 1; r < 4; r++) if (Math.abs(m[r * 4 + c]) > Math.abs(m[p * 4 + c])) p = r;
    if (p !== c) for (let k = 0; k < 4; k++) { [m[c * 4 + k], m[p * 4 + k]] = [m[p * 4 + k], m[c * 4 + k]]; [o[c * 4 + k], o[p * 4 + k]] = [o[p * 4 + k], o[c * 4 + k]]; }
    const d = 1 / m[c * 5]; for (let k = 0; k < 4; k++) { m[c * 4 + k] *= d; o[c * 4 + k] *= d; }
    for (let r = 0; r < 4; r++) if (r !== c) { const f = m[r * 4 + c]; for (let k = 0; k < 4; k++) { m[r * 4 + k] -= f * m[c * 4 + k]; o[r * 4 + k] -= f * o[c * 4 + k]; } }
  }
  mat(i).set(o);
}
function rg_matrix(i, k) { return mat(i)[k]; }

// ---- Pictures to draw into ----
function rg_target(w, h, kind, samples) { // kind: 0 light, 1 light and depth, 2 depth only (for shadows), 3 one byte
  const gl = G.gl, t = { w, h, f: gl.createFramebuffer(), color: 0, depth: 0 };
  gl.bindFramebuffer(gl.FRAMEBUFFER, t.f);
  const light = G.float || G.half ? gl.RGBA16F : gl.RGBA8, how = kind === 3 ? gl.R8 : light;
  if (samples > 1) {
    const most = Math.min(samples, gl.getInternalformatParameter(gl.RENDERBUFFER, light, gl.SAMPLES)[0] || 1);
    const c = gl.createRenderbuffer(), d = gl.createRenderbuffer(); t.buffers = [c, d];
    gl.bindRenderbuffer(gl.RENDERBUFFER, c); gl.renderbufferStorageMultisample(gl.RENDERBUFFER, most, light, w, h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, c);
    gl.bindRenderbuffer(gl.RENDERBUFFER, d); gl.renderbufferStorageMultisample(gl.RENDERBUFFER, most, gl.DEPTH_COMPONENT24, w, h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, d);
  } else {
    const add = (format, at, soft, compare) => {
      const x = gl.createTexture(); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, x); gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, h);
      for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, soft ? gl.LINEAR : gl.NEAREST);
      for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
      if (compare) { gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL); }
      gl.framebufferTexture2D(gl.FRAMEBUFFER, at, gl.TEXTURE_2D, x, 0);
      G.textures.push(x); return G.textures.length - 1;
    };
    if (kind !== 2) t.color = add(how, gl.COLOR_ATTACHMENT0, true, false);
    if (kind === 1 || kind === 2) t.depth = add(gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT, kind === 2, kind === 2);
    if (kind === 2) { gl.drawBuffers([gl.NONE]); gl.readBuffer(gl.NONE); }
  }
  if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) G.problem = `this computer can't draw into a ${w} by ${h} picture of kind ${kind}`;
  G.targets.push(t);
  return G.targets.length - 1;
}
function rg_drop_target(i) {
  const gl = G.gl, t = G.targets[i]; if (!t) return;
  gl.deleteFramebuffer(t.f); for (const b of t.buffers || []) gl.deleteRenderbuffer(b);
  for (const x of [t.color, t.depth]) if (x) { gl.deleteTexture(G.textures[x]); G.textures[x] = null; }
  G.targets[i] = null;
}
function rg_color_of(i) { return G.targets[i].color; }
function rg_depth_of(i) { return G.targets[i].depth; }
function rg_into(i) { const gl = G.gl, t = G.targets[i]; gl.bindFramebuffer(gl.FRAMEBUFFER, t ? t.f : null); gl.viewport(0, 0, t ? t.w : G.canvas.width, t ? t.h : G.canvas.height); }
function rg_strip(i, from, to) { const gl = G.gl, t = G.targets[i]; if (from <= 0 && to >= 1) { gl.disable(gl.SCISSOR_TEST); return; } gl.enable(gl.SCISSOR_TEST); const y = Math.floor(from * t.h); gl.scissor(0, y, t.w, Math.ceil(to * t.h) - y); }
function rg_copy(a, b, color, depth) { const gl = G.gl, s = G.targets[a], d = G.targets[b]; gl.bindFramebuffer(gl.READ_FRAMEBUFFER, s.f); gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, d.f); if (color) gl.blitFramebuffer(0, 0, s.w, s.h, 0, 0, d.w, d.h, gl.COLOR_BUFFER_BIT, gl.NEAREST); if (depth) gl.blitFramebuffer(0, 0, s.w, s.h, 0, 0, d.w, d.h, gl.DEPTH_BUFFER_BIT, gl.NEAREST); }
function rg_clear(r, g, b) { const gl = G.gl; gl.depthMask(true); gl.clearColor(r, g, b, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); }
function rg_rules(test, write, blend, side) { // blend: 0 none, 1 over (colours already times how solid), side: 0 both, 1 front, 2 back
  const gl = G.gl; if (test) gl.enable(gl.DEPTH_TEST); else gl.disable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LEQUAL); gl.depthMask(write);
  if (blend) { gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); } else gl.disable(gl.BLEND);
  if (side) { gl.enable(gl.CULL_FACE); gl.cullFace(side === 1 ? gl.BACK : gl.FRONT); } else gl.disable(gl.CULL_FACE);
}
function rg_push_back(on) { const gl = G.gl; if (on) { gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1.6, 3); } else gl.disable(gl.POLYGON_OFFSET_FILL); }
function rg_screen() { const gl = G.gl; gl.bindVertexArray(G.empty); gl.drawArrays(gl.TRIANGLES, 0, 3); }

// ---- Shapes: corners first, then where each one stands ----
const S = { v: [], i: [], m: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0], c: [1, 1, 1, 0, 0], r: 0 };
function rows(x, y, z, turn, tilt, roll, sx, sy, sz) { // turn round up, then tilt round x, then roll round z
  const ct = Math.cos(turn), st = Math.sin(turn), cx = Math.cos(tilt), snx = Math.sin(tilt), cz = Math.cos(roll), snz = Math.sin(roll);
  return [(ct * cz + st * snx * snz) * sx, (-ct * snz + st * snx * cz) * sy, st * cx * sz, x, cx * snz * sx, cx * cz * sy, -snx * sz, y, (-st * cz + ct * snx * snz) * sx, (st * snz + ct * snx * cz) * sy, ct * cx * sz, z];
}
function rg_shape() { S.v = []; S.i = []; S.r = 0; S.low = Infinity; S.top = -Infinity; }
function rg_place(x, y, z, turn, tilt, roll, sx, sy, sz) { S.m = rows(x, y, z, turn, tilt, roll, sx, sy, sz); S.s = [sx, sy, sz]; }
function rg_paint(r, g, b, glow, look) { S.c = [r, g, b, glow, look]; }
function rg_corner(x, y, z, nx, ny, nz) {
  const m = S.m, s = S.s; nx /= s[0] * s[0]; ny /= s[1] * s[1]; nz /= s[2] * s[2];
  const X = m[0] * x + m[1] * y + m[2] * z + m[3], Y = m[4] * x + m[5] * y + m[6] * z + m[7], Z = m[8] * x + m[9] * y + m[10] * z + m[11];
  const a = m[0] * nx + m[1] * ny + m[2] * nz, b = m[4] * nx + m[5] * ny + m[6] * nz, c = m[8] * nx + m[9] * ny + m[10] * nz, n = 1 / (Math.hypot(a, b, c) || 1);
  S.v.push(X, Y, Z, a * n, b * n, c * n, ...S.c); S.r = Math.max(S.r, Math.hypot(X, Y, Z));
  return S.v.length / 11 - 1;
}
function rg_three(a, b, c) { S.i.push(a, b, c); }
function rg_mesh(from = 0, v = S.v, i = S.i, r = S.r) {
  const gl = G.gl, old = G.meshes[from], vao = old ? old.vao : gl.createVertexArray(), at = old ? old.at : [gl.createBuffer(), gl.createBuffer()]; gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, at[0]); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.STATIC_DRAW);
  [[0, 3, 0], [1, 3, 12], [2, 4, 24], [3, 1, 40]].forEach(([at, n, from]) => { gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, n, gl.FLOAT, false, 44, from); });
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, at[1]); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(i), gl.STATIC_DRAW);
  const made = { vao, at, n: i.length, r }; S.v = []; S.i = [];
  if (old) { G.meshes[from] = made; return from; }
  G.meshes.push(made);
  return G.meshes.length - 1;
}
// Puts the corners rb_mesh just made into mesh `from`, instead of what it was; 0 makes a new one.
function rg_mesh_blocks(from, reach) {
  const [v, n, i, k] = globalThis.rove_blocks;
  return rg_mesh(from, v ? v.subarray(0, n) : [], i ? i.subarray(0, k) : [], reach);
}
// ---- Models from files: see game.h ----
function rg_mesh_model(model, reach) {
  const { MV, MI, ends } = globalThis.rove_models(), gl = G.gl, [first, end, from, last] = ends(model), n = end - first, m = last - from;
  const plain = new Float32Array(n * 11), worn = new Float32Array(n * 16);
  for (let i = 0; i < n; i++) { const o = (first + i) * 27; for (let k = 0; k < 11; k++) plain[i * 11 + k] = MV[o + k]; for (let k = 0; k < 16; k++) worn[i * 16 + k] = MV[o + 11 + k]; }
  const mesh = rg_mesh(0, plain, MI.subarray(from, from + m), reach);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, worn, gl.STATIC_DRAW);
  for (let i = 0; i < 4; i++) { gl.enableVertexAttribArray(8 + i); gl.vertexAttribPointer(8 + i, 4, gl.FLOAT, false, 64, i * 16); }
  return mesh;
}
function rg_pile(size, many) {
  const gl = G.gl, x = gl.createTexture(), T = gl.TEXTURE_2D_ARRAY; gl.activeTexture(gl.TEXTURE0); gl.bindTexture(T, x);
  gl.texStorage3D(T, Math.log2(size) + 1, gl.RGBA8, size, size, many);
  gl.texParameteri(T, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  const more = gl.getExtension("EXT_texture_filter_anisotropic"); if (more) gl.texParameteri(T, more.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(more.MAX_TEXTURE_MAX_ANISOTROPY_EXT)));
  gl.bindFramebuffer(gl.FRAMEBUFFER, G.gray = G.gray || gl.createFramebuffer()); // grey until the pictures are unpacked
  for (let i = 0; i < many; i++) { gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, x, 0, i); gl.disable(gl.SCISSOR_TEST); gl.clearColor(.5, .5, i ? 1 : .5, 1); gl.clear(gl.COLOR_BUFFER_BIT); }
  gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.generateMipmap(T);
  G.textures.push(x); return G.textures.length - 1;
}
// A browser unpacks pictures on the side: each is there a moment later.
function rg_pile_picture(pile, size, spot, file, at, n) {
  const all = globalThis.rove_models().file(file).slice(at, at + n), gl = G.gl, x = G.textures[pile], T = gl.TEXTURE_2D_ARRAY;
  createImageBitmap(new Blob([all], { type: all[0] === 137 ? "image/png" : "image/jpeg" }), { resizeWidth: size, resizeHeight: size, resizeQuality: "high", premultiplyAlpha: "none", colorSpaceConversion: "none" }).then((dots) => {
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(T, x); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
    gl.texSubImage3D(T, 0, 0, 0, spot, size, size, 1, gl.RGBA, gl.UNSIGNED_BYTE, dots); gl.generateMipmap(T); dots.close();
  }, () => console.error("a picture in a model couldn't be read"));
  return true;
}
function rg_pile_done(pile) {}
function rg_wear(i, pile) { const gl = G.gl; for (const u of G.programs[i].places) if (u.kind === 3) { gl.activeTexture(gl.TEXTURE0 + u.unit); gl.bindTexture(gl.TEXTURE_2D_ARRAY, G.textures[pile]); } }
function rg_poses(t, bones) {
  const gl = G.gl, T = gl.TEXTURE_2D, need = Math.floor(bones / 341) + 1;
  gl.activeTexture(gl.TEXTURE0);
  const room = (rows) => { gl.texImage2D(T, 0, gl.RGBA32F, 1023, rows, 0, gl.RGBA, gl.FLOAT, null); G.rows = rows; };
  if (!t) { const x = gl.createTexture(); gl.bindTexture(T, x); room(1); for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(T, k, gl.NEAREST); G.textures.push(x); t = G.textures.length - 1; }
  if (!bones) return t;
  const { MP } = globalThis.rove_models();
  gl.bindTexture(T, G.textures[t]);
  if (need > G.rows) room(need * 2);
  if (need > 1) gl.texSubImage2D(T, 0, 0, 0, 1023, need - 1, gl.RGBA, gl.FLOAT, MP, 0);
  if (bones % 341) gl.texSubImage2D(T, 0, 0, need - 1, bones % 341 * 3, 1, gl.RGBA, gl.FLOAT, MP, (need - 1) * 341 * 12);
  return t;
}
function rg_batch() { const gl = G.gl; G.batches.push({ data: new Float32Array(16 * 16), n: 0, dirty: true, buffer: gl ? gl.createBuffer() : null, shown: new Float32Array(16 * 16), size: 0 }); return G.batches.length - 1; }
function rg_batch_clear(i) { G.batches[i].n = 0; G.batches[i].dirty = true; }
function rg_put(i, x, y, z, turn, tilt, roll, sx, sy, sz, r, g, b, glow) {
  const q = G.batches[i]; let o = q.n * 16;
  if (o + 16 > q.data.length) { const more = new Float32Array(q.data.length * 2); more.set(q.data); q.data = more; }
  const m = rows(x, y, z, turn, tilt, roll, sx, sy, sz), d = q.data;
  for (let k = 0; k < 12; k++) d[o + k] = m[k];
  d[o + 12] = r; d[o + 13] = g; d[o + 14] = b; d[o + 15] = glow; q.n++; q.dirty = true;
}
// A part of something: it moves with the thing set by rg_base.
let B = null;
function rg_base(x, y, z, turn, tilt, roll, size) { B = rows(x, y, z, turn, tilt, roll, size, size, size); }
function rg_put_on(i, x, y, z, turn, tilt, roll, r, g, b, glow) {
  const q = G.batches[i], o = q.n * 16;
  rg_put(i, x, y, z, turn, tilt, roll, 1, 1, 1, r, g, b, glow);
  const d = q.data, m = Array.from(d.subarray(o, o + 12));
  for (let row = 0; row < 3; row++) for (let c = 0; c < 4; c++) d[o + row * 4 + c] = B[row * 4] * m[c] + B[row * 4 + 1] * m[4 + c] + B[row * 4 + 2] * m[8 + c] + (c === 3 ? B[row * 4 + 3] : 0);
}
function rg_put_puff(i, x, y, z, size, kind, turn, r, g, b, a) {
  const q = G.batches[i]; let o = q.n * 16;
  if (o + 16 > q.data.length) { const more = new Float32Array(q.data.length * 2); more.set(q.data); q.data = more; }
  q.data.set([x, y, z, size, kind, turn, 0, 0, 0, 0, 0, 0, r, g, b, a], o); q.n++; q.dirty = true;
}
// Draw a shape everywhere its batch stands that matrix `m` can see, no
// further than `most` from (ex, ez). With m = -1, all of them. Gives back how many.
function rg_draw(mesh, batch, m, ex, ez, least, most) {
  const gl = G.gl, s = G.meshes[mesh], q = G.batches[batch];
  let n = q.n, data = q.data;
  if (!n || !s.n) return 0;
  if (m >= 0) {
    const v = mat(m), P = [];
    for (const [k, f] of [[0, 1], [0, -1], [1, 1], [1, -1], [2, 1], [2, -1]]) { const a = v[3] + f * v[k], b = v[7] + f * v[4 + k], c = v[11] + f * v[8 + k], d = v[15] + f * v[12 + k], l = 1 / (Math.hypot(a, b, c) || 1); P.push(a * l, b * l, c * l, d * l); }
    if (q.shown.length < q.data.length) q.shown = new Float32Array(q.data.length);
    let kept = 0;
    for (let i = 0; i < q.n; i++) {
      const o = i * 16, x = data[o + 3], y = data[o + 7], z = data[o + 11];
      const dx = x - ex, dz = z - ez, far = dx * dx + dz * dz;
      if (far >= most * most || far < least * least) continue;
      const big = Math.max(data[o] * data[o] + data[o + 4] * data[o + 4] + data[o + 8] * data[o + 8], data[o + 1] * data[o + 1] + data[o + 5] * data[o + 5] + data[o + 9] * data[o + 9], data[o + 2] * data[o + 2] + data[o + 6] * data[o + 6] + data[o + 10] * data[o + 10]);
      const r = s.r * Math.sqrt(big);
      let seen = true;
      for (let k = 0; k < 24; k += 4) if (P[k] * x + P[k + 1] * y + P[k + 2] * z + P[k + 3] < -r) { seen = false; break; }
      if (!seen) continue;
      const to = kept++ * 16; for (let k = 0; k < 16; k++) q.shown[to + k] = data[o + k];
    }
    n = kept; data = q.shown;
    if (!n) return 0;
  }
  gl.bindVertexArray(s.vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, q.buffer);
  const bytes = n * 64;
  if (q.size < bytes) { q.size = Math.max(bytes, q.size * 2); }
  if (m >= 0 || q.dirty) { gl.bufferData(gl.ARRAY_BUFFER, q.size, gl.DYNAMIC_DRAW); gl.bufferSubData(gl.ARRAY_BUFFER, 0, data, 0, n * 16); q.dirty = m >= 0; }
  for (let k = 0; k < 4; k++) { gl.enableVertexAttribArray(4 + k); gl.vertexAttribPointer(4 + k, 4, gl.FLOAT, false, 64, k * 16); gl.vertexAttribDivisor(4 + k, 1); }
  gl.drawElementsInstanced(gl.TRIANGLES, s.n, gl.UNSIGNED_INT, 0, n);
  G.triangles = (G.triangles || 0) + s.n / 3 * n;
  return n;
}
function rg_draw_one(mesh) { const gl = G.gl, s = G.meshes[mesh]; gl.bindVertexArray(s.vao); gl.drawElements(gl.TRIANGLES, s.n, gl.UNSIGNED_INT, 0); }
function rg_triangles() { const n = G.triangles || 0; G.triangles = 0; return Math.round(n); }

// ---- Words and flat shapes on top ----
const paint = (r, g, b, a) => `rgba(${Math.round(r * 255)},${Math.round(g * 255)},${Math.round(b * 255)},${a})`;
const FACE = "'Inter','SF Pro Display',system-ui,-apple-system,'Segoe UI',Roboto,sans-serif";
function rg_words(text, x, y, size, align, bold, r, g, b, a) {
  const p = G.pen; p.font = `${bold ? 700 : 500} ${size}px ${FACE}`; p.textAlign = ["left", "center", "right"][align]; p.textBaseline = "alphabetic";
  p.shadowColor = `rgba(0,0,0,${.55 * a})`; p.shadowBlur = size * .22; p.shadowOffsetY = size * .05;
  p.fillStyle = paint(r, g, b, a); p.fillText(text, x, y); p.shadowColor = "transparent"; p.shadowBlur = 0; p.shadowOffsetY = 0;
}
function rg_words_width(text, size, bold) { const p = G.pen; p.font = `${bold ? 700 : 500} ${size}px ${FACE}`; return p.measureText(text).width; }
function rg_rect(x, y, w, h, round, r, g, b, a) { const p = G.pen; if (w <= 0 || h <= 0) return; p.fillStyle = paint(r, g, b, a); p.beginPath(); p.roundRect(x, y, w, h, Math.min(round, w / 2, h / 2)); p.fill(); }
function rg_disc(x, y, size, from, to, wide, r, g, b, a) { const p = G.pen; p.beginPath(); if (wide > 0) { p.arc(x, y, size, from, to); p.lineWidth = wide; p.lineCap = "round"; p.strokeStyle = paint(r, g, b, a); p.stroke(); } else { p.arc(x, y, size, 0, 7); p.fillStyle = paint(r, g, b, a); p.fill(); } }
function rg_line(x, y, X, Y, wide, r, g, b, a) { const p = G.pen; p.beginPath(); p.moveTo(x, y); p.lineTo(X, Y); p.lineWidth = wide; p.lineCap = "round"; p.strokeStyle = paint(r, g, b, a); p.stroke(); }
function rg_wedge(x, y, X, Y, q, w, r, g, b, a) { const p = G.pen; p.beginPath(); p.moveTo(x, y); p.lineTo(X, Y); p.lineTo(q, w); p.closePath(); p.fillStyle = paint(r, g, b, a); p.fill(); }

// ---- Sound, made from nothing ----
const A = { on: null, hums: new Map(), loud: 1, clips: [], voices: [] };
function wake_sound() {
  if (!A.on) { const C = window.AudioContext || window.webkitAudioContext; if (!C) return; A.on = new C(); A.out = A.on.createGain(); const c = A.on.createDynamicsCompressor(); A.out.connect(c); c.connect(A.on.destination); A.out.gain.value = A.loud;
    const n = A.on.sampleRate * 2, b = A.on.createBuffer(1, n, A.on.sampleRate), d = b.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1; A.noise = b; }
  if (A.on.state === "suspended") A.on.resume();
  for (const v of A.voices) if (v && v.loop && !v.s) start_voice(v);
}
const WAVES = ["sine", "triangle", "sawtooth", "square"];
function source(shape, pitch) { if (shape < 4) { const o = A.on.createOscillator(); o.type = WAVES[shape]; o.frequency.value = pitch; return [o, o]; } const s = A.on.createBufferSource(); s.buffer = A.noise; s.loop = true; const f = A.on.createBiquadFilter(); f.type = "lowpass"; f.frequency.value = pitch; s.connect(f); return [s, f]; }
function rg_tone(pitch, slide, seconds, loud, shape, wait) {
  if (!A.on || A.on.state !== "running") return;
  const t = A.on.currentTime + wait, [s, out] = source(shape, pitch), g = A.on.createGain(), f = out.frequency;
  f.setValueAtTime(Math.max(pitch, 1), t); if (slide > 0 && slide !== pitch) f.exponentialRampToValueAtTime(slide, t + seconds);
  g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(loud, t + Math.min(.012, seconds / 4)); g.gain.exponentialRampToValueAtTime(.0001, t + seconds);
  out.connect(g); g.connect(A.out); s.start(t); s.stop(t + seconds + .02);
}
function rg_hum(id, pitch, loud, shape) {
  if (!A.on || A.on.state !== "running") return;
  let h = A.hums.get(id);
  if (!h) { const [s, out] = source(shape, pitch), g = A.on.createGain(); g.gain.value = 0; let last = out; if (shape < 4) { last = A.on.createBiquadFilter(); last.type = "lowpass"; last.frequency.value = 900; out.connect(last); } last.connect(g); g.connect(A.out); s.start(); h = { f: out.frequency, g: g.gain }; A.hums.set(id, h); }
  const t = A.on.currentTime; h.f.setTargetAtTime(pitch, t, .05); h.g.setTargetAtTime(loud, t, .08);
}
// Sound files: the browser unpacks them, any kind it knows.
function rg_clip(path) {
  const clip = { all: null, made: null };
  clip.there = fetch(path).then((r) => { if (!r.ok) throw new Error(`the sound ${path} isn't there`); return r.arrayBuffer(); }).then((all) => { clip.all = all; });
  clip.there.catch((e) => console.error(e.message));
  A.clips.push(clip); return A.clips.length - 1;
}
function start_voice(v) {
  const clip = A.clips[v.clip];
  if (!A.on || v.over || v.s) return;
  if (!clip.made) {
    if (!clip.opening) clip.opening = clip.there.then(() => A.on.decodeAudioData(clip.all)).then((made) => { clip.made = made; clip.all = null; });
    clip.opening.then(() => { if (v.loop || performance.now() - v.asked < 1000) start_voice(v); }, () => console.error("a sound couldn't be read"));
    return;
  }
  const s = v.s = A.on.createBufferSource(), g = A.on.createGain(), t = A.on.currentTime;
  s.buffer = clip.made; s.loop = v.loop; s.playbackRate.value = v.pitch; s.connect(g); g.connect(A.out);
  g.gain.setValueAtTime(v.loop ? 0 : v.loud, t); if (v.loop) g.gain.linearRampToValueAtTime(v.loud, t + .6);
  s.start();
}
function rg_play(clip, loud, pitch, loop) {
  const v = { clip, loud, pitch: Math.max(pitch, .01), loop, asked: performance.now() };
  let at = 0;
  if (loop) { at = A.voices.length; A.voices.push(v); }
  if (A.on && (loop || A.on.state === "running")) start_voice(v);
  return at;
}
function rg_stop(at) { const v = A.voices[at]; if (v) { v.over = true; if (v.s) v.s.stop(); A.voices[at] = null; } }
function rg_loud(v) { A.loud = v; if (A.out) A.out.gain.value = v; }

// ---- Kept between plays ----
function rg_keep(name, text) { try { localStorage.setItem("game:" + name, text); } catch (e) { G.kept = G.kept || {}; G.kept[name] = text; } }
function rg_kept(name) { try { const v = localStorage.getItem("game:" + name); if (v !== null) return v; } catch (e) {} return (G.kept || {})[name] ?? null; }
function rg_picture(path) { return false; }
function rg_setting(name) { try { return new URLSearchParams(location.search).get(name); } catch (e) { return null; } }
function rg_close() {}
