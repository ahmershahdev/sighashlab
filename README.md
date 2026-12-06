<p align="center">
  <img src="web/public/favicon.svg" width="76" height="76" alt="SighashLab logo">
</p>

# SighashLab

[![CI](https://github.com/ahmershahdev/sighashlab/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/ahmershahdev/sighashlab/actions/workflows/check.yml)
[![Latest release](https://img.shields.io/github/v/release/ahmershahdev/sighashlab)](https://github.com/ahmershahdev/sighashlab/releases/latest)

A Bitcoin protocol toolkit in Rust. The transaction inspector decodes legacy and witness transactions and calculates legacy, SegWit v0 (BIP 143), and Taproot key path (BIP 341) signature hashes.

![Transaction workspace showing the decoded transaction](docs/assets/transaction-workbench.png)

## Download

Get the Windows x64 ZIP from [GitHub Releases](https://github.com/ahmershahdev/sighashlab/releases/latest). Extract it, run `Start-SighashLab.cmd`, and open http://127.0.0.1:4173. The bundle includes the server and compiled frontend.

See the [wiki](https://github.com/ahmershahdev/sighashlab/wiki) for the workbench guide. To reproduce the Windows bundle, run `powershell -File scripts/package-windows.ps1` with Rust and Node.js installed.

## Run locally

Install stable Rust and Node.js 22.12 or newer. From the repository root:

```sh
npm --prefix web ci
npm --prefix web run build
cargo run --locked -- --serve
```

Open http://127.0.0.1:4173. The single-page visualiser has workspaces for transactions, blocks, and block templates. Decode fields, calculate a signature hash, verify supported spends, or select a CPFP package. Load an example to try the decoder or template builder. The tool is intended for regtest and signet experiments.

The CLI also decodes raw hex with `cargo run --locked -- <transaction-hex>`. The library parser returns previous transaction IDs in wire byte order. The visualiser displays them in the conventional reversed order and displays signature hashes in raw digest order.

## Desktop and metadata

Use the browser's installation menu to open the workbench in a standalone desktop window. The installed app uses the local Rust server, so start it before opening the app.

Local builds request no indexing. For an approved public HTTPS origin, set `SIGHASHLAB_PUBLIC_URL` before building to generate the canonical link and absolute social preview URLs. This setting changes metadata only. The local server remains restricted to loopback and is not a public hosting setup.

## Verification

Run the browser suite with `npm --prefix web run test:e2e` after installing Chromium with `npx playwright install chromium` in `web`. Set `SIGHASHLAB_BROWSER_CHANNEL=chrome` to use installed Chrome instead. Run `npm --prefix web run test:coverage` for the browser source report. For Rust line and region coverage on Linux, install `cargo-llvm-cov` and the `llvm-tools-preview` Rust component, then run `cargo llvm-cov --locked`.

`cargo test --locked` checks parsing, all 500 [Bitcoin Core legacy sighash vectors](https://github.com/bitcoin/bitcoin/blob/v32.1/src/test/data/sighash.json), and published [BIP 143](https://github.com/bitcoin/bips/blob/master/bip-0143.mediawiki) and [BIP 341](https://github.com/bitcoin/bips/blob/master/bip-0341/wallet-test-vectors.json) examples.

With the visualiser server running and Bitcoin Core installed, run `node scripts/regtest.mjs "<Bitcoin Core bin directory>"`. This creates an isolated regtest node, checks signed legacy, SegWit v0, and Taproot spends, and compares decoded transactions, a mined block, and a CPFP package with Bitcoin Core. CI runs the same check.

## Rust library

- `parse_transaction` and `parse_block` decode wire data. They do not check proof of work, the merkle root, or consensus validity.
- `sighash` computes legacy, SegWit v0, and Taproot key path signature hashes.
- `script::verify_input` checks standard P2PKH, native P2WPKH, and P2TR key path spends with supplied previous outputs. The supported script templates are intentionally limited.
- `template::build_template` selects ancestor packages from supplied mempool candidates. It assumes the candidates have already been validated and returns their order, total fee, and weight. Reserve weight for the block header and coinbase before passing the limit.

[MIT license](LICENSE.txt) | [Contributing](CONTRIBUTING.md) | [Code of Conduct](CODE_OF_CONDUCT.md) | [Security](SECURITY.md)
