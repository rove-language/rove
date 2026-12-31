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
const name = "page";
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
  const newPage = async () => {
    const page = await browser.newPage();
    page.on("pageerror", (e) => errors.push(e.message));
    return page;
  };

  // Counter: clicks change the page, a stop shows a report, and the app goes on.
  {
    const s = await serve("counter.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("h1");
    check("counter starts at 0", await page.textContent("h1"), "Clicks: 0");
    await page.click("text=Add one");
    await page.click("text=Add one");
    await page.waitForTimeout(50);
    check("two clicks", await page.textContent("h1"), "Clicks: 2");
    await page.click("text=Reset");
    await page.waitForTimeout(50);
    check("reset", await page.textContent("h1"), "Clicks: 0");

    // A mistake while running: the report is shown, and other buttons still work.
    const file = path.join(s.folder, "counter.rv");
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace("count += 1", "count += [1][count]"));
    await page.waitForEvent("load", { timeout: 15000 });
    await page.waitForSelector("h1");
    await page.click("text=Add one");
    await page.click("text=Add one");
    await page.waitForSelector("#rove-stopped");
    const report = await page.textContent("#rove-stopped pre");
    check("a stop shows its report", report.split("\n").slice(0, 2), [
      "Stopped: there's no item at position 1. It has 1 item, at position 0.",
      "  --> counter.rv, line 10",
    ]);
    await page.click("text=Reset");
    await page.waitForTimeout(50);
    check("the app keeps going after a stop", await page.textContent("h1"), "Clicks: 0");

    // A mistake found before running is shown instead of the program.
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace("count = 0\n\nfn view", "cont = 0\n\nfn view"));
    await page.waitForEvent("load", { timeout: 15000 });
    await page.waitForSelector("#rove-stopped");
    check("a build mistake is shown", (await page.textContent("#rove-stopped pre")).split("\n")[0], `Error: "cont" doesn't exist yet.`);
    s.stop();
  }

  // To-dos: typing, Enter, ticking, routes, keys, and saving between visits.
  {
    const s = await serve("todos.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("input[name=words]");
    await page.waitForTimeout(100);
    check("the box has the cursor", await page.evaluate(() => document.activeElement.name), "words");
    await page.keyboard.type("Buy milk");
    await page.keyboard.press("Enter");
    await page.fill("input[name=words]", "Learn Rove");
    await page.click("text=Add");
    await page.fill("input[name=words]", "Ship it");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(50);
    check("the box empties after adding", await page.inputValue("input[name=words]"), "");
    await page.locator('label:has-text("Learn Rove") input').check();
    await page.waitForTimeout(50);
    check("count left", await page.textContent(".rove-muted"), "2 left");
    await page.click("text=Active");
    await page.waitForTimeout(50);
    check("active route", await page.locator("label").allTextContents(), ["Buy milk", "Ship it"]);
    await page.click("text=Done");
    await page.waitForTimeout(50);
    check("done route", await page.locator("label").allTextContents(), ["Learn Rove"]);
    await page.click("text=All");
    await page.fill("input[name=words]", "   ");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(400);
    await page.reload();
    await page.waitForSelector("label");
    check("kept between visits", await page.locator("label").allTextContents(), ["Buy milk", "Learn Rove", "Ship it"]);
    await page.locator('.rove-row:has-text("Buy milk") button').click();
    await page.waitForTimeout(50);
    check("remove one", await page.locator("label").allTextContents(), ["Learn Rove", "Ship it"]);
    s.stop();
  }

  // Boxes tied to a dictionary, and a form that says what's wrong.
  {
    const s = await serve("signup.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("#summary");
    check("page.show's title", await page.title(), "Sign up");
    await page.fill("input[type=number]", "3");
    await page.locator('label:has-text("Send me news") input').uncheck();
    await page.fill('input[placeholder="Find your town"]', "g");
    await page.waitForTimeout(50);
    check("boxes fill in a dictionary", await page.textContent("#summary"), "300 rupees, news false");
    check("and the page follows", await page.locator("li").allTextContents(), ["Agra", "Goa"]);
    await page.fill("input[type=number]", "");
    await page.waitForTimeout(50);
    check("an empty number box leaves the number alone", await page.textContent("#summary"), "300 rupees, news false");
    await page.fill("input[name=email]", "mia@home.in");
    await page.fill("input[name=password]", "short");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".rove-problem");
    check("a refused form says why", await page.textContent(".rove-problem"), "Use 8 characters or more");
    check("and keeps what was typed", await page.inputValue("input[name=email]"), "mia@home.in");
    await page.fill("input[name=password]", "long enough");
    await page.click("button:has-text('Sign up')");
    await page.waitForTimeout(50);
    check("and goes on once it's right", await page.textContent("#app"), "Welcome, mia@home.in!");
    s.stop();
  }

  // A game: frames, keys and a canvas, without the memory growing forever.
  {
    const s = await serve("bounce.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("canvas");
    await page.waitForTimeout(3000);
    const first = await page.evaluate(() => Rove.app.memoryBytes);
    await page.waitForTimeout(6000);
    const later = await page.evaluate(() => Rove.app.memoryBytes);
    check("memory is collected while a game runs", later <= Math.max(first * 2, 64 << 20), true);
    s.stop();
  }

  // Every piece page has.
  {
    const s = await serve("gallery.rv");
    const page = await newPage();
    await page.goto(s.url);
    await page.waitForSelector("#summary");
    await page.click("text=Primary");
    await page.fill("#name", "Ava");
    await page.selectOption("select", "Large");
    await page.locator("input[type=range]").fill("8");
    await page.locator('label:has-text("Send me news") input').check();
    await page.waitForTimeout(50);
    check("boxes, lists, sliders and ticks", await page.textContent("#summary"), "Hello Ava: Large, volume 8, news true.");
    check("a disabled button", await page.locator("button:has-text('Disabled')").isDisabled(), true);
    await page.fill("input[name=email]", "a@b.c");
    await page.locator("input[name=agree]").check();
    await page.click("button:has-text('Send')");
    await page.waitForSelector("#sent");
    check("a form hands over its fields", await page.textContent("#sent"), `Sent: {"email": "a@b.c", "agree": true}`);
    check("and empties", await page.inputValue("input[name=email]"), "");
    await page.click("text=A link");
    await page.keyboard.press("x");
    await page.waitForTimeout(1200);
    const status = await page.textContent("#status");
    check("routes, keys and timers", [status.startsWith("Route: /elsewhere"), status.endsWith("Key: x"), !status.includes("Seconds: 0 ")], [true, true, true]);
    check("raw HTML", await page.textContent("#raw"), "Some HTML");
    check("a table", await page.locator("td").allTextContents(), ["Mia", "91", "Zed", "78"]);
    check("the tab's title", await page.title(), "Gallery");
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
