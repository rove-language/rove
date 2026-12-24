# Security policy

## Supported versions

Rove is v0.x. Only the **latest release** gets security fixes. Please
update before reporting.

| Version | Security fixes |
| --- | --- |
| latest 0.x release | yes |
| older releases | no |

## Reporting a problem

**Please don't open a public issue for a security problem.** Report it
privately instead, in one of these ways:

- **GitHub:** use "Report a vulnerability" on the
  [Security tab](https://github.com/rove-language/rove/security/advisories/new)
  of the repository.
- **Email:** security@rove-lang.org

Please include:

- what the problem is and what someone could do with it;
- the smallest Rove program or steps that show it;
- the Rove version (`rove` release or git commit) and your OS.

## What happens next

- We reply within **3 days** to say we've got your report.
- We aim to confirm the problem and agree a fix plan within **14 days**.
- We fix it in private, release the fix, and then publish an advisory.
- We credit you in the advisory, unless you'd rather we didn't.

## What counts

Examples of things we want to hear about:

- a Rove program that the checker accepts but that reads or writes memory it
  shouldn't, in code that doesn't use `use c` or `c fn`;
- `rove add` or the package tools fetching or running something they
  shouldn't;
- problems in the `harbor`, `http` or `net` libraries, such as a request that
  can crash a server;
- release files that don't match their published signatures.

Code inside `c fn` blocks is plain C, and its safety is up to its author.
