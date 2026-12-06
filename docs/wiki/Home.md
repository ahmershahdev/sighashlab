# SighashLab Wiki

<img src="https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/sighashlab-mark.png" width="72" height="72" alt="SighashLab logo">

SighashLab is a local Bitcoin workbench for regtest and signet. It decodes transactions and blocks, calculates signature hashes, verifies standard spends, and simulates child-pays-for-parent (CPFP) transaction selection.

## Quick start

1. Download the [v0.1.0 Windows x64 bundle](https://github.com/ahmershahdev/sighashlab/releases/download/v0.1.0/SighashLab-v0.1.0-windows-x64.zip) or choose a version on the [Releases page](https://github.com/ahmershahdev/sighashlab/releases).
2. Extract the entire ZIP and run `Start-SighashLab.cmd`.
3. Open [the local workbench](http://127.0.0.1:4173), choose **Transactions**, then select **Load example** and **Decode transaction**.

Leave the launcher window open while using the workbench. If you install the app from Edge or Chrome, it opens in a standalone window and still needs the local server. The [release checksum](https://github.com/ahmershahdev/sighashlab/releases/download/v0.1.0/SHA256SUMS.txt) can be compared with the output of `Get-FileHash .\SighashLab-v0.1.0-windows-x64.zip -Algorithm SHA256`.

![SighashLab transaction inspector](https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/transaction-workbench.png)

## Workbench reference

| Tool | Input | Result |
| --- | --- | --- |
| Decode transaction | Raw transaction hex | Inputs, outputs, scripts, witness and lock time |
| Calculate signature hash | Transaction, input index, hash type and script or spent outputs | Legacy, SegWit v0 or Taproot key path digest |
| Verify inputs | Signed transaction and all spent outputs in input order | Verification of standard P2PKH, native P2WPKH and P2TR key path inputs |
| Decode block | Raw block hex | Header fields and transaction count |
| Build template | Candidate transaction IDs, fees, weights, parent IDs and a weight limit | Selected transactions in dependency order, total fee and weight |

For **Verify inputs** and Taproot hashing, enter one spent output per line as `satoshis scriptPubKey`. Use **Load example** to try a signed spend without assembling those fields yourself. The workbench displays transaction IDs in conventional order and sighashes in raw digest order.

![CPFP workspace showing parent and child in block order](https://raw.githubusercontent.com/ahmershahdev/sighashlab/main/docs/assets/cpfp-workbench.png)

## Build from source

Install stable Rust and Node.js 22.12 or newer. From the repository root:

```sh
npm --prefix web ci
npm --prefix web run build
cargo run --locked -- --serve
```

If the workbench cannot bind to port 4173, close the other process using it and run the launcher again. The released executable also supports `--version` and can decode raw transaction hex from the command line.

## Verification and scope

Run `cargo test --locked` to check the Rust code. The [GitHub Actions workflow](https://github.com/ahmershahdev/sighashlab/actions/workflows/check.yml) also runs browser tests and compares results with Bitcoin Core on regtest.

The block decoder reads structure and header fields without checking proof of work or consensus validity. Spend verification covers the three standard script types listed above. The template builder assumes its candidates have already been validated.

[Contributing](https://github.com/ahmershahdev/sighashlab/blob/main/CONTRIBUTING.md) · [Security policy](https://github.com/ahmershahdev/sighashlab/security/policy) · [Changelog](https://github.com/ahmershahdev/sighashlab/blob/main/CHANGELOG.md)
