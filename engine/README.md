# The 0.2.0 engine

A port of the simulation to Rust, planned in [the spec](../docs/spec-0.2.0.md). It isn't used by the app yet. So far it has everything that DNA decides:
growing a body, what the body can do, nerves, children, and the names of species.

    uv run engine/export.py     # from the main folder, first: the rules and examples from Python
    cd engine
    cargo test
    cargo run --release --example births

**Python is still where the rules are changed.** `export.py` carries the numbers over into `rules.json` and `src/rules.rs`, and writes examples of what Python makes of
thousands of strands of DNA. The tests check that Rust makes the same of them. So after a change to the numbers, run it again and commit what it wrote.
After a change to the logic, a test fails until that has been ported too.

`tests/machines.rs` checks that every machine gets the same results, to the last bit. That is why sines and powers go through `maths.rs`. `cargo clippy` complains
about any that don't.
