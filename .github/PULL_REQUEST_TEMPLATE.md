## Summary

<!-- Describe what changed and why. -->

## Verification

<!-- Be explicit about what was compile-tested, unit-tested, and live-tested. -->

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets --locked -- -D warnings`
- [ ] `cargo test --locked`
- [ ] `bash -n scripts/*.sh` (if scripts were changed)
- [ ] Confirmed no tokens, credentials, or personal paths are included
