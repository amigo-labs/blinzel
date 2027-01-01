# blinzel-core

Pitfalls that code and git history do not show. The rules are in the root `AGENTS.md`.

- **`blinzel-core`'s batch tests need its `batch` feature.** `cargo test -p blinzel-core --lib batch::run` alone runs 0 tests and says ok; add `--features batch` (the workspace run gets it through `blinzel-ui`).
- **Animated JPEG XL fixtures: Ubuntu's `cjxl` (libjxl 0.7) drops the loop count** and writes 1000/1 ticks per second for APNG input (100/1 for GIF). A fixture that needs either is rewritten in its animation header afterwards; the header is not entropy coded, but the bits after it shift, so rebuild up to the end of the image header and pad to the byte where the first frame starts (`docs/specs/animations.md`, Decisions).
