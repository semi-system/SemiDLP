# Security policy

SemiDLP is in the design stage. There is no supported release yet, so do not use it to protect real data.

## Reporting a vulnerability

Please do not open a public issue. Use **Security > Report a vulnerability** on the GitHub repository (private vulnerability reporting).

Useful details: affected version or commit, Windows version, whether the user was an administrator, and steps to reproduce. Use made-up data, never real sensitive files.

## What counts

- Using any SemiDLP component to gain privileges or run code.
- Getting labelled data out through a channel that `docs/CHANNELS.md` marks as blocked.
- Forging or rolling back a policy, command, update or event log.
- Reading another user's data or events.

Limits already listed in `docs/CHANNELS.md` and `docs/THREAT-MODEL.md`, such as a determined local administrator, are known. Ideas to narrow them are welcome as normal issues.
