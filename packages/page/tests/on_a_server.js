// The same view shown both ways, in a real browser: by page.show, running
// in the page, and by page.document, as finished HTML from a program on
// this computer. Both must give the same page, and look the same.
//
//   node tests/on_a_server.js path/to/rove
//
// Needs Playwright (npm i playwright).

const { execFileSync } = require("child_process");
const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "..");
const rove = path.resolve(process.argv[2] || "rove");
let failures = 0;

function check(what, got, want) {
  const ok = got === want;
  if (!ok) failures++;
  console.log(`${ok ? "✓" : "✗"} ${what}`);
  if (!ok) {
    let at = 0;
    while (got[at] === want[at]) at++;
    console.log(`  server:  ...${got.slice(Math.max(0, at - 60), at + 80)}\n  browser: ...${want.slice(Math.max(0, at - 60), at + 80)}`);
  }
}

// What's in #app, read back from the page the browser made: every element
// with its attributes, what its boxes hold, and how it looks.
function readPage() {
  const LOOKS = ["color", "background-color", "background-image", "font-size", "font-weight", "display", "gap", "padding", "border-radius", "box-shadow", "text-align", "letter-spacing", "width", "height"];
  const read = (node) => {
    if (node.nodeType === 3) return JSON.stringify(node.nodeValue);
    const attrs = Array.from(node.attributes)
      // In a page that's running, these (and what's in a text area) live on
      // the element instead, and are read from there below.
      .filter((a) => !["value", "checked", "selected"].includes(a.name))
      .map((a) => `${a.name}=${JSON.stringify(a.value)}`)
      .sort();
    for (const p of ["value", "checked", "selected"]) if (p in node && node.tagName !== "LI") attrs.push(`${p}:${node[p]}`);
    const look = getComputedStyle(node);
    const inside = node.tagName === "TEXTAREA" ? [] : Array.from(node.childNodes);
    const kids = inside.map(read).join("");
    return `<${node.tagName} ${attrs.join(" ")} {${LOOKS.map((l) => look.getPropertyValue(l)).join(";")}}>${kids}</>\n`;
  };
  const app = document.getElementById("app");
  app.normalize(); // join texts that touch, as reading HTML does
  return read(app);
}

(async () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "page-test-"));
  for (const f of ["view.rv", "browser.rv", "server.rv"]) fs.copyFileSync(path.join(__dirname, f), path.join(folder, f));
  const own = path.join(folder, "rove_packages", "page");
  fs.mkdirSync(own, { recursive: true });
  fs.copyFileSync(path.join(repo, "page.rv"), path.join(own, "page.rv"));
  const run = (...args) => execFileSync(rove, args, { cwd: folder, encoding: "utf8" });
  run("build", "browser.rv", "--web", "-o", "site");
  const whole = run("run", "server.rv");

  // The plain look is written in both page.rv and rove-web.js.
  const looks = fs.readFileSync(path.join(folder, "site", "rove-web.js"), "utf8").match(/const LOOK\s*=\s*`\n([^`]*)\n`;/)[1];
  check("page.document has the same built-in look", whole.match(/<style>([^]*?)<\/style>/)[1], looks);

  const types = { ".html": "text/html", ".js": "text/javascript" };
  const server = http.createServer((ask, answer) => {
    if (ask.url === "/server") return answer.writeHead(200, { "Content-Type": "text/html" }).end(whole);
    const file = path.join(folder, "site", ask.url === "/" ? "index.html" : path.basename(ask.url));
    if (!fs.existsSync(file)) return answer.writeHead(404).end();
    answer.writeHead(200, { "Content-Type": types[path.extname(file)] || "text/plain" }).end(fs.readFileSync(file));
  });
  await new Promise((ready) => server.listen(0, "localhost", ready));
  const url = `http://localhost:${server.address().port}`;

  const browser = await chromium.launch();
  for (const colorScheme of ["light", "dark"]) {
    const context = await browser.newContext({ colorScheme });
    const [running, sent] = [await context.newPage(), await context.newPage()];
    const problems = [];
    sent.on("pageerror", (e) => problems.push(String(e)));
    await running.goto(url + "/");
    await running.waitForSelector("#app h1");
    await sent.goto(url + "/server");
    check(`the same page both ways, ${colorScheme}`, await sent.evaluate(readPage), await running.evaluate(readPage));
    check(`no errors in the server's page, ${colorScheme}`, problems.join("\n"), "");
    if (process.env.PICTURES) {
      await running.screenshot({ path: path.join(process.env.PICTURES, `running-${colorScheme}.png`), fullPage: true });
      await sent.screenshot({ path: path.join(process.env.PICTURES, `sent-${colorScheme}.png`), fullPage: true });
    }
  }
  await browser.close();
  server.close();
  fs.rmSync(folder, { recursive: true });
  console.log(failures ? `${failures} failed` : "all passed");
  process.exit(failures ? 1 : 0);
})();
