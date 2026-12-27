# Security Policy

## Reporting a vulnerability

Please do **not** report security problems in public issues, pull requests or
discussions.

Report them privately through GitHub:
[**Report a vulnerability**](https://github.com/partcycle-app/partcycle/security/advisories/new)
(Security tab → "Report a vulnerability").

Include what you found, how to reproduce it, and what an attacker could do with
it. A proof of concept helps, but please don't access other people's data or
disrupt a running service to build one.

## What happens next

PartCycle is maintained by one person in their spare time, so these are targets,
not guarantees:

- You get a first reply within 7 days.
- Confirmed issues are fixed as fast as their severity calls for, and you hear
  about progress at least every 14 days.
- Once a fix is released, the advisory is published and you are credited,
  unless you prefer to stay anonymous.

There is no bug bounty.

## Supported versions

PartCycle is in alpha. Only the latest release and the latest commit on `main`
get security fixes; there are no backports.

## Testing

Please test on an installation of your own; the [README](README.md#development)
explains how to start one. The hosted version at <https://app.partcycle.app> is
only open to invited testers for now. If you are one, use only your own account
there, and don't run load tests or automated scans.
