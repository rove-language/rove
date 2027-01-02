# Rove's packages

Everything for one kind of program is a package here. They come with the
installer, and one command puts one in your project:

```console
$ rove add harbor
```

They're grouped by what you're making. The groups are only headings: every
package is a folder right here, and is added and used by its own name.

## Web

Sites, servers and apps in the browser.

| Package | For |
| --- | --- |
| [harbor](harbor) | web apps and sites: routes, pages, forms, sessions and live pages |
| [page](page) | web apps that run in the browser, built from plain values |
| [wire](wire) | ask servers for data from the browser, and WebSockets |
| [kit](kit) | tabs, dialogs, toasts and more, for page apps |
| [motion](motion) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [markdown](markdown) | turn Markdown into HTML, safely |
| [web](web) | websites from folders of Markdown, with a sidebar and search |
| [photo](photo) | smaller copies of pictures, the right way up and without where they were taken |

## Data

Keeping it, reading it, checking it and drawing it.

| Package | For |
| --- | --- |
| [cellar](cellar) | keep data in a database file, with SQLite |
| [data](data) | numbers and tables: statistics, CSV files, grouping, lines of best fit and grids |
| [shape](shape) | check that data has the shape you expect, with clear messages |
| [chart](chart) | bar, line, pie and spark charts, drawn as SVG |

## Business

Accounts, money, dates and email.

| Package | For |
| --- | --- |
| [login](login) | accounts for harbor apps: sign up, sign in, roles and members-only pages |
| [secrets](secrets) | keep passwords safely, and sign messages |
| [pay](pay) | take payments in a harbor app, with Stripe or Razorpay |
| [money](money) | exact amounts of money: prices, tax, discounts and splitting a bill |
| [calendar](calendar) | days and dates: due dates, bookings, rotas and ages |
| [mail](mail) | send email: plain or styled, with files, and a practice box for tests |

## AI

Asking models, testing them and training them.

| Package | For |
| --- | --- |
| [talk](talk) | ask AI models: answers word by word, pictures, and functions of yours a model may call |
| [evals](evals) | ask a model many questions, and get a score only when no answer is missing |
| [grade](grade) | score an AI's work, with graders that prove themselves first |
| [tensor](tensor) | fast number arrays that can learn: what neural networks are made of |
| [llm](llm) | small language models: train one on your own text, and let it write |

## Games

3D games, in the browser and as apps.

| Package | For |
| --- | --- |
| [game](game) | 3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound |
| [godot](godot) | your game's code in Rove, in a project made with the Godot editor: nodes, signals, settings in the inspector |

## Automation

Jobs that run by themselves.

| Package | For |
| --- | --- |
| [clockwork](clockwork) | jobs that run by themselves: on a schedule, when files arrive, or when a service calls |

## Robots

Robot programs, and a place to try them.

| Package | For |
| --- | --- |
| [robot](robot) | building blocks for robot programs |
| [robot_sim](robot_sim) | a simulated 2D robot to try robot programs on |

## Where a new package goes

1. **Look for a home first.** If people would only use it together with a
   package that's here, make it part of that package.
2. **Pick the group by what someone is making**, not by how the package works.
   `login` uses a database and web pages, but people look for it when their
   business needs accounts, so it's in Business. If two groups fit, take the one
   where someone who has never heard of the package would look.
3. **Start a new group only when none fits**, for a kind of program Rove had
   nothing for. One package is enough to start it.
4. **The folder is `packages/NAME`, never `packages/GROUP/NAME`.** `rove add NAME`
   and `use NAME` depend on it. So a package can change group later, and no
   program notices. A name, once released, stays.

Then add it to these, in the same group and order:

- `GROUPS` in `tools/src/add.rs`, which is what `rove add` prints
- `PACKAGES` in `selfhost/load.rv`, by name
- the tables here, in the main `README.md` and in `docs/packages/index.md`
- `docs/SUMMARY.md`, with a page of its own in `docs/packages/`
- the list in chapter 12 of the book
- `skills/rove/references/web.md` and the `rove add` line in `docs/llms.txt`,
  where AI tools look

`cargo test` checks all but `docs/llms.txt`, and names the one you forgot.
