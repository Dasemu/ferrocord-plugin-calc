# Calculator & Converter (Ferrocord plugin)

## Overview

Rust/wasm plugin for [Ferrocord](https://github.com/FerroApps/Ferrocord) with `/calc` and `/conv`
commands and a "Calculate" message action. Logic is pure and unit-tested in `src/expr.rs`,
`src/units.rs` and `src/format.rs`; `src/lib.rs` is the wasm glue. Keep permissions minimal, no
network, and never send messages (the plugin only edits the user's draft). See `README.md` and
`CONTRIBUTING.md`.

## Commands

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo clippy --target wasm32-unknown-unknown --release -- -D warnings`
- `./build.sh` builds `dist/calc-<version>.ferroplug` (+ `.sha256`)
- `FERROCORD_EXPECT_PLUGINS=1 cargo test` (needs `./build.sh` first for `tests/wasm.rs`)

## Git workflow

```
feat/* ─┐
fix/*  ─┴─► development ──(release PR)──► main
                            hotfix/* ───► main
```

- `main` holds released code; `development` is the integration branch and the default branch.
  Both are protected: no deletion, no force push, no direct commits. Changes land only through
  PRs with green CI.
- New work: branch from `development` as `feat/<topic>` or `fix/<topic>` and open the PR against
  `development`. This also applies to Claude Code worktrees and cloud sessions: never use
  `claude/*` or other prefixes, and never target `main` from a feature branch.
- Urgent production fix: branch from `main` as `hotfix/<topic>` and open the PR against `main`.
  CI merges `main` back into `development` afterwards.
- Release: PR from `development` to `main`, merged with a merge commit (no squash or rebase).
- Head branches are deleted automatically after the merge.
- CI (`.github/workflows/ci.yml`, job `ci`) runs lint, tests and build on every push to every
  branch and on every PR. It must pass before merging.
- Versioning is automatic (`.github/workflows/version.yml`), `X.Y.Z` starting at `1.0.0`:
  a merge into `development` bumps Z; `development` → `main` bumps Y and resets Z; `hotfix/*` →
  `main` bumps Z. Every bump on `main` is tagged `vX.Y.Z`. X is only bumped by hand, in a PR that
  edits the files listed in `.github/version-files`. Never change the version otherwise, and leave
  `version-bot` commits alone.
- Packages: `.github/workflows/release.yml` builds the `.ferroplug` package on every `vX.Y.Z` tag (every merge into `main`) and attaches it to the release.
- The version lives in `Cargo.toml`; `plugin.toml` is stamped with the tag version by the release workflow, so do not edit its `version` by hand.
