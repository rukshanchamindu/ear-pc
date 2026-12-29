## Summary

<!-- Briefly describe what this PR changes and why. -->

## Type of Change

- [ ] `fix:` Bug fix
- [ ] `feat:` New feature
- [ ] `refactor:` Code refactoring / cleanup
- [ ] `test:` Adding or updating tests
- [ ] `docs:` Documentation / templates
- [ ] `chore:` CI / build / tooling

## Checklist

- [ ] `cargo test` passes locally with **0 warnings**
- [ ] `cargo build --release` succeeds (if UI/Windows code changed)
- [ ] No unnecessary dependencies added
- [ ] UI strings use ASCII characters (avoid missing glyphs like `→`, `…`, `•`)
- [ ] Tray-host mode (`--minimized`) still initializes no `eframe`/`winit`/OpenGL context
- [ ] New protocol/state/model/settings logic includes unit tests
