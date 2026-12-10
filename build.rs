//! Compiles `src/main.slint` into Rust, with the dark Fluent style.
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("src/main.slint", config).expect("main.slint did not compile");
}
