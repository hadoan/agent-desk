# Obscura in Agent Desk

This folder is a copy of the Obscura browser engine, licensed under Apache-2.0. See `LICENSE`. Agent Desk builds it into a separate program, `obscura.exe`, and runs it as its own confined process. Nothing here is linked into Agent Desk.

| Item | Value |
| --- | --- |
| Upstream | https://github.com/h4ckf0r0day/obscura |
| Release | `v0.2.9` |
| Commit | `96b49561f5682443c560bd602829360d81b7b25f` |
| Copied | `Cargo.toml`, `Cargo.lock`, `LICENSE`, `README.md`, `SECURITY.md`, `deny.toml`, `crates/`, `vendor/`, `render-repros/` |
| Left out | Sponsor images, website documentation, CI and release scripts, packaging manifests, agent instruction files and `vendor/wreq-util/.gitignore`. None of them takes part in the build |

## Changes made by Agent Desk

These files differ from the upstream commit:

- `crates/obscura-cdp/src/server.rs`: while a CDP connection is open, cookies and local storage are saved periodically when `OBSCURA_STORAGE_CHECKPOINT_MS` is set to 250 or more. Upstream saves only when the connection closes, so a crash lost a fresh sign-in. The same change is kept as a patch in `scripts/obscura/0001-storage-checkpoint.patch` for use against a newer upstream.

Record every further change in this list. After changing anything in this folder, review the diff and run `pwsh -NoProfile -File scripts/obscura/pin-source.ps1` so the staged source review accepts it.

## Build

`pwsh -NoProfile -File scripts/obscura/build.ps1` builds the standard rendering configuration and stages the program, this notice, the license and a dependency list for the desktop bundle. The `vendor/` crates and the engine's other dependencies carry their own licenses.
