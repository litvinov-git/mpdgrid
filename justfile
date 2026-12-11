# Every check in one command. Cargo is capped and niced so the machine stays usable while it builds.
cargo := "systemd-run --user --scope -q -p CPUQuota=300% -p CPUWeight=20 nice -n 19 cargo"

# Format check, clippy without warnings, tests, rustdoc without warnings.
check:
    cargo fmt --all --check
    {{cargo}} clippy --workspace --release -j 3 -- -D warnings
    {{cargo}} test --workspace --release -j 3
    RUSTDOCFLAGS="-D warnings" {{cargo}} doc --workspace --release --no-deps --document-private-items -j 3

# Browse the generated code docs.
docs:
    {{cargo}} doc --workspace --release --no-deps --document-private-items -j 3 --open

# The release build of the egui app.
build:
    {{cargo}} build --release -j 3 -p mpdgrid
