// wire in a real browser: builds tests/client.rv and the guestbook, as
// JavaScript and as WebAssembly, serves them with harbor, and reads what
// the pages show.
//
//   node tests/in_browser.js path/to/rove [folder with page and harbor in it]
//
// Without the folder, page and harbor are downloaded by `rove add`.
// Needs Playwright (npm i playwright), and clang for WebAssembly.

const { spawn, execFileSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "..");
const rove = path.resolve(process.argv[2] || "rove");
const packages = process.argv[3] && path.resolve(process.argv[3]);
let failures = 0;

function check(what, got, want) {
  const ok = JSON.stringify(got) === JSON.stringify(want);
  if (!ok) failures++;
  console.log(`${ok ? "✓" : "✗"} ${what}${ok ? "" : `: got ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`}`);
}

// A folder with the two halves, their packages, and the page built into site/.
function project(from, kind) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "wire-test-"));
  for (const f of ["client.rv", "server.rv"]) fs.copyFileSync(path.join(from, f), path.join(folder, f));
  const run = (...args) => execFileSync(rove, args, { cwd: folder, stdio: "pipe" });
  const own = path.join(folder, "rove_packages", "wire");
  fs.mkdirSync(own, { recursive: true });
  fs.copyFileSync(path.join(repo, "wire.rv"), path.join(own, "wire.rv"));
  for (const name of ["page", "harbor"]) run("add", packages ? path.join(packages, name) : name);
  run("build", "client.rv", "--web", ...kind, "-o", "site");
  const wasm = fs.readdirSync(path.join(folder, "site")).some((f) => f.endsWith(".wasm"));
  if (wasm !== kind.includes("--wasm")) throw new Error("the build isn't the kind asked for");
  return folder;
}

async function serve(folder) {
  const server = spawn(rove, ["run", "server.rv"], { cwd: folder, detached: true });
  let said = "";
  await new Promise((resolve, reject) => {
    const hear = (d) => {
      said += d;
      if (/http:\/\/localhost:\d+/.test(said)) resolve();
    };
    server.stdout.on("data", hear);
    server.stderr.on("data", hear);
    server.on("exit", (code) => reject(new Error(`the server stopped (${code}): ${said}`)));
  });
  server.removeAllListeners("exit");
  const stopped = new Promise((resolve) => server.on("exit", resolve));
  return {
    url: said.match(/http:\/\/localhost:\d+/)[0],
    // The program is a child of `rove run`, so stop the whole group.
    stop: () => (process.kill(-server.pid), stopped),
  };
}

