# How Rove is run

Rove is open to everyone, and it has one person who makes the final call.
This is how Python was run for most of its life, and it's how Rove works
too. It keeps the language consistent: one clear taste, instead of a design
pulled in many directions.

## The Guide

Rove's **Guide** is its creator, [@AkshajSinghal](https://github.com/AkshajSinghal).
The Guide:

- has the **final say** on the language, the standard library, the tools,
  this repository and anything published under the Rove name;
- decides which proposals are accepted, and can accept or turn down any
  change, even one that reviewers have approved;
- **gives and takes away roles** (Maintainer, Reviewer and any other), at
  any time, for any reason, without a vote. Being given a role is a sign of
  trust, not a permanent right;
- owns the `rove-language` GitHub organization, the `rove-lang.org` domain, the
  package registry and the Rove name and logo;
- can change this document.

The Guide stays in the role until they choose to step down. If they do,
they name the next Guide, or hand the project to a group they choose.

## Maintainers

Maintainers look after one area each, such as the compiler, the standard
library, the docs, the playground or an official package. They:

- review and merge pull requests in their area;
- triage issues and help new contributors;
- can say no to a change in their area; the Guide can overrule them.

Maintainers have write access to the repositories they look after, never
admin access. The Guide adds and removes Maintainers.

## Reviewers

Reviewers are trusted contributors who can review pull requests and label
issues, but can't merge. It's the usual step before becoming a Maintainer.

## Contributors

Anyone who opens an issue, answers a question, fixes a typo or sends code
is a contributor, and is credited in the release notes.

## How decisions are made

1. **Small changes** (bug fixes, docs, new tests, small library additions):
   one Maintainer approves and merges.
2. **Bigger changes** (new syntax, new settings, new libraries, anything
   that breaks existing code): someone writes a short **proposal** as a
   GitHub Discussion in the "Proposals" category, using the template in
   [CONTRIBUTING.md](CONTRIBUTING.md#proposing-a-language-change). Anyone can
   comment. The Guide then accepts, rejects or asks for changes, and writes
   down why.
3. **Disagreements** that can't be settled in review go to the Guide, whose
   decision is final.

## Who holds the keys

To keep control clear and safe:

- The Guide is the only **owner** of the `rove-language` GitHub organization,
  the domain and the release signing key.
- Maintainers get the smallest access their area needs.
- The `main` branch is protected: changes go in only through reviewed pull
  requests with passing tests.
- Access is reviewed every few months, and unused access is removed.

## Changing this document

Only the Guide changes this document. Changes are announced on the blog.
