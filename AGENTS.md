# claude-code-bash-wrapper

A public repo: everything here is published. Keep machine-specific paths, names and project details out of it.

- Check before committing: `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`,
  `cargo test --release`, and `powershell -NoProfile -ExecutionPolicy Bypass -File tests\install.Tests.ps1`. CI runs
  the same on windows-latest.
- Building while Claude Code runs the installed copy is fine: the build output is `target\`, not the installed copy.
  Install a local build with `.\install.ps1 -FromFile target\release\bash.exe`.
- Release: bump `version` in Cargo.toml, commit, then tag `vX.Y.Z` and push the tag. The Release workflow tests,
  builds x64 and ARM64, and publishes the binaries with SHA256SUMS.txt, which install.ps1 downloads.
- Commits use the GitHub no-reply identity set in this clone's git config.
