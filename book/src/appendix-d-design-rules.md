# Appendix D: Rove's Design Rules

These five rules settle arguments when new features are proposed for
Rove. A feature that breaks one doesn't go in. They're useful for your own
code too, especially for libraries other people will use.

## 1. Defaults first

Every feature must work well with zero settings. `sort(scores)` sorts
sensibly, `print(x)` prints sensibly, `harbor.serve(app)` serves on a
sensible port. Settings are for when you *want* something different, not
something you have to learn before you can start.

*For your code:* give every setting of your functions a default that's
right most of the time.

## 2. Settings are local

A setting belongs to one feature or one function. There are no
program-wide modes or master switches. Even a `using` line at the top of a
file names one feature (`using sort <method: quick>`), and `using ... in
<section>` narrows it further.

*Why:* a global switch changes code far away from where you flipped it.
With local settings, you can understand a line by looking at it and the
blocks around it.

## 3. Closest wins

A tag on a call beats a `using` block, which beats a `using` line, which
beats the default. You always find the setting that applies by looking
outward from the call.

## 4. Readable out loud

If a line can't be read aloud in plain words, simplify it.
`sort(scores) <order: high_first>` reads as "sort the scores, high first".
That's why Rove has `and`, `or` and `not` instead of symbols, `let` and
`var` instead of modifiers, and `1...5` for "one to five".

## 5. Nothing hidden

Errors, missing values and risky settings are always visible in the code.
A function that can fail returns a result you can see; `?` marks every
place an error is passed up; numbers stop instead of silently overflowing;
and any setting that trades safety for speed is written right on the thing
it affects, where a reviewer will see it.
