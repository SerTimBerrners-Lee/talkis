# Talkis v0.4.16 review

## Release

- Version `0.4.16`
- Release branch `release/v0.4.16`
- Target tag `v0.4.16`
- Reviewed by Codex on 2026-12-28

## Scope

- Reviewed the changes since `v0.4.15` from PR #28, the desktop version files
  and both READMEs. The cloud service and publishing workflows are unchanged.
- Telegram TinyASR adds offline dictation, call transcription and timed file
  transcription in Russian, English and Ukrainian. The recognition mode carries
  its own active indicator. A separate text model is still required for summaries.
- The catalog offers new speech, text and translation models on clean profiles.
  Installed or selected older models stay accessible on upgrades.
- Local chat preserves message roles and removes leading reasoning blocks
  and labelled echoes of the prompt from displayed replies.

## Checks run

- `bun run check:versions`, `git diff --check v0.4.15` and `bun run test`
  passed locally. The frontend suite covered 314 tests across 45 files.
- The feature branch passed the Rust application and sidecar tests, including
  the local chat prompt tests. The release check repeats the locked Rust suites,
  `bun run check:release` and a separate Windows production build using
  `bun run build:release:windows`.
- This Windows host cannot run `bun run build:release:macos` or
  `bun run build:release:linux` natively. The [release preflight](https://github.com/SerTimBerrners-Lee/talkis/actions/workflows/release-preflight.yml?query=branch%3Arelease%2Fv0.4.16)
  on the final commit is the record of native macOS, Windows and Linux builds.
  Updater signatures use the key configured in GitHub Actions.
- Checked clean and upgraded profiles with simulated settings, chat history
  and local responses. TinyASR checks used synthetic speech, pauses and weak
  signals. New catalog weights were not downloaded for the release checks.

## Manual review

- Hotkey capture, applying shortcuts, onboarding permissions, widget placement
  and notices retain their existing paths. The onboarding changes concern
  model selection. No physical microphone or live call was used in this review.
- TinyASR installation verifies model files before marking the pack ready.
  The desktop and speech sidecar agree on the protocol version. Reviewed
  partial and final transcript replacement, silence handling and timed output.
- The catalog filter accounts for installations and active choices. Hy-MT
  uses a separate runtime from summaries. Shutdown handles both runtimes.
- Both READMEs document the release, offline models and native build commands.

## Findings

No blocking issue was found in the reviewed changes. One synthetic Ukrainian
sample gave an empty file transcript and poor live results. This remains a
model quality follow-up in `talkis-pc-v5f`. Checks with synthetic inputs do
not establish recognition quality on real calls. The catalog checks cover
selection and integration, not comparative quality or speed of the new weights.

## Decision

Promotion requires passing local checks and green `Preflight macos`,
`Preflight windows` and `Preflight linux` on the exact commit being promoted.
The tag may only be pushed after confirming that commit on remote `main`.
Verify the updater manifest, platform downloads, signatures and Windows
checksum after publication.
