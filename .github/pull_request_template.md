<!-- What the change does and why, in a few sentences. Link the issue it closes. -->

## What changed

## Pictures

<!-- Before and after, from `cargo run --release -- ... --headless --screenshot file.png`.
     Generated pictures only. Delete this section if no plant looks different. -->

## Checks

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --release --all-targets -- -D warnings`, and again with `-p verdant-plants`
- [ ] `cargo test --release`: give the counts and how long `generate` took
- [ ] Old presets are unchanged (`presets_are_what_they_were`), or the change is meant and
      `crates/verdant-plants/tests/presets.snapshot` is updated with the reason below
- [ ] Old parameter files still load: every new field has a `#[serde(default)]` that grows
      the old plant
- [ ] Nothing floats at any level of detail, in still air or in wind
- [ ] `crates/verdant-plants` still builds without Bevy
- [ ] README, AGENTS.md and the pictures in `docs/` match the change (flags, numbers, looks)

## Known gaps

<!-- What this leaves undone or untested. Delete if none. -->
