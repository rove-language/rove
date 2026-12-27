/*
 * rove-web.js: runs a Rove program, built with `rove build --web`, in a
 * web page.
 *
 *   <div id="app"></div>
 *   <script src="rove-web.js" data-program="app.js"></script>
 *
 * The program is JavaScript (rove build --web) or WebAssembly
 * (rove build --web --wasm); both talk to this file the same way.
 *
 * It loads the WebAssembly, starts the program, and then:
 *
 *   - answers what the program asks for through the js library (js.call,
 *     js.get, ...), and the page and wire packages built on it
 *     (rove add page, rove add wire);
 *   - draws the page from the program's view function (page.show), and
 *     draws it again after anything the program does: a click, a timer,
 *     an answer from a server;
 *   - shows what the program prints in the browser's console, and in an
 *     element with id "rove-output" if the page has one;
 *   - shows a report on the page if the program stops with an error,
 *     pointing at the line, the same report `rove run` prints.
 *
 * Values travel as JSON, with marks for what JSON can't say: {"$fn": n}
 * is a Rove function, {"$js": n} something of JavaScript's kept here,
 * {"$ok": v} and {"$err": v} are results. See the js section of the
 * runtime (rove.c) for the other side.
 *
 * The lines between "// [wasm]" and "// [/wasm]" are left out of a page
 * whose program is JavaScript, and those between "// [live]" and
 * "// [/live]" of one that `rove web` isn't serving.
 *
 * Plain JavaScript, no build step, no dependencies. Works in every
 * current browser, and in Node.js for tests (with a document from jsdom,
 * or none).
 */
