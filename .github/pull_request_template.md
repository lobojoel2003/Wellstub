## What this changes

<!-- One or two sentences. Link the issue it closes, e.g. "Closes #12". -->

## How it was tested

- [ ] `pytest` in `parsers/` (and a new sample or test file for parser changes)
- [ ] `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` in `app/src-tauri/`
- [ ] `npm run typecheck && npm run lint && npm test` in `app/`
- [ ] Tried in the app (`npm run tauri dev`)

## Checklist

- [ ] No real statements, 1099s, bank exports or personal details are included.
- [ ] `CHANGELOG.md` has an entry under *Unreleased* for user-visible changes.
- [ ] New parsers follow `docs/writing-a-parser.md` and ship with a fictional sample.
