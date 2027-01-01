# Packages

Rove itself is the language, the compiler and the standard library.
Everything for one kind of program is a package, in its own folder in
[`packages/`](https://github.com/rove-language/rove/tree/main/packages), added to a project with `rove add`. A
package is copied into `rove_packages/` in your project, where you can
read it and even change it.

| Package | For |
| --- | --- |
| [`harbor`](harbor.md) | web apps: routes, templates, forms, sessions, JSON APIs, live pages without JavaScript |
| [`cellar`](cellar.md) | data in an SQLite database file |
| [`clockwork`](clockwork.md) | jobs that run by themselves: on a schedule, when files arrive, when a service calls |
| [`page`](page.md) | apps in the browser, built from plain values |
| [`wire`](wire.md) | asking servers for data from the browser, and WebSockets |
| [`kit`](kit.md) | tabs, dialogs, toasts, page numbers and more, for page apps |
| [`motion`](motion.md) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [`shape`](shape.md) | checking data from forms and servers, with clear messages |
| [`markdown`](markdown.md) | Markdown into HTML, safely |
| [`chart`](chart.md) | bar, line, pie and spark charts, as SVG |
| [`photo`](photo.md) | smaller copies of pictures, the right way up and without where they were taken |
| [`data`](data.md) | numbers and tables: statistics, CSV files, grouping, lines of best fit |
| [`calendar`](calendar.md) | days and dates: due dates, bookings, rotas and ages |
| [`talk`](talk.md) | ask AI models: answers word by word, pictures, and functions of yours a model may call |
| [`tensor`](tensor.md) | fast number arrays that can learn: what neural networks are made of |
| [`llm`](llm.md) | language models: train one on your own text, or open a Llama or Qwen model from Hugging Face, and let it write |
| [`game`](game.md) | 3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound |
| [`grade`](grade.md) | scoring an AI's work, with graders that prove themselves first, and trying cheats on graders in any language |
| [`evals`](evals.md) | asking a model many questions, losing no answers, and a score only when none are missing |
| [`login`](login.md) | accounts for harbor apps: sign up, sign in, roles and members-only pages |
| [`mail`](mail.md) | sending email: plain or styled, with files, and a practice box for tests |
| [`money`](money.md) | exact amounts of money: prices, tax, discounts and splitting a bill |
| [`pay`](pay.md) | taking payments in a harbor app, with Stripe or Razorpay |
| [`secrets`](secrets.md) | keeping passwords safely, and signing messages |
| [`robot`](robot.md) | vectors, angles, PID control, smoothing, timing and paths |
| [`robot_sim`](robot_sim.md) | a simulated 2D robot, built on `robot` |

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
