# Contributing

SighashLab welcomes fixes and improvements to the parser, signature hashing, supported spend verification, candidate selection, and browser workbench. Use synthetic, public specification, or regtest data in examples and tests.

1. Fork the repository and make a focused change on a branch.
2. Run the checks from the repository root:

   ```sh
   cargo fmt --all --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked
   npm --prefix web ci
   npm --prefix web run build
   ```

3. For parser, verification, or template changes, start the visualiser with `cargo run --locked -- --serve` and run `node scripts/regtest.mjs "<Bitcoin Core bin directory>"`.
4. Open a pull request describing the behavior change and the checks you ran.

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). Use the [Security Policy](SECURITY.md) for private vulnerability reports.
