// Builds the examples with `rove web`, in a fresh project folder each, and
// clicks through them with Playwright's Chromium.
//
//   node tests/in_browser.js [path/to/rove]
//
// Needs rove (on your PATH, or given), clang with WebAssembly support, and
// Playwright (npm i playwright). Other packages these use come from
// ROVE_PACKAGES_DIR, a folder holding their checkouts side by side, or
// else are downloaded with `rove add`.

const { spawn, execFileSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");

const here = path.resolve(__dirname, "..");
const name = "kit";
const rove = process.argv[2] || "rove";
let failures = 0;
let port = 8900 + Math.floor(Math.random() * 500);

function check(what, got, want) {
  const ok = JSON.stringify(got) === JSON.stringify(want);
  if (!ok) failures++;
  console.log(`${ok ? "✓" : "✗"} ${what}${ok ? "" : `: got ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`}`);
}

// This package, as a project would have it after `rove add`.
function copyPackage(from, to) {
  fs.cpSync(from, to, { recursive: true, filter: (f) => !/[\\/](\.git|node_modules|tests)$/.test(f) });
}

// A project folder with the example's files, this package, and the ones it needs.
function project(folder, needs) {
  const at = fs.mkdtempSync(path.join(os.tmpdir(), `rove-${name}-test-`));
  for (const f of fs.readdirSync(folder)) {
    const from = path.join(folder, f);
    if (fs.statSync(from).isFile()) fs.copyFileSync(from, path.join(at, f));
  }
  copyPackage(here, path.join(at, "rove_packages", name));
  for (const other of needs) {
    const local = process.env.ROVE_PACKAGES_DIR && path.join(process.env.ROVE_PACKAGES_DIR, other);
    if (local && fs.existsSync(local)) copyPackage(local, path.join(at, "rove_packages", other));
    else execFileSync(rove, ["add", other], { cwd: at, stdio: "inherit" });
  }
  return at;
}

// Serve an example with `rove web`, in its own project folder.
async function serve(example, { from = path.join(here, "examples"), needs = [] } = {}) {
  const folder = project(from, needs);
  const at = port++;
  const server = spawn(rove, ["web", example, "--port", String(at)], { cwd: folder });
  let said = "";
  await new Promise((resolve, reject) => {
    server.stdout.on("data", (d) => String(d).includes("Serving") && resolve());
    server.stderr.on("data", (d) => (said += d));
    server.on("exit", (code) => reject(new Error(`rove web stopped (${code}): ${said}`)));
  });
  return { url: `http://localhost:${at}/`, folder, stop: () => server.kill() };
}

async function main() {
  const browser = await chromium.launch();
  const errors = [];
  const page = await browser.newPage({ viewport: { width: 1000, height: 900 } });
  page.on("pageerror", (e) => errors.push(e.message));
  const s = await serve("showcase.rv", { needs: ["page", "shape", "chart", "markdown"] });
  await page.goto(s.url);
  await page.waitForSelector(".kit-nav");

  // The dashboard: stats, tabs that change the chart, and page numbers.
  check("stats", await page.locator(".kit-stat-value").allTextContents(), ["1280", "109"]);
  check("the bar chart", await page.locator("#chart rect").count() >= 6, true);
  await page.click(".kit-tabs >> text=Lines");
  await page.waitForTimeout(50);
  check("a tab changes the chart", await page.locator("#chart polyline").count(), 2);
  check("the chosen tab is marked", await page.getAttribute(".kit-tabs button.kit-chosen", "aria-selected"), "true");
  await page.click(".kit-tabs >> text=Shares");
  await page.waitForTimeout(50);
  check("a pie", await page.locator("#chart path").count(), 3);
  await page.click(".kit-pager >> text=3");
  await page.waitForTimeout(50);
  check("page numbers", (await page.locator("#visitors li").allTextContents())[0], "Visitor 21");
  check("the pager hides far pages", await page.locator(".kit-gap").count(), 0);
  await page.click(".kit-pager >> text=5");
  await page.waitForTimeout(50);
  check("the last page", await page.locator("#visitors li").allTextContents(), ["Visitor 41", "Visitor 42", "Visitor 43", "Visitor 44", "Visitor 45", "Visitor 46", "Visitor 47"]);
  check("next is off on the last page", await page.locator(".kit-pager button").last().isDisabled(), true);

  // Notes: Markdown shown as it's typed, with HTML kept as text.
  await page.click(".kit-nav >> text=Notes");
  await page.waitForSelector("#preview");
  check("the nav marks where you are", await page.textContent(".kit-nav .kit-here"), "Notes");
  check("Markdown preview", await page.locator("#preview h1").textContent(), "Shopping");
  await page.fill("#note", "## Hi <script>x</script>\n\n*soft*");
  await page.waitForTimeout(50);
  check("typed Markdown", [await page.locator("#preview h2").textContent(), await page.locator("#preview em").textContent(), await page.locator("#preview script").count()], ["Hi <script>x</script>", "soft", 0]);

  // Sign up: shape's problems, a dialog, a toast.
  await page.click(".kit-nav >> text=Sign up");
  await page.waitForSelector("form");
  check("an empty list says so", await page.textContent(".kit-empty"), "Nobody has signed up yet.");
  await page.fill("input[name=email]", "not an email");
  await page.fill("input[name=age]", "9");
  await page.click("button:has-text('Sign up')");
  await page.waitForSelector(".kit-problems");
  check("shape's problems are listed", await page.locator(".kit-problems li").allTextContents(), [
    "name: is empty",
    "email: should be an email address, but it's \"not an email\"",
    "age: should be from 13 to 120, but it's 9",
    "plan: is missing",
  ]);
  await page.fill("input[name=name]", "Mia");
  await page.fill("input[name=email]", "mia@example.com");
  await page.fill("input[name=age]", "31");
  await page.fill("input[name=plan]", "pro");
  await page.click("button:has-text('Sign up')");
  await page.waitForSelector(".kit-dialog");
  check("a dialog asks", await page.textContent(".kit-dialog h2"), "Sign up Mia?");
  check("the dialog has the keyboard", await page.evaluate(() => document.activeElement.id), "kit-dialog");
  await page.keyboard.press("Escape");
  await page.waitForTimeout(50);
  check("Escape closes it", await page.locator(".kit-dialog").count(), 0);
  await page.fill("input[name=name]", "Mia");
  await page.fill("input[name=email]", "mia@example.com");
  await page.fill("input[name=age]", "31");
  await page.fill("input[name=plan]", "pro");
  await page.click("button:has-text('Sign up')");
  await page.waitForSelector(".kit-dialog");
  await page.click("text=Yes, sign up");
  await page.waitForSelector(".kit-toast");
  check("a toast says so", (await page.textContent(".kit-toast")).startsWith("Signed up Mia"), true);
  check("and the list has them", await page.locator("td").allTextContents(), ["Mia", "mia@example.com", "pro"]);
  if (process.env.SCREENSHOTS) {
    await page.screenshot({ path: path.join(process.env.SCREENSHOTS, "signup.png") });
    await page.click(".kit-nav >> text=Dashboard");
    await page.click(".kit-tabs >> text=Lines");
    await page.waitForTimeout(100);
    await page.screenshot({ path: path.join(process.env.SCREENSHOTS, "dashboard.png") });
  }
  await page.waitForTimeout(4200);
  check("the toast goes away", await page.locator(".kit-toast").count(), 0);
  s.stop();

  check("no JavaScript errors", errors, []);
  await browser.close();
  console.log(failures ? `${failures} failed` : "all passed");
  process.exit(failures ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
