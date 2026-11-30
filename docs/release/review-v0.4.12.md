# Release review v0.4.12

## Release

- Version and target tag: `0.4.12` / `v0.4.12`
- Release branch: `release/v0.4.12`
- Base: `main`
- Reviewer: Codex
- Date: 2026-11-30

## Scope

- Adds local GigaAM v4 for Russian and English and GigaAM Multilingual-v2 for 21 languages.
- Preserves the installed GigaAM v3 and its selection until the user installs v4 and a real recognition test succeeds. An incomplete, failed, or cancelled installation leaves v3 available.
- Risks reviewed: model and native runtime integrity, first launch, installation state, language hints, silence, compatibility with the existing local model catalog, and updater artifact delivery.

## Checks run

- Windows 11 implementation `dffdf2f`: `bun x tsc --noEmit` and `bun test` passed (287 passed, 0 failed, 0 skipped).
- The native test binaries for the app and its speech sidecars passed with the static Microsoft C runtime and serial execution (148 passed, 0 failed, 3 ignored by default). The microphone test passed separately (1 passed, 0 failed). The crash probe runs through its parent, and the translation test requiring a separate language model was not run. The local build used only the desktop Rust library output to fit available disk space. Release Preflight builds with the committed packaging configuration.
- Windows 11 speech runtime: v3 continued to recognize speech with a required v4 file missing. Both new models recognized real Russian and English recordings and returned empty text for silence. The Tauri settings screen kept v3 selected during v4 installation and switched to v4 after verification. Model files for that UI check were staged locally and checked against their published sizes and hashes by the installer.
- The signed macOS and Linux bundles require their native runners. This workstation runs Windows, has no local updater signing key, and lacks space for a full local release build. GitHub Release Preflight runs `bun run check:release` and builds signed bundles for all three platforms.
- Candidate `10bcb42` passed the local TypeScript, frontend build, hotkey smoke, and native test checks. The final native run covered the app, speech sidecars, and text-model workspace target, with 149 passing tests including the separate microphone run, 0 failures, and 2 remaining skips. Locally, the test build skipped copying sidecars so it could run while the existing development app held its executables open. The remote bundle checks use the shipping configuration.
- [Release Preflight runs](https://github.com/SerTimBerrners-Lee/talkis/actions/workflows/release-preflight.yml?query=branch%3Arelease%2Fv0.4.12).

## Manual review

- The existing shortcut, microphone, widget, and paste flow still carries the audio to the selected local model. The new models return final text after recording.
- A USB microphone delivered samples across eight restarts, pause/resume, device failure recovery, and 20 seconds of idle. The complete microphone-to-paste interaction and Windows 10 sleep were not manually verified.
- The installer pins the source revisions and hashes of every downloaded model asset and the shared ONNX Runtime archive. The readiness marker requires a successful encoder and decoder run. GigaAM v3 remains supported by the same speech runtime.
- The new decoder returns text without timestamp alignment. README and README.ru document model selection, download sizes, and the supported platform configurations.
- The release version is synchronized in the frontend, Tauri configuration, Rust workspace, and lockfile. The release workflow requires all three platform checks on the tagged commit.

## Findings

- The implemented upgrade path passed review. The download and inference checks used Windows 11. Runtime execution on macOS and Linux was not manually exercised.
- The first Preflight run exposed an incompatibility between Cargo 1.100 and the locked Tauri build helper. It copied the text-model executable into the path Cargo needed for a build directory. Preflight and publication now use Rust 1.99.1 with a matching cache key. [Upstream Tauri fix](https://github.com/tauri-apps/tauri/pull/15831).
- The Beads CLI is unavailable on this workstation.

## Decision

- Promote the release branch to `main` and create `v0.4.12` only after `Preflight macos`, `Preflight windows`, and `Preflight linux` succeed on the exact release commit.
- Verify the public GitHub release, installer assets, signatures, and `latest.json` after publication.
