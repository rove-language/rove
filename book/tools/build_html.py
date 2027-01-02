#!/usr/bin/env python3
"""Build the whole book as one HTML file:  python3 tools/build_html.py [out.html]

Needs pandoc. Reads src/SUMMARY.md for the order of the chapters."""
import os, re, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.join(here, "..")
src = os.path.join(root, "src")
out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(root, "rove-book.html")

summary = open(os.path.join(src, "SUMMARY.md")).read()
files = re.findall(r"\]\(([^)]+\.md)\)", summary)
parts, chapter = [], 0
for f in files:
    text = open(os.path.join(src, f)).read()
    # Fences: keep just the language for the reader; test options are for tools/test_examples.py.
    text = re.sub(r"^```rove\b[^\n]*$", "```rove", text, flags=re.M)
    text = re.sub(r"^```console\b[^\n]*$", "``` {.console}", text, flags=re.M)
    text = re.sub(r"^```output\s*$", "``` {.output}", text, flags=re.M)
    if f.startswith("ch"):
        chapter += 1
        text = re.sub(r"^# (.*)$", lambda m: "# %d. %s" % (chapter, m.group(1)), text, count=1, flags=re.M)
    parts.append(text)

md = "\n\n".join(parts)
cmd = ["pandoc", "-f", "markdown-implicit_figures", "-t", "html5", "--standalone",
       "--toc", "--toc-depth=2", "--template", os.path.join(here, "html", "template.html"),
       "--syntax-definition", os.path.join(here, "html", "rove.xml"),
       "--highlight-style", "pygments",
       "--metadata", "title=The Rove Programming Language",
       "--metadata", "subtitle=Reads like Python, compiles to C",
       "--metadata", "author=Akshaj Singhal and the Rove contributors",
       "--metadata", "pagetitle=The Rove Programming Language",
       "--variable", "css-inline=" + open(os.path.join(here, "html", "book.css")).read(),
       "-o", out]
subprocess.run(cmd, input=md.encode(), check=True)
print("Wrote", out)
