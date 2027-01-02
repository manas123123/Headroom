# Security Policy

Headroom is built local-first with zero telemetry and zero cloud relay.

## How Credentials Are Handled
- Headroom-owned API keys and OAuth tokens are stored exclusively in **Windows Credential Manager** under the `Headroom/` namespace.
- Local CLI credential files (`~/.codex/auth.json`, `~/.claude/.credentials.json`, `~/.gemini/oauth_creds.json`) are read **strictly read-only**. Headroom never rotates another CLI's single-use refresh token or writes secrets into SQLite.
- Historical quota data in `%APPDATA%\Headroom\headroom.db` contains only non-secret usage percentages, timestamps, and credits.

## Reporting a Vulnerability
Please report security issues privately via GitHub Security Advisories instead of opening a public issue. Include steps to reproduce and your Windows/Headroom version.
