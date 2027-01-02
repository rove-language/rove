# Packages

Rove itself is the language, the compiler and the standard library.
Everything for one kind of program is a package, in its own folder in
[`packages/`](https://github.com/rove-language/rove/tree/main/packages), added to a project with `rove add`. A
package is copied into `rove_packages/` in your project, where you can
read it and even change it.

They're grouped by what you're making. The groups are only headings: a
package is always added and used by its own name.

## Web

Sites, servers and apps in the browser.

| Package | For |
| --- | --- |
| [`harbor`](harbor.md) | web apps: routes, templates, forms, sessions, JSON APIs, live pages without JavaScript |
| [`page`](page.md) | apps in the browser, built from plain values |
| [`wire`](wire.md) | asking servers for data from the browser, and WebSockets |
| [`kit`](kit.md) | tabs, dialogs, toasts, page numbers and more, for page apps |
| [`motion`](motion.md) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [`markdown`](markdown.md) | Markdown into HTML, safely |
| [`web`](https://github.com/rove-language/rove/tree/main/packages/web) | websites from folders of Markdown, with a sidebar and search |
| [`photo`](photo.md) | smaller copies of pictures, the right way up and without where they were taken |

## Data

Keeping it, reading it, checking it and drawing it.

| Package | For |
| --- | --- |
| [`cellar`](cellar.md) | data in an SQLite database file |
| [`data`](data.md) | numbers and tables: statistics, CSV files, grouping, lines of best fit |
| [`shape`](shape.md) | checking data from forms and servers, with clear messages |
| [`chart`](chart.md) | bar, line, pie and spark charts, as SVG |

## Business

Accounts, money, dates and email.

| Package | For |
| --- | --- |
| [`login`](login.md) | accounts for harbor apps: sign up, sign in, roles and members-only pages |
| [`secrets`](secrets.md) | keeping passwords safely, and signing messages |
| [`pay`](pay.md) | taking payments in a harbor app, with Stripe or Razorpay |
| [`money`](money.md) | exact amounts of money: prices, tax, discounts and splitting a bill |
| [`calendar`](calendar.md) | days and dates: due dates, bookings, rotas and ages |
| [`mail`](mail.md) | sending email: plain or styled, with files, and a practice box for tests |

## AI

Asking models, testing them and training them.

| Package | For |
| --- | --- |
| [`talk`](talk.md) | ask AI models: answers word by word, pictures, and functions of yours a model may call |
| [`evals`](evals.md) | asking a model many questions, losing no answers, and a score only when none are missing |
| [`grade`](grade.md) | scoring an AI's work, with graders that prove themselves first, and trying cheats on graders in any language |
| [`tensor`](tensor.md) | fast number arrays that can learn: what neural networks are made of |
| [`llm`](llm.md) | language models: train one on your own text, or open a Llama or Qwen model from Hugging Face, and let it write |

## Games

3D games, in the browser and as apps.

| Package | For |
| --- | --- |
| [`game`](game.md) | 3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound |
| [`godot`](godot.md) | your game's code in Rove, in a project made with the Godot editor: nodes, signals, settings in the inspector |

## Automation

Jobs that run by themselves.

| Package | For |
| --- | --- |
| [`clockwork`](clockwork.md) | jobs that run by themselves: on a schedule, when files arrive, when a service calls |

## Robots

Robot programs, and a place to try them.

| Package | For |
| --- | --- |
| [`robot`](robot.md) | vectors, angles, PID control, smoothing, timing and paths |
| [`robot_sim`](robot_sim.md) | a simulated 2D robot, built on `robot` |

## Adding a package

```console
$ rove add                  # list them
$ rove add harbor           # download one into this project
$ rove add harbor --update  # replace it with a fresh copy
$ rove add ../my_package    # add your own, from a folder
```

`rove add` downloads with git. A package that uses another brings it
along: `rove add kit` adds `page` too. `ROVE_PACKAGES_URL` sets where
packages come from, for a mirror.

See [Libraries and packages](../reference/modules.md) for how `use` finds
them. A registry for publishing your own packages on the web is planned
(see [Status](../status.md)).