(function (root) {
  "use strict";

  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  // ---- Errors that unwind Rove code ----

  // Thrown by the program's stop (after it printed its report), and by
  // a stop inside attempt(...), which rv_attempt catches.
  class RoveStopped extends Error {}
  class RoveJump extends Error {}
  class RoveExit extends Error {
    constructor(code) {
      super("exit " + code);
      this.code = code;
    }
  }

  function createRove(options) {
    options = options || {};
    const doc = options.document || (typeof document !== "undefined" ? document : null);
    const win = options.window || (typeof window !== "undefined" ? window : root);

    let instance = null;
    let jsProgram = null; // a program built as JavaScript, instead of WebAssembly
    let memory = null;
    let exports = null;
    let stopped = false; // the program ended (system.exit) or couldn't start
    let depth = 0; // calls into Rove underway
    let errText = ""; // what the program printed to stderr since the last report
    let outLine = "";
    let errLine = "";
    let answer = new Uint8Array(0); // what take() hands to Rove next

    const handles = new Map(); // {"$js": n} -> the JavaScript value
    const handleIds = new Map(); // and back, so the same object keeps its number
    let nextHandle = 1;

    const out = {
      print: options.print || ((line) => console.log(line)),
      printError: options.printError || ((line) => console.error(line)),
    };

    // [wasm]
    // ---- Memory ----

    function bytes() {
      return new Uint8Array(memory.buffer);
    }

    function readText(ptr, len) {
      return decoder.decode(bytes().subarray(ptr, ptr + len));
    }

    function stackPointer() {
      return exports.__stack_pointer ? exports.__stack_pointer.value : 0;
    }

    function setStackPointer(sp) {
      if (exports.__stack_pointer) exports.__stack_pointer.value = sp;
    }

    // [/wasm]
    // ---- Values: JavaScript to Rove ----

    function keepHandle(value) {
      if (handleIds.has(value)) return handleIds.get(value);
      const id = nextHandle++;
      handles.set(id, value);
      handleIds.set(value, id);
      return id;
    }

    function isPlainObject(v) {
      if (v === null || typeof v !== "object") return false;
      const proto = Object.getPrototypeOf(v);
      return proto === Object.prototype || proto === null;
    }

    // A JavaScript value as something JSON.stringify can write, with
    // marks for the rest.
    function toRove(v, seen) {
      if (v === undefined || v === null) return null;
      if (typeof v === "number") return Number.isFinite(v) ? v : null;
      if (typeof v === "string" || typeof v === "boolean") return v;
      if (typeof v === "bigint") return Number(v);
      if (v instanceof RoveFunction) return { $fn: v.id };
      if (typeof v === "function" && v.roveId !== undefined) return { $fn: v.roveId };
      seen = seen || new Set();
      if (Array.isArray(v)) {
        if (seen.has(v)) return { $js: keepHandle(v) };
        seen.add(v);
        const list = v.map((x) => toRove(x, seen));
        seen.delete(v);
        return list;
      }
      if (isPlainObject(v)) {
        // {$handle: x}: keep x here even if it's plain data (js.new, js.load).
        if ("$handle" in v && Object.keys(v).length === 1) return { $js: keepHandle(v.$handle) };
        if (seen.has(v)) return { $js: keepHandle(v) };
        seen.add(v);
        const dict = {};
        for (const k of Object.keys(v)) dict[k] = toRove(v[k], seen);
        seen.delete(v);
        return dict;
      }
      return { $js: keepHandle(v) };
    }

    // ---- Values: Rove to JavaScript ----

    // A Rove function, as the page holds it: a number Rove knows it by.
    class RoveFunction {
      constructor(id) {
        this.id = id;
      }
    }

    // Functions given to JavaScript code (with js.call) become real
    // JavaScript functions. When JavaScript lets go of one, Rove can too.
    const letGo = typeof FinalizationRegistry !== "undefined"
      ? new FinalizationRegistry((id) => release(id))
      : null;

    function asJsFunction(fn) {
      const f = (...args) => callRove(fn.id, args);
      f.roveId = fn.id;
      if (letGo) letGo.register(f, fn.id, f);
      return f;
    }

    // Let go of a function given to JavaScript now, rather than when
    // JavaScript forgets it (once only: its number may be reused).
    function releaseFn(f) {
      if (letGo) letGo.unregister(f);
      release(f.roveId);
    }

    // Read JSON from Rove. `keepFunctions` leaves functions as RoveFunction
    // (for the page's own use); otherwise they become JavaScript functions.
    function fromRove(text, keepFunctions, found) {
      if (text === "") return null;
      return JSON.parse(text, (key, v) => {
        if (v !== null && typeof v === "object" && !Array.isArray(v)) {
          const keys = Object.keys(v);
          if (keys.length === 1) {
            if (keys[0] === "$fn") {
              const fn = new RoveFunction(v.$fn);
              if (found) found.push(v.$fn);
              return keepFunctions ? fn : asJsFunction(fn);
            }
            if (keys[0] === "$js") return handles.has(v.$js) ? handles.get(v.$js) : undefined;
          }
        }
        return v;
      });
    }

    // ---- Calling Rove ----

    function release(id) {
      if (jsProgram && !stopped) jsProgram.release(id);
      // [wasm]
      else if (exports && !stopped) exports.rove_release(id);
      // [/wasm]
    }

    // Call a Rove function the page holds. Afterwards the page is drawn
    // again, since the function may have changed what it shows.
    function callRove(id, args, keepFunctions, found) {
      if (jsProgram) return callJs(id, args, keepFunctions, found);
      // [wasm]
      if (stopped || !exports) return undefined;
      const json = encoder.encode(JSON.stringify(toRove(args || [])));
      const sp = stackPointer();
      depth++;
      let result;
      try {
        const ptr = exports.rove_buffer(json.length);
        bytes().set(json, ptr);
        const n = exports.rove_call(id, json.length);
        result = fromRove(readText(exports.rove_reply(), n), keepFunctions, found);
      } catch (e) {
        setStackPointer(sp);
        handleThrown(e);
        result = undefined;
      } finally {
        depth--;
      }
      if (depth === 0) afterRove();
      return result;
      // [/wasm]
    }

    // A program built as JavaScript: the same, without the WebAssembly
    // memory in between (it catches its own stops and reports them).
    function callJs(id, args, keepFunctions, found) {
      if (stopped) return undefined;
      depth++;
      let result;
      try {
        const reply = jsProgram.call(id, JSON.stringify(toRove(args || [])));
        if (reply !== undefined) result = fromRove(reply, keepFunctions, found);
      } finally {
        depth--;
      }
      if (depth === 0) afterRove();
      return result;
    }

    // Call the function a piece of the page holds for an event. Gives back
    // why it said no, if it gave back err(why).
    function callHandler(fn, event) {
      // [wasm]
      if (!fn.rove) {
        const result = callRove(fn.id, [event]);
        return result && typeof result === "object" && "$err" in result ? String(result.$err) : undefined;
      }
      // [/wasm]
      if (stopped) return undefined;
      depth++;
      let refused;
      try {
        refused = jsProgram.hear(fn, JSON.stringify(toRove([event])));
      } finally {
        depth--;
      }
      if (depth === 0) afterRove();
      return refused;
    }

    function handleThrown(e) {
      if (e instanceof RoveStopped) {
        const report = errText;
        errText = "";
        showStop(report);
      } else if (e instanceof RoveExit) {
        stopped = true;
        flushOutput();
      } else if (e instanceof RangeError && /call stack/i.test(e.message)) {
        flushOutput();
        showStop("Stopped: a function kept calling itself and never stopped (the browser ran out of room for it).\n");
      } else {
        throw e;
      }
    }

    function afterRove() {
      flushOutput();
      // [wasm]
      if (exports && !stopped) exports.rove_idle();
      // [/wasm]
      if (pageView) fromSocket ? drawNextFrame() : drawSoon();
    }

    // ---- What Rove asks for ----

    // A path is "document.title", or a handle, or a list: [handle, "a", "b"].
    function resolve(path) {
      if (typeof path === "string") {
        const parts = path.split(".");
        let at = parts[0] === "rove" ? api : win;
        if (parts[0] === "rove") parts.shift();
        let parent = undefined;
        for (const p of parts) {
          if (at === undefined || at === null) throw new Error(`there's no "${path}" (stopped at "${p}")`);
          parent = at;
          at = at[p];
        }
        return { parent, value: at, name: parts[parts.length - 1], holder: parent };
      }
      if (Array.isArray(path)) {
        let at = path[0];
        let parent = undefined;
        for (const p of path.slice(1)) {
          if (at === undefined || at === null) throw new Error(`there's nothing to read "${p}" from`);
          parent = at;
          at = at[p];
        }
        return { parent, value: at, name: path[path.length - 1], holder: parent };
      }
      return { parent: undefined, value: path, name: "", holder: undefined };
    }

    function holderAndName(path) {
      if (typeof path === "string") {
        const parts = path.split(".");
        const name = parts.pop();
        if (parts.length === 0) return { holder: win, name };
        return { holder: resolve(parts.join(".")).value, name };
      }
      if (Array.isArray(path) && path.length >= 2) {
        return { holder: resolve(path.slice(0, -1)).value, name: path[path.length - 1] };
      }
      throw new Error("js.set needs a path like \"document.title\" or [handle, \"name\"]");
    }

    // A module loaded with js.load whose main thing is its default export
    // (export default function ...), or an old-style package wrapped as one
    // (its methods on .default): use that, so nobody has to know the word.
    function orDefault(value) {
      if (typeof value === "function" || value === null || typeof value !== "object") return value;
      return typeof value.default === "function" ? value.default : value;
    }

    function asArgs(values) {
      if (values === null || values === undefined) return [];
      return Array.isArray(values) ? values : [values];
    }

    const requests = {
      call(path, values) {
        const { parent, value: found } = resolve(path);
        const value = orDefault(found);
        if (typeof value !== "function") throw new Error(`${describe(path)} isn't a function`);
        return value.apply(value === found ? parent : found, asArgs(values));
      },
      method(object, name, values) {
        const target = resolve(object).value;
        if (target === undefined || target === null) throw new Error(`there's nothing to call ${name} on`);
        if (typeof target[name] === "function") return target[name].apply(target, asArgs(values));
        const inner = target.default;
        if (inner && typeof inner[name] === "function") return inner[name].apply(inner, asArgs(values));
        throw new Error(`${name} isn't a method of ${describe(object)}`);
      },
      get(path) {
        return resolve(path).value;
      },
      set(path, value) {
        const { holder, name } = holderAndName(path);
        holder[name] = value;
        return null;
      },
      new(path, values) {
        const value = orDefault(resolve(path).value);
        if (typeof value !== "function") throw new Error(`${describe(path)} can't make new objects`);
        return { $handle: new value(...asArgs(values)) };
      },
      run(code, values) {
        // eslint-disable-next-line no-new-func
        return new Function("values", "rove", code)(values, api);
      },
      load(name, then) {
        const url = /^(https?:)?\/\/|^\.{0,2}\//.test(name) ? name : `https://esm.sh/${name}`;
        import(/* webpackIgnore: true */ url).then(
          (module) => then({ $ok: { $handle: module } }),
          (e) => then({ $err: `couldn't load ${name}: ${e && e.message ? e.message : e}` })
        );
        return null;
      },
      // [wasm]
      // time.date in WebAssembly: the date and clock time of a moment in a
      // time zone, worked out as rove.js does. null: a zone it doesn't know.
      date(seconds, zone) {
        const ms = Math.floor(Number(seconds)) * 1000;
        let format;
        try {
          format = new Intl.DateTimeFormat("en-US", {
            timeZone: zone === "local" ? undefined : zone,
            hourCycle: "h23",
            year: "numeric", month: "numeric", day: "numeric",
            hour: "numeric", minute: "numeric", second: "numeric",
          });
        } catch (e) {
          return null;
        }
        const weekdays = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        const months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        const parts = {};
        for (const p of format.formatToParts(new Date(ms))) parts[p.type] = p.value;
        const y = Number(parts.year), mo = Number(parts.month), d = Number(parts.day);
        const h = Number(parts.hour) % 24, mi = Number(parts.minute), s = Number(parts.second);
        const offset = Math.round((Date.UTC(y, mo - 1, d, h, mi, s) - ms) / 60000);
        const whole = Math.abs(offset);
        const two = (n) => String(n).padStart(2, "0");
        return {
          year: y, month: mo, day: d, hour: h, minute: mi, second: s,
          weekday: weekdays[new Date(Date.UTC(y, mo - 1, d)).getUTCDay()],
          month_name: months[mo - 1],
          day_of_year: Math.round((Date.UTC(y, mo - 1, d) - Date.UTC(y, 0, 1)) / 86400000) + 1,
          // Named by its distance from UTC, as rove.c and rove.js do.
          zone: offset === 0 ? "UTC" : `UTC${offset < 0 ? "-" : "+"}${two(Math.floor(whole / 60))}:${two(whole % 60)}`,
          offset_minutes: offset,
        };
      },
      // [/wasm]
      free(object) {
        if (handleIds.has(object)) {
          handles.delete(handleIds.get(object));
          handleIds.delete(object);
        }
        return null;
      },
    };

    function describe(path) {
      if (typeof path === "string") return `"${path}"`;
      return "that";
    }

    // [wasm]
    function request(ptr, len) {
      const [failed, reply] = requestText(readText(ptr, len));
      answer = encoder.encode(reply);
      return failed ? -answer.length : answer.length;
    }

    // [/wasm]
    // What the program asks for, as JSON, and the answer: [failed, text].
    function requestText(text) {
      let reply;
      let failed = false;
      try {
        const asked = fromRove(text, false);
        const handler = requests[asked.op];
        const result = handler(asked.a, asked.b, asked.c);
        if (result instanceof Promise) {
          // Promises go to Rove as handles; js.method(p, "then", [f]) waits.
          reply = { $js: keepHandle(result) };
        } else {
          reply = toRove(result);
        }
      } catch (e) {
        if (e instanceof RoveStopped || e instanceof RoveJump || e instanceof RoveExit) throw e;
        failed = true;
        reply = e && e.message ? e.message : String(e);
      }
      return [failed, failed ? reply : JSON.stringify(reply)];
    }

    // [wasm]
    function take(ptr) {
      bytes().set(answer, ptr);
      answer = new Uint8Array(0);
    }

    function attempt(callPtr) {
      const sp = stackPointer();
      try {
        exports.rove_attempt_run(callPtr);
        return 0;
      } catch (e) {
        if (e instanceof RoveJump) {
          setStackPointer(sp);
          return 1;
        }
        throw e;
      }
    }

    // [/wasm]
    // ---- What the program prints ----

    function outputElement() {
      return doc && doc.getElementById ? doc.getElementById("rove-output") : null;
    }

    function writeOut(text, toErr) {
      if (toErr) {
        errText += text;
        errLine += text;
        let i;
        while ((i = errLine.indexOf("\n")) >= 0) {
          errLine = errLine.slice(i + 1);
        }
        return;
      }
      outLine += text;
      let i;
      while ((i = outLine.indexOf("\n")) >= 0) {
        const line = outLine.slice(0, i);
        outLine = outLine.slice(i + 1);
        out.print(line);
        const el = outputElement();
        if (el) el.textContent += line + "\n";
      }
    }

    function flushOutput() {
      if (outLine) {
        out.print(outLine);
        const el = outputElement();
        if (el) el.textContent += outLine;
        outLine = "";
      }
      if (errText.trim()) {
        // Printed with print(...) <to: errors>, not a stop.
        out.printError(errText.replace(/\n$/, ""));
        errText = "";
      }
      errLine = "";
    }

    // ---- When the program stops ----

    function showStop(report) {
      flushOutput();
      out.printError(report.replace(/\n$/, ""));
      if (options.onStop) options.onStop(report);
      if (!doc || !doc.body) return;
      let box = doc.getElementById("rove-stopped");
      if (!box) {
        box = doc.createElement("div");
        box.id = "rove-stopped";
        box.setAttribute("role", "alert");
        box.style.cssText =
          "position:fixed;left:0;right:0;bottom:0;max-height:60vh;overflow:auto;z-index:2147483647;" +
          "background:#1d1f21;color:#f5f5f5;font:14px/1.45 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;" +
          "padding:16px 20px;border-top:4px solid #e5484d;box-shadow:0 -8px 24px rgba(0,0,0,.25)";
        const close = doc.createElement("button");
        close.textContent = "×";
        close.title = "Hide";
        close.style.cssText =
          "position:absolute;top:8px;right:12px;background:none;border:0;color:#aaa;font-size:22px;cursor:pointer";
        close.onclick = () => box.remove();
        const pre = doc.createElement("pre");
        pre.style.cssText = "margin:0;white-space:pre-wrap";
        box.append(close, pre);
        doc.body.appendChild(box);
      }
      box.querySelector("pre").textContent = report;
    }

    // [wasm]
    // ---- WASI: the few things the C library asks the system for ----

    function wasi() {
      const ENOSYS = 52;
      const EBADF = 8;
      const view = () => new DataView(memory.buffer);
      const imports = {
        fd_write(fd, iovs, count, written) {
          const v = view();
          let total = 0;
          let text = "";
          for (let i = 0; i < count; i++) {
            const p = v.getUint32(iovs + i * 8, true);
            const n = v.getUint32(iovs + i * 8 + 4, true);
            text += readText(p, n);
            total += n;
          }
          if (fd === 1 || fd === 2) writeOut(text, fd === 2);
          else return EBADF;
          v.setUint32(written, total, true);
          return 0;
        },
        fd_read(fd, iovs, count, read) {
          view().setUint32(read, 0, true); // no keyboard input: input() gets nothing
          return 0;
        },
        fd_close() {
          return 0;
        },
        fd_seek() {
          return ENOSYS;
        },
        fd_fdstat_get(fd, stat) {
          if (fd > 2) return EBADF;
          const v = view();
          v.setUint8(stat, 2); // a character device
          v.setUint16(stat + 2, 0, true);
          v.setBigUint64(stat + 8, 0xffffffffn, true);
          v.setBigUint64(stat + 16, 0xffffffffn, true);
          return 0;
        },
        fd_prestat_get() {
          return EBADF;
        },
        environ_sizes_get(count, size) {
          view().setUint32(count, 0, true);
          view().setUint32(size, 0, true);
          return 0;
        },
        environ_get() {
          return 0;
        },
        args_sizes_get(count, size) {
          view().setUint32(count, 0, true);
          view().setUint32(size, 0, true);
          return 0;
        },
        args_get() {
          return 0;
        },
        clock_time_get(id, precision, time) {
          const now = id === 0 ? Date.now() * 1e6 : performance.now() * 1e6;
          view().setBigUint64(time, BigInt(Math.round(now)), true);
          return 0;
        },
        clock_res_get(id, res) {
          view().setBigUint64(res, 1000n, true);
          return 0;
        },
        random_get(ptr, len) {
          const b = bytes().subarray(ptr, ptr + len);
          for (let at = 0; at < len; at += 65536) crypto.getRandomValues(b.subarray(at, Math.min(len, at + 65536)));
          return 0;
        },
        proc_exit(code) {
          throw new RoveExit(code);
        },
        sched_yield() {
          return 0;
        },
        poll_oneoff() {
          return ENOSYS;
        },
      };
      return new Proxy(imports, {
        get(target, name) {
          return name in target ? target[name] : () => ENOSYS;
        },
      });
    }

    // [/wasm]
    // ---- The page: drawing what view() gives back ----

    let pageView = null; // the Rove view function (a RoveFunction)
    let pageViewFn = null;
    let mount = null;
    let drawn = null; // the tree last drawn
    let drawnFunctions = []; // the functions that tree holds, let go after the next draw
    let drawPending = false;
    let drawing = false;
    const SVG = "http://www.w3.org/2000/svg";

    function drawSoon() {
      if (drawPending || drawing) return;
      drawPending = true;
      Promise.resolve().then(() => {
        drawPending = false;
        draw();
      });
    }

    // A server can say hundreds of things a second, like an answer that
    // comes word by word. Those are drawn together, once for each frame the
    // screen shows. A tab nobody looks at has no frames, so it has a timer.
    let framePending = false;
    let fromSocket = false;

    function drawNextFrame() {
      if (framePending || drawPending || drawing) return;
      framePending = true;
      if (win.requestAnimationFrame) win.requestAnimationFrame(drawIfWaiting);
      win.setTimeout(drawIfWaiting, 100);
    }

    function drawIfWaiting() {
      if (framePending) draw();
    }

    function draw() {
      framePending = false;
      if (!pageView || stopped || !mount) return;
      drawing = true;
      const found = [];
      let next;
      try {
        depth++;
        // A program built as JavaScript hands over the pieces as they are.
        if (jsProgram) next = jsProgram.view(pageView.id, drawn);
        // [wasm]
        else {
          const tree = callRoveRaw(pageView.id, [], found);
          if (tree !== undefined) next = normalize(tree);
        }
        // [/wasm]
      } finally {
        depth--;
      }
      drawing = false;
      if (next === undefined) {
        // the view stopped with an error: keep what's shown
        for (const id of found) release(id);
        flushOutput();
        return;
      }
      if (!drawn && next.length === 0) console.warn("The view gave back nothing, so the page is empty. If it should show something, check that it ends with return.");
      patchChildren(mount, drawn || [], next, false);
      drawn = next;
      saveKeptSoon();
      for (const id of drawnFunctions) release(id);
      drawnFunctions = found;
      flushOutput();
      // [wasm]
      if (exports && !stopped) exports.rove_idle();
      // [/wasm]
    }

    // Is it a piece of a page, made by the page library?
    function isPiece(x) {
      return x !== null && typeof x === "object" && Boolean(x.tag && x.on && x.kids);
    }

    // JSON from somewhere else. A piece of a page in it stays text: only
    // your own code makes those, or anyone who can send data could put a
    // script on the page.
    function readData(json) {
      return JSON.parse(json, (key, v) => (isPiece(v) ? JSON.stringify(v) : v));
    }

    // [wasm]
    // callRove without drawing again afterwards (draw does its own).
    function callRoveRaw(id, args, found) {
      const json = encoder.encode(JSON.stringify(toRove(args)));
      const sp = stackPointer();
      try {
        const ptr = exports.rove_buffer(json.length);
        bytes().set(json, ptr);
        const n = exports.rove_call(id, json.length);
        return fromRove(readText(exports.rove_reply(), n), true, found);
      } catch (e) {
        setStackPointer(sp);
        handleThrown(e);
        return undefined;
      }
    }

    // What view() gave back, as a list of nodes: text, or elements made by
    // the page library ({"tag", "attrs", "on", "kids", "key"}).
    function normalize(v) {
      const list = [];
      const add = (x) => {
        if (x === null || x === undefined || x === false) return;
        if (Array.isArray(x)) {
          x.forEach(add);
          return;
        }
        if (isPiece(x)) {
          list.push({
            tag: String(x.tag),
            attrs: x.attrs || {},
            on: x.on,
            key: x.key === undefined ? null : x.key,
            kids: normalize(x.kids),
            html: x.html === undefined ? null : x.html,
            el: null, // what shows it on the page, once it's drawn
          });
          return;
        }
        if (typeof x === "object" && "$ok" in x) return add(x.$ok);
        if (typeof x === "object" && "$err" in x) return add(String(x.$err));
        if (typeof x === "object" && x.$type) return add(JSON.stringify(x));
        list.push(typeof x === "object" ? JSON.stringify(x) : String(x));
      };
      add(v);
      return list;
    }

    // [/wasm]
    function create(node, inSvg) {
      if (typeof node === "string") return doc.createTextNode(node);
      const svg = inSvg || node.tag === "svg";
      const el = svg ? doc.createElementNS(SVG, node.tag) : doc.createElement(node.tag);
      node.el = el;
      setAttrs(el, NOTHING, node.attrs, svg);
      setEvents(el, NOTHING, node.on);
      if (node.html !== null) el.innerHTML = node.html;
      else addKids(el, node.kids, svg && node.tag !== "foreignObject");
      return el;
    }

    function addKids(el, kids, inSvg) {
      // Words alone are quicker to put in this way, and most pieces are.
      if (kids.length === 1 && typeof kids[0] === "string" && kids[0] !== "" && !el.firstChild) el.textContent = kids[0];
      else for (const kid of kids) el.appendChild(create(kid, inSvg));
    }

    const NOTHING = Object.freeze({});
    const PROPERTIES = new Set(["value", "checked", "selected", "disabled", "indeterminate"]);

    function setAttrs(el, old, attrs, svg) {
      for (const name in old) {
        if (!(name in attrs)) {
          if (PROPERTIES.has(name) && !svg) el[name] = name === "value" ? "" : false;
          else el.removeAttribute(name);
        }
      }
      for (const name in attrs) {
        const v = attrs[name];
        if (PROPERTIES.has(name) && !svg) {
          // Only when it's different, so typing isn't interrupted.
          const want = name === "value" ? (v === null ? "" : String(v)) : !!v;
          if (el[name] !== want) el[name] = want;
          continue;
        }
        if (old[name] === v) continue;
        if (v === null || v === false) el.removeAttribute(name);
        else el.setAttribute(name, v === true ? "" : String(v));
      }
    }

    // What a handler is given: the parts of the event people need.
    function eventValues(e, el) {
      const t = e.target || el;
      const info = { type: e.type };
      if (t && "value" in t) info.value = t.value;
      if (t && "checked" in t) info.checked = t.checked;
      // Files picked, pasted or dropped: each with its own handle, to send.
      const from = e.clipboardData || e.dataTransfer || (t && t.type === "file" ? t : null);
      if (from && from.files) info.files = [...from.files].map((f) => ({ name: f.name, kind: f.type, size: f.size, file: f }));
      if ("key" in e) info.key = e.key;
      if ("clientX" in e) {
        info.x = e.clientX;
        info.y = e.clientY;
        if (el.getBoundingClientRect) {
          const box = el.getBoundingClientRect();
          info.inside_x = e.clientX - box.left;
          info.inside_y = e.clientY - box.top;
        }
      }
      for (const k of ["shiftKey", "ctrlKey", "altKey", "metaKey"]) if (k in e) info[k.replace("Key", "")] = e[k];
      if (e.type === "submit" && t && t.elements) {
        const form = {};
        for (const field of t.elements) {
          if (!field.name) continue;
          if (field.type === "checkbox") form[field.name] = field.checked;
          else if (field.type === "radio") {
            if (field.checked) form[field.name] = field.value;
          } else form[field.name] = field.value;
        }
        info.form = form;
      }
      return info;
    }

    // An element with events keeps what to call for each in __rove, so a
    // new drawing changes that and not the listener.
    function setEvents(el, old, on) {
      for (const name in old) if (!(name in on)) el.__rove[name] = null;
      for (const name in on) {
        const heard = el.__rove || (el.__rove = {});
        const listening = name in heard;
        heard[name] = on[name];
        if (!listening) el.addEventListener(name, listener);
        // A browser lets nothing be dropped where this isn't refused.
        if (!listening && name === "drop") el.addEventListener("dragover", (e) => e.preventDefault());
      }
    }

    let eventNow = null; // for page.instead

    // `this` is the element the event was asked for on.
    function listener(e) {
      const el = this;
      const fn = el.__rove[e.type];
      if (!fn) return;
      // Without this, a browser opens a dropped file in place of the page.
      if (e.type === "submit" || e.type === "drop") e.preventDefault();
      if (el.tagName === "A" && e.type === "click" && !(e.ctrlKey || e.metaKey)) {
        const href = el.getAttribute("href") || "";
        if (!href || href.startsWith("#")) e.preventDefault();
      }
      eventNow = e;
      const refused = callHandler(fn, eventValues(e, el));
      eventNow = null;
      if (e.type === "change" && el.type === "file") el.value = ""; // so the same file can be chosen again
      if (e.type === "submit") {
        showRefused(el, refused);
        if (refused === undefined && el.reset) el.reset();
      }
    }

    // Why a form's function said no, at the end of the form until it's sent
    // again. (Pieces are drawn before anything else an element holds.)
    function showRefused(form, why) {
      let words = form.lastElementChild;
      if (!words || !words.__roveRefused) words = null;
      if (why === undefined) {
        if (words) words.remove();
        return;
      }
      if (!words) {
        words = doc.createElement("p");
        words.className = "rove-problem";
        words.setAttribute("role", "alert");
        words.__roveRefused = true;
        form.appendChild(words);
      }
      words.textContent = why;
    }

    function sameKind(a, b) {
      if (typeof a === "string" || typeof b === "string") return typeof a === typeof b;
      return a.tag === b.tag && a.key === b.key;
    }

    function patch(old, node, inSvg) {
      // The program hands over the very piece that's drawn when nothing in
      // it is different.
      if (old === node) return node.el;
      const el = (node.el = old.el);
      const svg = inSvg || node.tag === "svg";
      setAttrs(el, old.attrs, node.attrs, svg);
      if (node.on !== old.on) setEvents(el, old.on, node.on);
      const kidsInSvg = svg && node.tag !== "foreignObject";
      if (node.html !== null) {
        if (old.html !== node.html) el.innerHTML = node.html;
      } else if (old.html !== null) {
        // was raw HTML before: start the children afresh
        el.textContent = "";
        addKids(el, node.kids, kidsInSvg);
      } else patchChildren(el, old.kids, node.kids, kidsInSvg);
      return el;
    }

    function isKeyed(node) {
      return typeof node !== "string" && node.key !== null;
    }

    function patchChildren(parent, oldKids, newKids, inSvg) {
      if (oldKids.length === 0) {
        addKids(parent, newKids, inSvg);
        return;
      }
      if (newKids.length === 0 && parent !== mount) {
        parent.textContent = "";
        return;
      }
      if (newKids.some(isKeyed)) {
        patchKeyed(parent, oldKids, newKids, inSvg);
        return;
      }
      // Words have no element of their own to remember, so walk along the
      // page next to the old pieces.
      let at = parent.firstChild;
      const shared = Math.min(oldKids.length, newKids.length);
      for (let i = 0; i < shared; i++) {
        const old = oldKids[i];
        const node = newKids[i];
        const el = typeof old === "string" ? at : old.el;
        at = el ? el.nextSibling : null;
        if (!el) parent.appendChild(create(node, inSvg));
        else if (!sameKind(old, node)) parent.replaceChild(create(node, inSvg), el);
        else if (typeof node === "string") {
          if (old !== node) el.nodeValue = node;
        } else patch(old, node, inSvg);
      }
      for (let i = shared; i < newKids.length; i++) parent.insertBefore(create(newKids[i], inSvg), at);
      for (let i = shared; i < oldKids.length && at; i++) {
        const next = at.nextSibling;
        parent.removeChild(at);
        at = next;
      }
    }

    // With keys: reuse each element whose key is still there, in its new
    // place, moving as few as possible.
    function patchKeyed(parent, oldKids, newKids, inSvg) {
      // Most changes leave most of a list as it was, so first take what
      // matches at the start, and at the end.
      const matches = (old, node) => isKeyed(old) && isKeyed(node) && sameKind(old, node) && old.el;
      let start = 0;
      let oldEnd = oldKids.length;
      let newEnd = newKids.length;
      while (start < oldEnd && start < newEnd && matches(oldKids[start], newKids[start])) {
        patch(oldKids[start], newKids[start], inSvg);
        start++;
      }
      while (oldEnd > start && newEnd > start && matches(oldKids[oldEnd - 1], newKids[newEnd - 1])) {
        patch(oldKids[--oldEnd], newKids[--newEnd], inSvg);
      }
      if (start === oldEnd && start === newEnd) return;
      let at = start ? oldKids[start - 1].el.nextSibling : parent.firstChild;
      oldKids = oldKids.slice(start, oldEnd);
      newKids = newKids.slice(start, newEnd);
      const els = [];
      for (const old of oldKids) {
        const el = typeof old === "string" ? at : old.el;
        els.push(el);
        at = el ? el.nextSibling : null;
      }
      const after = at; // whatever comes after the pieces, which isn't ours
      const byKey = new Map();
      oldKids.forEach((old, i) => {
        if (isKeyed(old)) byKey.set(old.tag + "\u0000" + old.key, i);
      });
      const used = new Set();
      const from = []; // where each new piece's element was before, or -1
      const wanted = newKids.map((node, i) => {
        const was = isKeyed(node) ? byKey.get(node.tag + "\u0000" + node.key) : i < oldKids.length && sameKind(oldKids[i], node) ? i : undefined;
        if (was === undefined || used.has(was) || !els[was]) {
          from.push(-1);
          return create(node, inSvg);
        }
        used.add(was);
        from.push(was);
        if (typeof node !== "string") return patch(oldKids[was], node, inSvg);
        if (oldKids[was] !== node) els[was].nodeValue = node;
        return els[was];
      });
      els.forEach((el, i) => {
        if (el && !used.has(i)) parent.removeChild(el);
      });
      const staying = longestRising(from);
      let next = after;
      for (let i = wanted.length - 1; i >= 0; i--) {
        if (!staying.has(i)) parent.insertBefore(wanted[i], next);
        next = wanted[i];
      }
    }

    // The places in a list of numbers that make its longest rising run,
    // leaving out -1: the elements that can stay where they are.
    function longestRising(numbers) {
      const ends = []; // ends[n]: where the best run of n + 1 numbers ends
      const before = [];
      numbers.forEach((x, i) => {
        if (x < 0) return;
        let low = 0;
        let high = ends.length;
        while (low < high) {
          const middle = (low + high) >> 1;
          if (numbers[ends[middle]] < x) low = middle + 1;
          else high = middle;
        }
        before[i] = low > 0 ? ends[low - 1] : -1;
        ends[low] = i;
      });
      const run = new Set();
      for (let i = ends.length ? ends[ends.length - 1] : -1; i >= 0; i = before[i]) run.add(i);
      return run;
    }

    // ---- What the page, wire and js libraries call (paths starting rove.) ----

    const timers = new Map();
    let nextTimer = 1;
    const sockets = new Map();

    function routeNow() {
      if (!win.location) return "/";
      const hash = win.location.hash || "";
      return hash.startsWith("#/") ? hash.slice(1) : hash.startsWith("#") ? "/" + hash.slice(1) : "/";
    }

    const api = {
      page: {
        show(view, mountAt, look) {
          // Holding the function itself keeps Rove from letting it go.
          pageViewFn = view;
          pageView = new RoveFunction(view.roveId);
          if (doc) {
            mount = (typeof mountAt === "string" && mountAt && doc.querySelector(mountAt)) || doc.getElementById("app");
            if (!mount) {
              mount = doc.createElement("div");
              mount.id = "app";
              doc.body.appendChild(mount);
            }
            if (look !== "none") addLook();
          }
          drawSoon();
          return null;
        },
        redraw() {
          drawSoon();
          return null;
        },
        title(text) {
          if (doc) doc.title = text;
          return null;
        },
        style(css) {
          if (!doc) return null;
          const el = doc.createElement("style");
          el.textContent = css;
          doc.head.appendChild(el);
          return null;
        },
        after(seconds, fn) {
          const id = nextTimer++;
          timers.set(
            id,
            win.setTimeout(() => {
              timers.delete(id);
              drawIfWaiting(); // it may look at what the page shows
              callRove(fn.roveId, []);
              releaseFn(fn);
            }, seconds * 1000)
          );
          return id;
        },
        every(seconds, fn) {
          const id = nextTimer++;
          timers.set(id, win.setInterval(() => callRove(fn.roveId, []), Math.max(1, seconds * 1000)));
          return id;
        },
        every_frame(fn) {
          const id = nextTimer++;
          let last = null;
          const step = (t) => {
            if (!timers.has(id)) return;
            const dt = last === null ? 0 : (t - last) / 1000;
            last = t;
            callRove(fn.roveId, [dt]);
            timers.set(id, win.requestAnimationFrame(step));
          };
          timers.set(id, win.requestAnimationFrame(step));
          return id;
        },
        stop_timer(id) {
          const t = timers.get(id);
          if (t !== undefined) {
            win.clearTimeout(t);
            win.clearInterval(t);
            if (win.cancelAnimationFrame) win.cancelAnimationFrame(t);
            timers.delete(id);
          }
          return null;
        },
        route() {
          return routeNow();
        },
        go(path) {
          if (win.location) win.location.hash = path.startsWith("/") ? path : "/" + path;
          return null;
        },
        save(key, value) {
          storage().setItem("rove:" + key, JSON.stringify(value));
          return null;
        },
        load(key, fallback) {
          const v = storage().getItem("rove:" + key);
          return v === null ? fallback : JSON.parse(v);
        },
        keep(key, fn) {
          if (kept.length === 0 && win.addEventListener) win.addEventListener("pagehide", saveKept);
          const at = kept.findIndex((k) => k.key === key);
          if (at >= 0) kept.splice(at, 1);
          kept.push({ key, fn, saved: storage().getItem("rove:" + key) });
          return null;
        },
        forget(key) {
          storage().removeItem("rove:" + key);
          return null;
        },
        focus(selector) {
          // after the next drawing, so the element is there
          Promise.resolve().then(() => Promise.resolve()).then(() => {
            const el = doc && doc.querySelector(selector);
            if (el && el.focus) el.focus();
          });
          return null;
        },
        instead() {
          if (eventNow) eventNow.preventDefault();
          return null;
        },
        on_key(fn) {
          if (!doc) return null;
          doc.addEventListener("keydown", (e) => {
            const tag = e.target && e.target.tagName;
            if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
            callRove(fn.roveId, [{ key: e.key, shift: e.shiftKey, ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey }]);
          });
          return null;
        },
        size() {
          return { width: win.innerWidth || 0, height: win.innerHeight || 0 };
        },
        draw(canvasId, commands) {
          const canvas = doc && doc.getElementById(canvasId);
          if (!canvas || !canvas.getContext) throw new Error(`there's no canvas with id "${canvasId}"`);
          drawOnCanvas(canvas.getContext("2d"), commands);
          return null;
        },
      },
      wire: {
        send(method, url, data, headers, then) {
          const init = { method, headers: Object.assign({}, headers || {}) };
          if (data !== null && data !== undefined && method !== "GET" && method !== "HEAD") {
            if (typeof data === "string" || data instanceof FormData) init.body = data;
            else {
              init.body = JSON.stringify(data);
              if (!Object.keys(init.headers).some((h) => h.toLowerCase() === "content-type")) {
                init.headers["Content-Type"] = "application/json";
              }
            }
          }
          fetch(url, init)
            .then(async (r) => {
              const text = await r.text();
              const type = r.headers.get("content-type") || "";
              let body = text;
              if (type.includes("json") && text) {
                try {
                  body = readData(text);
                } catch (e) {
                  body = text;
                }
              }
              if (!r.ok) {
                // What the server says to people, like harbor's err(why).
                if (r.status < 500 && r.status !== 404 && type.startsWith("text/plain") && text.trim()) return { $err: text.slice(0, 300) };
                const why = typeof body === "string" ? body.slice(0, 300) : JSON.stringify(body).slice(0, 300);
                return { $err: `${r.status} ${r.statusText}${why ? ": " + why : ""}` };
              }
              return { $ok: body };
            })
            .catch((e) => ({ $err: `couldn't reach ${url}: ${e && e.message ? e.message : e}` }))
            .then((result) => {
              callRove(then.roveId, [result]);
              releaseFn(then);
            });
          return null;
        },
        socket(url, onMessage, onChange) {
          const full = url.startsWith("/") && win.location ? `${win.location.protocol === "https:" ? "wss" : "ws"}://${win.location.host}${url}` : url;
          const ws = new WebSocket(full);
          const id = nextTimer++;
          sockets.set(id, ws);
          ws.onmessage = (e) => {
            let data = e.data;
            try {
              data = readData(e.data);
            } catch (err) {
              /* plain text */
            }
            fromSocket = true;
            try {
              callRove(onMessage.roveId, [data]);
            } finally {
              fromSocket = false;
            }
          };
          if (onChange) {
            ws.onopen = () => callRove(onChange.roveId, ["open"]);
            ws.onclose = () => callRove(onChange.roveId, ["closed"]);
          }
          return id;
        },
        say(id, data) {
          if (!sockets.has(id)) throw new Error("there's no socket " + id);
          const ws = sockets.get(id);
          if (!ws || ws.readyState !== 1) return false;
          ws.send(typeof data === "string" ? data : JSON.stringify(data));
          return true;
        },
        close(id) {
          const ws = sockets.get(id);
          if (ws) {
            ws.close();
            sockets.set(id, null); // hung up: say gives false from now on
          }
          return null;
        },
      },
    };

    // What page.keep watches: looked at soon after each drawing, not at
    // once, so a list isn't written out for every letter typed.
    const kept = []; // {key, fn, saved: the JSON in the storage}
    let keepTimer = 0;

    function saveKeptSoon() {
      if (kept.length === 0 || keepTimer) return;
      keepTimer = setTimeout(saveKept, 200);
    }

    function saveKept() {
      clearTimeout(keepTimer);
      keepTimer = 0;
      if (stopped) return;
      for (const k of kept) {
        depth++; // no need to draw again: looking changes nothing
        let value;
        try {
          value = callRove(k.fn.roveId, []);
        } finally {
          depth--;
        }
        if (value === undefined) continue;
        const now = JSON.stringify(value);
        if (now === k.saved) continue;
        storage().setItem("rove:" + k.key, now);
        k.saved = now;
      }
    }

    // The browser's storage, or, where a page isn't allowed it (some
    // embedded frames, Node.js), a stand-in that lasts until the page closes.
    let store = null;
    function storage() {
      if (store) return store;
      try {
        const local = win.localStorage;
        local.getItem("rove:");
        store = local;
      } catch (e) {
        const kept = new Map();
        store = {
          getItem: (k) => (kept.has(k) ? kept.get(k) : null),
          setItem: (k, v) => kept.set(k, String(v)),
          removeItem: (k) => kept.delete(k),
        };
      }
      return store;
    }

    // A list of drawing steps, like ["fill", "tomato"], ["rect", 10, 10, 50, 50].
    function drawOnCanvas(ctx, commands) {
      for (const c of commands || []) {
        if (!Array.isArray(c) || c.length === 0) continue;
        const [what, ...v] = c;
        switch (what) {
          case "clear":
            ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
            break;
          case "fill":
            ctx.fillStyle = v[0];
            break;
          case "stroke":
            ctx.strokeStyle = v[0];
            break;
          case "width":
            ctx.lineWidth = v[0];
            break;
          case "font":
            ctx.font = v[0];
            break;
          case "rect":
            ctx.fillRect(v[0], v[1], v[2], v[3]);
            break;
          case "outline":
            ctx.strokeRect(v[0], v[1], v[2], v[3]);
            break;
          case "circle":
            ctx.beginPath();
            ctx.arc(v[0], v[1], v[2], 0, Math.PI * 2);
            ctx.fill();
            break;
          case "line":
            ctx.beginPath();
            ctx.moveTo(v[0], v[1]);
            ctx.lineTo(v[2], v[3]);
            ctx.stroke();
            break;
          case "text":
            ctx.fillText(String(v[0]), v[1], v[2]);
            break;
          default:
            throw new Error(`page.draw doesn't know "${what}"`);
        }
      }
    }

    // A plain, readable look for pages made with the page library, so a
    // first app looks finished. page.show(view) <look: none> leaves it out.
    function addLook() {
      if (!doc || doc.getElementById("rove-look")) return;
      const el = doc.createElement("style");
      el.id = "rove-look";
      el.textContent = LOOK;
      doc.head.insertBefore(el, doc.head.firstChild);
    }

    // ---- Starting ----

    // A program built as JavaScript (app.js): load it, then start it with
    // what it needs from the page.
    async function startJs(source) {
      let program = source;
      if (typeof source === "string") {
        if (doc && doc.createElement) {
          await new Promise((resolve, reject) => {
            const script = doc.createElement("script");
            script.src = source;
            script.onload = resolve;
            script.onerror = () => reject(new Error(`couldn't load ${source}`));
            doc.head.appendChild(script);
          });
        } else {
          require(require("path").resolve(source));
        }
        program = root.RoveProgram;
      }
      jsProgram = program;
      if (win.addEventListener) win.addEventListener("hashchange", () => pageView && drawSoon());
      const host = {
        request: requestText,
        write: (fd, text) => writeOut(text, fd === 2),
        stopped: () => {
          const report = errText;
          errText = "";
          showStop(report);
        },
        exited: () => {
          stopped = true;
          flushOutput();
        },
      };
      depth++;
      try {
        program.start(host);
      } finally {
        depth--;
      }
      afterRove();
      return rove;
    }

    async function start(source) {
      if ((typeof source === "string" && /\.c?js(\?|$)/.test(source)) || (source && typeof source.start === "function"))
        return startJs(source);
      // [wasm]
      let module;
      if (source instanceof WebAssembly.Module) module = source;
      else if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) module = await WebAssembly.compile(source);
      else {
        const response = fetch(source);
        module = WebAssembly.compileStreaming
          ? await WebAssembly.compileStreaming(response).catch(async () => WebAssembly.compile(await (await fetch(source)).arrayBuffer()))
          : await WebAssembly.compile(await (await response).arrayBuffer());
      }
      instance = await WebAssembly.instantiate(module, {
        wasi_snapshot_preview1: wasi(),
        rove: {
          request,
          take,
          attempt,
          throw: () => {
            throw new RoveJump();
          },
          stopped: () => {
            throw new RoveStopped();
          },
        },
      });
      exports = instance.exports;
      memory = exports.memory;
      if (exports._initialize) exports._initialize();
      if (win.addEventListener) win.addEventListener("hashchange", () => pageView && drawSoon());
      depth++;
      try {
        exports.rove_start();
      } catch (e) {
        handleThrown(e);
      } finally {
        depth--;
      }
      afterRove();
      return rove;
      // [/wasm]
    }

    const rove = {
      start,
      call: (fn, ...args) => callRove(typeof fn === "function" ? fn.roveId : fn.id, args),
      get stopped() {
        return stopped;
      },
      api,
      drawNow: () => draw(),
      get memoryBytes() {
        return memory ? memory.buffer.byteLength : 0;
      },
    };
    return rove;
  }

  const LOOK = `
:root{--rove-ink:#1f2328;--rove-soft:#59636e;--rove-line:#d1d9e0;--rove-accent:#0b6bcb;--rove-danger:#cf222e;--rove-bg:#fff;--rove-panel:#f6f8fa}
@media (prefers-color-scheme:dark){:root{--rove-ink:#e6edf3;--rove-soft:#9198a1;--rove-line:#3d444d;--rove-accent:#4493f8;--rove-danger:#f85149;--rove-bg:#0d1117;--rove-panel:#151b23}}
body{margin:0;background:var(--rove-bg);color:var(--rove-ink);font:16px/1.5 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
#app{max-width:760px;margin:0 auto;padding:24px 20px}
#app h1,#app h2,#app h3{line-height:1.2;margin:0 0 .5em}
#app p{margin:0 0 .75em}
#app a{color:var(--rove-accent)}
#app button,#app .rove-button{font:inherit;padding:.45em .9em;border-radius:8px;border:1px solid var(--rove-line);background:var(--rove-panel);color:var(--rove-ink);cursor:pointer}
#app button:hover,#app .rove-button:hover{filter:brightness(.96)}
#app .rove-button{position:relative} #app .rove-button:focus-within{outline:2px solid var(--rove-accent);outline-offset:2px}
#app button.rove-primary{background:var(--rove-accent);border-color:var(--rove-accent);color:#fff}
#app button.rove-danger{background:var(--rove-danger);border-color:var(--rove-danger);color:#fff}
#app button.rove-subtle{background:none;border-color:transparent;color:var(--rove-accent)}
#app button:disabled{opacity:.5;cursor:default}
#app input:not([type=checkbox]):not([type=radio]),#app select,#app textarea{font:inherit;padding:.45em .6em;border-radius:8px;border:1px solid var(--rove-line);background:var(--rove-bg);color:var(--rove-ink);min-width:0}
#app .rove-row{display:flex;gap:.6em;align-items:center;flex-wrap:wrap}
#app .rove-column{display:flex;flex-direction:column;gap:.6em}
#app .rove-row>input:not([type=checkbox]){flex:1}
#app .rove-card{border:1px solid var(--rove-line);border-radius:12px;padding:16px;background:var(--rove-panel)}
#app .rove-muted{color:var(--rove-soft)}
#app .rove-problem{color:var(--rove-danger);margin:0}
#app ul.rove-list{padding-left:1.2em;margin:0 0 .75em}
#app table{border-collapse:collapse;width:100%}
#app th,#app td{text-align:left;padding:.4em .6em;border-bottom:1px solid var(--rove-line)}
#app label{display:inline-flex;gap:.4em;align-items:center}
#app canvas{align-self:flex-start;max-width:100%}
#app form{display:flex;gap:.6em;align-items:center;flex-wrap:wrap}
#app .rove-column>h2,#app .rove-column>h3{margin:.4em 0 0}
#rove-output:empty{display:none}
#rove-output{max-width:760px;margin:0 auto;padding:12px 20px;font:14px/1.45 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap}
`;

  const Rove = { create: createRove, look: LOOK };
  if (typeof module !== "undefined" && module.exports) module.exports = Rove;
  root.Rove = Rove;

  // <script src="rove-web.js" data-program="app.wasm"></script> starts it.
  if (typeof document !== "undefined" && document.currentScript && document.currentScript.dataset.program) {
    const program = document.currentScript.dataset.program;
    const app = createRove();
    Rove.app = app; // for poking at from the browser's console
    const begin = () => app.start(program).catch((e) => {
      console.error(e);
      const box = document.createElement("pre");
      box.style.cssText = "color:#cf222e;padding:16px;white-space:pre-wrap";
      box.textContent = `The Rove program couldn't start: ${e && e.message ? e.message : e}`;
      document.body.appendChild(box);
    });
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", begin);
    else begin();
  }

  // [live]
  // Live reload for `rove web`: when the program is built again, load it.
  if (typeof document !== "undefined" && typeof location !== "undefined" && document.currentScript &&
      document.currentScript.dataset.live) {
    let version = null;
    // A mistake in the last build: show it instead of an old program.
    fetch("/__rove/error", { cache: "no-store" })
      .then((r) => r.text())
      .then((error) => {
        if (!error) return;
        const show = () => {
          const box = document.createElement("div");
          box.id = "rove-stopped";
          box.style.cssText =
            "position:fixed;inset:auto 0 0 0;max-height:70vh;overflow:auto;z-index:2147483647;background:#1d1f21;color:#f5f5f5;" +
            "font:14px/1.45 ui-monospace,Menlo,Consolas,monospace;padding:16px 20px;border-top:4px solid #e5484d";
          const pre = document.createElement("pre");
          pre.style.cssText = "margin:0;white-space:pre-wrap";
          pre.textContent = error + "\n(Fix it and save: the page reloads.)";
          box.appendChild(pre);
          document.body.appendChild(box);
        };
        if (document.body) show();
        else document.addEventListener("DOMContentLoaded", show);
      })
      .catch(() => {});
    const check = () =>
      fetch("/__rove/version", { cache: "no-store" })
        .then((r) => r.text())
        .then((v) => {
          if (version !== null && v !== version) location.reload();
          version = v;
        })
        .catch(() => {})
        .then(() => setTimeout(check, 500));
    check();
  }
  // [/live]
})(typeof globalThis !== "undefined" ? globalThis : this);
