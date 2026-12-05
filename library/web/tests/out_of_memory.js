// Running out of memory, as JavaScript: a text doubled until JavaScript
// can't make it any longer must stop with Rove's report, the same one
// C gives, not a JavaScript error with its stack.
//
//   node library/web/tests/out_of_memory.js [path/to/rove]

const { spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const repo = path.resolve(__dirname, "../../..");
const rove = process.argv[2] || path.join(repo, "target/release/rove");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-oom-"));
const program = path.join(dir, "grow.rv");
fs.writeFileSync(
  program,
  ['var t = "ab"', "for i in 1...40:", "    t += t", "print(t.length)", ""].join("\n"),
);
const got = spawnSync(rove, ["run", "--js", program], { encoding: "utf8" });
fs.rmSync(dir, { recursive: true, force: true });
const text = (got.stdout + got.stderr).trimEnd();
const want = "Stopped: the computer ran out of memory.";
if (text !== want || got.status !== 1) {
  console.log(`✗ expected "${want}" and exit code 1, got exit code ${got.status}:\n${text}`);
  process.exit(1);
}
console.log("ok      a text too long for JavaScript stops with Rove's report");
