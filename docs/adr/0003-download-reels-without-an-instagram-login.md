# 0003. Download reels without an Instagram login
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
A logged-in connector hit a CAPTCHA loop, and automated logins risk the account. Public reels download
without credentials.
## Decision
We will read the saved reels from Instagram's own data export and download public reels with `yt-dlp`
without cookies or a login, paced about 20 seconds apart. We will never solve CAPTCHAs, use the user's browser
session or perform write actions. A reel Instagram withholds becomes `unavailable` and is not retried unless asked.
## Consequences
No credentials are stored or risked. Restricted reels cannot be noted. The user supplies the export file.
## Alternatives considered
- **A logged-in MCP connector**: blocked by a CAPTCHA and a larger security surface.
- **Browser cookies with yt-dlp**: puts the user's session in a tool's hands.
