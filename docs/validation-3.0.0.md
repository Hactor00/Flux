# Flux 3.0 validation

Version-specific package identities and completed Windows checks are recorded in `docs/validation/release.json` inside the final source archive. GitHub Actions retains the corresponding logs and Linux RPM validation. Historical screenshots and older reports are labelled by their original versions.

The release checks cover Rust units and integration tests, native HTTP/torrent sessions, separate audio muxing and M4A/Opus audio-only transfers, browser content scripts, Chrome and Firefox identities, installer registration/uninstall, signed updates, profile retention, window resizing and 20 locales. New archive tests reject path escapes, user-data entries and corrupt optional tools. Portable migration tests keep torrent destinations aligned with moved Downloads folders.

The reported waUdVfBRozk YouTube video was resolved up to 2160p and an audio-only M4A transfer completed through the isolated Flux engine with yt-dlp 2026.11.23. The output contained 28,251,130 bytes; its SHA-256 is recorded in live-media-3.0.0.json. This is separate from repeatable local fixture coverage. DRM, account challenges, every live website and physical drag/drop targets cannot be certified by fixture tests.