async function main() {
  const browser = await chromium.launch();
  for (const [name, kind] of [["JavaScript", []], ["WebAssembly", ["--wasm"]]]) {
    const errors = [];
    const open = async (url) => {
      const page = await browser.newPage();
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(url);
      return page;
    };

    let server = await serve(project(__dirname, kind));
    let page = await open(server.url);
    await page.waitForFunction(() => document.body.innerText.includes("say after close: ") && document.querySelectorAll("p").length >= 17, null, { timeout: 15000 }).catch(() => {});
    const lines = await page.$$eval("p", (ps) => ps.map((p) => p.textContent));
    const line = (start) => lines.filter((l) => l.startsWith(start + ": ")).map((l) => l.slice(start.length + 2));
    check(`${name}: get gives JSON as a dictionary`, line("get"), ["Mia 6"]);
    check(`${name}: anything else is text`, line("words"), ["ok just words"]);
    check(`${name}: a missing page is an err`, line("missing").map((l) => l.slice(0, 7)), ["err 404"]);
    check(`${name}: so is no server`, line("unreachable").map((l) => l.startsWith("err couldn't reach http://localhost:1/: ")), [true]);
    check(`${name}: post sends JSON`, line("post"), ['POST {"a":[1,true]} application/json none none']);
    check(`${name}: text goes as it is, with headers`, line("text").map((l) => l.replace("text/plain;charset=UTF-8", "text")), ["POST plain text abc d:e"]);
    check(`${name}: put`, line("put"), ["PUT [1,2] application/json none none"]);
    check(`${name}: delete`, line("delete"), ["DELETE  none none none"]);
    check(`${name}: say before the socket is open gives false`, line("early say"), ["false"]);
    check(`${name}: say on an open socket gives true`, line("say"), ["true"]);
    check(`${name}: messages both ways`, line("socket"), ["welcome", '{"n":1}']);
    check(`${name}: open, then closed by the server`, line("state"), ["open", "closed"]);
    check(`${name}: say after the server hung up gives false`, line("late say"), ["false"]);
    check(`${name}: say after wire.close gives false, however often it's closed`, line("say after close"), ["false"]);
    check(`${name}: and so does a socket closed before it opened`, line("brief say"), ["false"]);
    check(`${name}: an Answer is empty at first`, line("not yet"), ["nothing true"]);
    check(`${name}: then it fills in`, await page.textContent("#count"), "1");
    await page.click("text=Again");
    await page.waitForFunction(() => document.querySelector("#count").textContent === "2", null, { timeout: 5000 }).catch(() => {});
    check(`${name}: and can be asked for again`, await page.textContent("#count"), "2");
    check(`${name}: what a route refuses with is all there is to read`, line("refused"), ["err a note needs some words"]);
    const file = (n, words) => ({ name: n, mimeType: "text/plain", buffer: Buffer.from(words) });
    await page.setInputFiles("input[type=file]", [file("a.txt", "héllo"), file("b.txt", "")]);
    await page.waitForSelector("text=files: ok");
    check(`${name}: files go as a form`, await page.$$eval("p", (ps) => ps.map((p) => p.textContent).filter((l) => l.startsWith("files: "))), ["files: ok Two & more, 0, false, a.txt text/plain 6, b.txt text/plain 0"]);
    await page.$eval("#drop", (el) => {
      const given = new DataTransfer();
      given.items.add(new File(["12345"], "c.png", { type: "image/png" }));
      el.dispatchEvent(new DragEvent("drop", { dataTransfer: given, bubbles: true, cancelable: true }));
    });
    await page.waitForSelector("text=dropped: c.png 5");
    check(`${name}: an Answer that didn't come says why`, (await page.textContent("#missing")).slice(0, 3), "404");
    check(`${name}: data can't be a piece of the page`, [await page.locator("#sneaky script").count(), (await page.textContent("#sneaky")).includes('"tag":"script"')], [0, true]);
    check(`${name}: nor can data that is nearly one`, [await page.locator("#half script").count(), (await page.textContent("#half")).includes('"tag":"script"')], [0, true]);
    await page.close();
    await server.stop();

    server = await serve(project(path.join(repo, "examples/guestbook"), kind));
    page = await open(server.url);
    await page.waitForSelector("text=First!");
    await page.fill("input[name=name]", "Leo");
    await page.fill("input[name=words]", "Hello <b>all</b>");
    await page.click("button:has-text('Sign')");
    await page.waitForSelector("text=Leo");
    check(`${name}: the guestbook shows a new message`, (await page.textContent("#app")).includes("Leo Hello <b>all</b>"), true);
    const other = await open(server.url);
    await other.waitForSelector("text=Leo");
    await page.click("button:has-text('Sign')");
    await page.waitForSelector(".rove-problem");
    check(`${name}: and why one was refused`, (await page.textContent(".rove-problem")).includes("name is missing"), true);
    check(`${name}: with the messages still there`, (await page.textContent("#app")).includes("First!"), true);
    await server.stop();
    check(`${name}: no script errors`, errors, []);
  }
  await browser.close();
  console.log(failures ? `${failures} failed` : "All passed");
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e.stderr ? String(e.stderr) : e);
  process.exit(1);
});
