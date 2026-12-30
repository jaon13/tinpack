# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes |

## Reporting a Vulnerability

Please report security issues privately via **GitHub Security Advisories** on `https://github.com/jaon13/tinpack/security/advisories/new` (do **not** open a public issue with exploit details).

Include:
1. Affected component (`tinpack` CLI, `tinpack-stub`, `tinpack-updater`, `tinpack-studio`, `tinpack-core`, `tinpack-update`, or `tinpack-ui`).
2. Version / commit SHA and Windows version.
3. Minimal reproduction steps and expected vs actual behavior.

## Security Model & Trust Boundaries

- **Single-EXE container integrity**: `TNPK` PE overlay containers verify payload CRC32 and SHA-256 digests before extracting or staging files.
- **Ed25519 signed update feeds**: `tinpack-update` verifies raw `releases.json.sig` Ed25519 signatures **before** parsing `releases.json`, and checks SHA-256 digests of delta and full packages (automatically falling back to full packages on `BaseHashMismatch`).
- **Atomic rollback & SQLite safety**: Install/upgrade mutations run under `ActionJournal` rollback protection; SQLite migrations and `.tpbak` backups use online WAL-safe snapshots with SHA-256 integrity checks.
- **Permissive Rust dependencies**: Enforced via `cargo-deny` ([deny.toml](deny.toml)). Zero GPL/AGPL crates.
- **No telemetry or hidden network access**: TinPack never transmits data unless explicitly instructed to check/download updates from a configured feed URL.
- **Unsigned binaries prior to SignPath onboarding**: Release artifacts generated before SignPath Foundation Authenticode signing should be verified against `SHA256SUMS` published on [GitHub Releases](https://github.com/jaon13/tinpack/releases).
