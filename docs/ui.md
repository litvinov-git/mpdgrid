# `src/ui.rs` and `build.rs`

`build.rs` compiles `main.slint` into Rust with the `fluent-dark` style; `ui.rs` includes the result, so the other modules
use `ui::MainWindow`, `ui::Cell` and so on. Clippy is off for the generated code.
