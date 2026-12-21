# Release review v0.4.15

## Release

Codex reviewed Talkis 0.4.15 on 2026-12-21. The release branch is
`release/v0.4.15` and the target tag is `v0.4.15`.

## Scope

The changes since `v0.4.14` include [PR #27](https://github.com/SerTimBerrners-Lee/talkis/pull/27),
version updates and release documentation. On Windows the widget uses pointer
events while idle and can recover when its own WebView2 browser blocks the UI.
The release keeps the existing audio pipeline, updater key and package formats.

## Checks run

The feature revision `caecbbf` passed 291 Bun tests and 159 Windows Rust
tests. Three Rust tests were marked ignored. The crash probe runs through
its parent test. The other two require a real microphone and an installed
NLLB translation model. Type checks, the production frontend build, six hotkey
tests and all four pull request checks passed.

An isolated Windows host with four WebView2 windows reproduced a cross-process
wait. The observer protected a busy widget, then recovered it after it became
idle. The replacement window responded in the same Talkis process. A Chromium
test covered pointer interaction and the transition out of idle.

The release checkout requires a fresh `bun run check:release`, the full Bun
suite and the serial Rust workspace tests. Windows packaging uses
`bun run build:release:windows` and the installer verifier. The signing key
is held in GitHub Actions. The [native preflight jobs](https://github.com/SerTimBerrners-Lee/talkis/actions/workflows/release-preflight.yml?query=branch%3Arelease%2Fv0.4.15)
build the macOS app and disk image, Windows installer, Linux AppImage and
Debian package. The Windows workstation cannot run native macOS or Linux builds.

## Manual review

- The Windows observer checks the browser ID, executable name, parent process
  and wait chain. It holds a process handle and rechecks the wait before acting.
- UI progress or a prolonged gap between samples clears the previous evidence.
  Active capture, processing, translation and visible settings or text windows
  prevent the observer from recycling the browser.
- The existing visibility check restores the widget according to the saved
  preference. Notices and text windows reopen on demand. Hotkey registration
  accepts the same shortcut again after a reload.
- Onboarding permissions, short utterance handling and silence filtering are
  unchanged. Both READMEs describe Windows recovery and its limits.

## Findings

No blocking issue emerged during code review. A controlled wait does not
establish what originally caused the browser to stop responding. Follow-up
`talkis-pc-f4t` covers the first two dictations after several hours of natural
idle time on Windows.

## Decision

Promotion to `main` requires successful local checks and all three preflight
jobs on the exact release commit. Only that commit may be tagged after
verifying the remote branch. Publication verification covers the updater
manifest, platform signatures and Windows checksum.
