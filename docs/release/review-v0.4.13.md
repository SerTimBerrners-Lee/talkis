# Release review v0.4.13

## Release

- Version and tag: `0.4.13` / `v0.4.13`
- Release branch: `release/v0.4.13`
- Target branch: `main`
- Reviewer: Codex
- Date: 2026-11-30

## Scope

- GigaAM v4 has a single download for live and after-recording dictation. An earlier installed GigaAM remains usable while the new package downloads and its local startup is checked.
- GigaAM Multilingual v2 Streaming adds live transcription for 21 languages.
- Portable x64 speech builds prevent the Windows startup crash on processors without AVX-512. Startup monitoring reports an early process exit separately from a readiness timeout.
- The centered microphone dialog handles requests from the trusted Talkis Settings page on Windows. Dismissing it leaves access unchanged and allows another request.

## Checks run

- The Windows development build on Ryzen 7 2700X verified both streaming packages with real Russian and English recordings. Both emitted draft text during the audio stream, returned one final result, and returned empty text for silence. Transcribing the saved recording returned the same final result.
- The model catalog test exercised a clean installation, preservation of the selected legacy package after a failed verification, and switching to the streaming package after success. The realtime preference uses the same installed package for both modes.
- In the Windows WebView with a test microphone, the permission dialog was centered, Escape dismissed the request, and retry allowed the user to give consent. The real device and OS privacy settings continue to control capture.
- The release checkout passed `bun test` with 291 successes and no failures. Run `bun run check:release` and the serial Windows Rust suite on the final release checkout before promotion.
- Signed installers are verified by the native macOS, Windows, and Linux runners. This Windows workstation has no updater signing key. The local Windows bundle check uses an unsigned test build if packaging tools are available.
- [Release preflight for this branch](https://github.com/SerTimBerrners-Lee/talkis/actions/workflows/release-preflight.yml?query=branch%3Arelease%2Fv0.4.13).

## Manual review

- Review covered the runtime startup guard and exit code propagation, model file integrity, streaming state and final flush, silent recordings, upgrade behavior, and consent handling.
- The microphone request stays scoped to the Settings origin. No permission is granted automatically.
- README.md and README.ru.md describe the current model options and release changes. App, Rust workspace, and lockfile versions are synchronized.

## Findings

- Microphone tests exercised Windows 11. An end-to-end Windows 10 resume-from-sleep test and manual dictation with real devices on macOS and Linux were outside this release check.

## Decision

- Promote the reviewed commit to `main` and tag it only after all three platform preflight checks pass on that exact commit.
- After publication, verify the installer assets, signatures, and updater metadata for all three platforms.
