# Security Policy

Tessera arranges your windows, so we take reports about how it handles windows,
scripts and diagnostics seriously. Thank you for helping keep it safe.

## Table of Contents

- [Support status](#support-status)
- [Threat model](#threat-model)
- [Reporting a vulnerability](#reporting-a-vulnerability)
- [What to include](#what-to-include)
- [Diagnostics and personal data](#diagnostics-and-personal-data)

## Support status

Tessera is in development. This document does not promise maintenance of old
versions or a security certification. The first supported profile is XFCE on X11
with Xfwm4, and the X11 protocol does not isolate clients of the same session from
each other.

## Threat model

- **Layout scripts are untrusted input.** The worker must stay in a separate
  process, with no host access to files, network, processes or modules, with
  memory and time limits, and with validation of the protocol and of the geometry
  it returns.
- These controls do not remove flaws in the libraries or in the operating system
  that Tessera depends on.
- The optional MCP server (see the [user guide](https://tesseratiling.app/en/docs/user-guide/)) is off by default. When
  enabled it listens on a local socket, and window titles are never exposed to
  agents.

## Reporting a vulnerability

**Do not publish exploit details, credentials or window data in a public issue.**

**A dedicated private channel for security reports has not been established yet.**
Until it is, do not post details anywhere public: not in an issue, a discussion or
a pull request. Instead:

1. If the repository's **Security** tab shows **Report a vulnerability**, use it.
   It opens an advisory visible only to the maintainers. This README could not
   confirm that the option is enabled.
2. Otherwise, contact the maintainer privately through the contact options on the
   GitHub profile of [@fabioluciano](https://github.com/fabioluciano), if any are
   listed, or through the channel where you obtained Tessera. Say only that you
   have a security report, and share details after a private channel is agreed.
3. If you use a package distributed by a third party, that distribution's private
   security channel can also forward the report to the responsible person.

There is no guaranteed response time. Agree on disclosure with whoever handles
your report.

## What to include

Once a private channel is agreed, share:

- the Tessera version or commit,
- your distribution, XFCE and Xfwm4 versions,
- minimal steps to reproduce,
- the impact you expect, and
- a demonstration that contains no sensitive data.

## Diagnostics and personal data

Window titles, application classes, paths, environment variables and settings can
contain personal data. Review diagnostics before sharing them. Never include tokens,
keys, cookies, X11 credentials or the full contents of your environment. Prefer
reproducing in a disposable session, and use
`tessera debug windows --redact-window-titles` when you share window lists.
