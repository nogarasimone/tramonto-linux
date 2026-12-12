# Contributing to Tramonto™ for Linux

Thanks for helping! Bug reports and pull requests are welcome.

- **Bugs:** open an issue with the "Bug report" form and paste the output of `tramonto doctor`.
- **Pull requests:** fork, create a branch, open a PR against `main`. Nobody pushes to `main` directly:
  every PR needs green checks (format, clippy, tests, secret scan, packages) and the maintainer's approval.
- Before pushing: `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test`.
- Describe user-visible changes under `## [Unreleased]` in `CHANGELOG.md`; packages and release notes are generated from it.
- Menu text lives in `src/i18n.rs` in six languages (en, it, de, fr, es, pt).
- Contributions are licensed under GPL-3.0-or-later. The name "Tramonto" and the logo are trademarks of
  Intarmour® (see `NOTICE.md`): forks must use another name and icon.

## Releasing (maintainer)

1. Move `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` in CHANGELOG.md and set `version` in Cargo.toml, via a PR.
2. After merging, tag: `git tag vX.Y.Z && git push origin vX.Y.Z`. The Release workflow builds and publishes the packages.
