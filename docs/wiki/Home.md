# SighashLab Wiki

![SighashLab logo](https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/sighashlab-mark.png)

![SighashLab transaction inspector](https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/transaction-workbench.png)

SighashLab is a local Bitcoin protocol workbench for regtest and signet. Use it to inspect transactions and blocks, calculate signature hashes, verify standard spends, and experiment with child-pays-for-parent (CPFP) selection.

## Download and start

Get the Windows x64 bundle from [GitHub Releases](https://github.com/ahmershahdev/sighashlab/releases/latest). Extract the ZIP, run `Start-SighashLab.cmd`, and open http://127.0.0.1:4173. Keep the terminal open while the workbench is running.

### Build from source

With stable Rust and Node.js 22.12 or newer installed, run these commands from the repository root:

```sh
npm --prefix web ci
npm --prefix web run build
cargo run --locked -- --serve
```

Open http://127.0.0.1:4173. You can also install the site as a desktop web app from a compatible browser. Keep the local Rust server running while you use it.

## Use the tools

| Workspace | What to provide | What you get |
| --- | --- | --- |
| Transactions | Raw transaction hex | Decoded inputs, outputs, scripts, witness, and lock time |
| Signature hash | Transaction, input index, hash type, and script or previous outputs | Legacy, SegWit v0, or Taproot key-path digest |
| Verify spends | Transaction and previous outputs in input order | Verification of standard P2PKH, native P2WPKH, and P2TR key-path inputs |
| Blocks | Raw block hex | Header fields and transaction count |
| Block templates | Candidate IDs, fees, weights, parent IDs, and a weight limit | Selected transactions in dependency order, fee, and weight |

Use **Load example** to try transaction decoding, verification, block decoding, or CPFP selection. Transaction IDs display in conventional order. Sighash digests display in raw digest order.

![CPFP workspace showing parent and child in block order](https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/cpfp-workbench.png)

## Verify and contribute

Run `cargo test --locked` for the local suite. With Bitcoin Core installed and the workbench running, run `node scripts/regtest.mjs "<Bitcoin Core bin directory>"` for the independent regtest checks.

See the [repository](https://github.com/ahmershahdev/sighashlab) for code and contributions. Use the [Security tab](https://github.com/ahmershahdev/sighashlab/security) to look for the private vulnerability reporting option.
