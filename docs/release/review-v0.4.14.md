# Release review v0.4.14

## Release

- Version: `0.4.14`
- Release branch: `release/v0.4.14`
- Target tag: `v0.4.14`
- Reviewer: Codex
- Date: 2026-12-01

## Scope

- The release includes the disk-space fixes from [PR #24](https://github.com/SerTimBerrners-Lee/talkis/pull/24).
- Updates and local models report the location and the space needed. Failed writes preserve the previous settings and history, and slow updates have an inactivity timeout.
- Review covered updater verification, filesystem staging and model extraction, replacement of the settings file, and compatibility with existing installations.

## Checks run

- Run `bun run check:release`, the complete frontend suite, and the serial Rust test suite on the final release checkout before promotion.
- Signed macOS build runs on the native GitHub runner. The Windows workstation has no release signing key or native macOS toolchain.
- [Release preflight for this branch](https://github.com/SerTimBerrners-Lee/talkis/actions/workflows/release-preflight.yml?query=branch%3Arelease%2Fv0.4.14) must pass on the exact release commit.
- Check the Windows installer with the native release verifier. The official signed build comes from GitHub Actions.
- The native Linux preflight builds AppImage and Debian packages.
- Regression tests cover a full disk during a settings save and interrupted model downloads. Verify the published updater metadata against the signed assets.

## Manual review

- The existing hotkey smoke suite covers the input state machine.
- The established onboarding flow uses the existing settings format and the new atomic writer.
- A regression test checks that a failed write leaves the saved widget preference intact.
- Existing transcription and silence handling are covered by the native test suite.
- Both READMEs document the 0.4.14 behavior.

## Findings

- Any failure in local release checks or required platform preflight blocks promotion.
- Manual microphone and widget checks on macOS and Linux are outside this Windows workstation run.
- Verify the update manifest, signatures and Windows installer checksum after publication.

## Decision

- Promote to `main` only after local checks and all three required platform builds pass.
- Confirm check runs against the exact tag commit before promotion.
- Push the tag only after verifying that `main` points to the checked commit.
