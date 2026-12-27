// Programs built for the web, in a real browser: builds the web examples,
// serves them with `rove web`, and clicks through them with Playwright's
// Chromium. (The page and wire packages have their own tests, in their
// repositories.)
//
//   node library/web/tests/in_browser.js [path/to/rove]
//
// Needs clang with WebAssembly support, and Playwright (npm i playwright).

const { spawn } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "../../..");
const rove = process.argv[2] || path.join(repo, "target/release/rove");
let failures = 0;
let port = 8900;

function check(what, got, want) {
  const ok = JSON.stringify(got) === JSON.stringify(want);
  if (!ok) failures++;
  console.log(`${ok ? "✓" : "✗"} ${what}${ok ? "" : `: got ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`}`);
}

// Serve a copy of an example, so changing it for a test leaves the real one alone.
async function serve(example, from_folder = path.join(repo, "examples/web"), more = []) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "rove-browser-test-"));
  for (const f of fs.readdirSync(from_folder)) {
    const from = path.join(from_folder, f);
    if (fs.statSync(from).isFile()) fs.copyFileSync(from, path.join(folder, f));
  }
  const at = port++;
  const server = spawn(rove, ["web", example, "--port", String(at), ...more], { cwd: folder });
  await new Promise((resolve, reject) => {
    server.stdout.on("data", (d) => String(d).includes("Serving") && resolve());
    server.on("exit", (code) => reject(new Error(`rove web stopped (${code})`)));
  });
  return { url: `http://localhost:${at}/`, folder, stop: () => server.kill() };
}

async function main() {
  const browser = await chromium.launch();
  const errors = [];
  const newPage = async () => {
    const page = await browser.newPage();
    page.on("pageerror", (e) => errors.push(e.message));
    return page;
  };

  // Clicks: JavaScript calls Rove functions, a stop shows a report, and the program goes on.
  {
    const s = await serve("clicks.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("h1");
    check("starts at 0", await page.textContent("h1"), "Clicks: 0");
    await page.click("text=Add one");
    await page.click("text=Add one");
    await page.waitForTimeout(50);
    check("JavaScript calls a Rove function", await page.textContent("h1"), "Clicks: 2");

    // A mistake while running: the report is shown, and the page goes on.
    const file = path.join(s.folder, "clicks.rv");
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace("count += 1", "count += [1][count]"));
    await page.waitForEvent("load", { timeout: 15000 });
    await page.waitForSelector("h1");
    await page.click("text=Add one");
    await page.click("text=Add one");
    await page.waitForSelector("#rove-stopped");
    const report = await page.textContent("#rove-stopped pre");
    check("a stop shows its report", report.split("\n").slice(0, 2), [
      "Stopped: there's no item at position 1. It has 1 item, at position 0.",
      "  --> clicks.rv, line 19",
    ]);
    check("the program keeps going after a stop", await page.textContent("h1"), "Clicks: 1");

    // A mistake found before running is shown instead of the program.
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace("fn show():\n    js.set([heading", "fn show():\n    js.set([headin"));
    await page.waitForEvent("load", { timeout: 15000 });
    await page.waitForSelector("#rove-stopped");
    check("a build mistake is shown", (await page.textContent("#rove-stopped pre")).split("\n")[0], `Error: I don't know anything called "headin".`);
    s.stop();
  }

  // JavaScript from Rove: browser objects, a snippet, and a module loaded later.
  {
    const s = await serve("from_js.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForFunction(() => ["Loaded it", "Called it"].every((w) => document.querySelector("#rove-output").textContent.includes(w)));
    const lines = (await page.textContent("#rove-output")).trim().split("\n");
    check("Math.max", lines[1], "The biggest of 3, 9 and 4 is 9.");
    check("Intl.NumberFormat", lines[3], "Formatted: ₹12,34,567.50");
    check("js.run", lines[4], "Hello From Rove");
    check("js.load", lines.find((l) => l.startsWith("Loaded it")), "Loaded it: rove-in-the-browser");
    check("js.call on a module calls its default export", lines.find((l) => l.startsWith("Called it")), "Called it: ROVE!");
    s.stop();
  }

  // A list changed in every way, many times: the page always shows what the
  // program says, and each item hears its own clicks.
  for (const way of [[], ["--wasm"]]) {
    const s = await serve("lists.rv", path.join(__dirname, "apps"), way);
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("#change");
    const wrong = await page.evaluate(async () => {
      const wait = () => new Promise((r) => setTimeout(r));
      for (let turn = 1; turn <= 400; turn++) {
        document.querySelector("#change").click();
        await wait();
        const list = document.querySelector("ul");
        const got = list.innerHTML;
        if (got !== window.wanted) {
          let at = 0;
          while (got[at] === window.wanted[at]) at++;
          at = Math.max(0, at - 40);
          return `turn ${turn}: ...${got.slice(at, at + 100)} instead of ...${window.wanted.slice(at, at + 100)}`;
        }
        const rows = [...list.children].slice(0, -1);
        const row = rows[turn % rows.length];
        row.querySelector("i").click();
        const words = `${row.querySelector("b").textContent} ${row.querySelector("i").textContent}`;
        if (window.heard !== words) return `turn ${turn}: ${words} was clicked, and ${window.heard} heard it`;
        await wait();
      }
      return "";
    });
    check(`a list that keeps changing shows the right things${way.length ? " (WebAssembly)" : ""}`, wrong, "");
    s.stop();
  }

  // Records that went to the page come back as records, as JavaScript and as WebAssembly.
  for (const way of [[], ["--wasm"]]) {
    const s = await serve("records.rv", path.join(__dirname, "apps"), way);
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForFunction(() => document.querySelector("#rove-output").textContent.trim().split("\n").length >= 3);
    const lines = (await page.textContent("#rove-output")).trim().split("\n");
    check(`records come back as records${way.length ? " (WebAssembly)" : ""}`, lines, ["Shape Point 3", "dict", "dict"]);
    s.stop();
  }

  // Many events, each making garbage, without the memory growing forever.
  {
    const s = await serve("ticker.rv", path.join(__dirname, "apps"));
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForFunction(() => document.title.startsWith("Ticks:"));
    await page.waitForTimeout(3000);
    const first = await page.evaluate(() => Rove.app.memoryBytes);
    await page.waitForTimeout(6000);
    const later = await page.evaluate(() => Rove.app.memoryBytes);
    const ticks = Number((await page.title()).split(" ")[1]);
    check("memory is collected between events", [ticks > 300, later <= Math.max(first * 2, 64 << 20)], [true, true]);
    s.stop();
  }

  check("no JavaScript errors", errors, []);
  await browser.close();
  console.log(failures ? `${failures} failed` : "all passed");
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
