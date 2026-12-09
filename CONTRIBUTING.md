# Contributing

- Logic lives in `src/expr.rs`, `src/units.rs` and `src/format.rs` (pure, unit-tested on the host);
  `src/lib.rs` is only the wasm glue.
- Before a PR: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --target wasm32-unknown-unknown --release -- -D warnings`, `cargo test`.
- A new unit goes in the `TABLE` in `src/units.rs` with normalized aliases (lowercase, no accents);
  a test checks aliases are unique. Add a test for it.
- Keep permissions minimal and the plugin free of network access (no currency conversion).
- Never send messages automatically; the plugin may only edit the user's draft.
- Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`). Branch from `development` as
  `feat/*` or `fix/*` and open the PR against `development`; the version is bumped automatically
  (see the Git workflow section in `CLAUDE.md`), never by hand.
