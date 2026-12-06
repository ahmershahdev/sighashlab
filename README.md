# SighashLab

A Bitcoin protocol toolkit in Rust: parse raw transactions and blocks (legacy, SegWit, Taproot), compute
sighashes, run scripts and build block templates. Every result is checked against Bitcoin Core on regtest and
against Core's test vectors. A small web visualiser shows any transaction field by field.

## Planned features

- Transaction and block parsers (legacy, SegWit, Taproot)
- Sighash for legacy, SegWit v0 (BIP 143) and Taproot (BIP 341)
- Script interpreter: P2PKH, P2WPKH, P2TR key path
- Block template builder that picks transactions by ancestor feerate (CPFP)
- Web visualiser (TypeScript, React)

## Stack

Rust, serde, Bitcoin Core regtest + RPC for checks, TypeScript and React for the visualiser.

## Status

Not started yet. First milestone: transaction parser, sighash and visualiser, with tests.

Regtest and signet only. Never use this with real funds.

## License

[MIT](LICENSE)
