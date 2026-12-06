use sighashlab::{parse_transaction, sighash::segwit_v0};

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn bip143_native_p2wpkh() {
    let tx = parse_transaction(&hex(concat!(
        "0100000002fff7f7881a8099afa6940d42d1e7f6362bec38171ea3edf433541db4e4ad969f0000000000eeffffff",
        "ef51e1b804cc89d182d279655c3aa89e815b1b309fe287d9b2b55d57b90ec68a0100000000ffffffff02",
        "202cb206000000001976a9148280b37df378db99f66f85c95a783a76ac7a6d5988ac",
        "9093510d000000001976a9143bde42dbee7e4dbe6a21b2d50ce2f0167faa815988ac11000000"
    ))).unwrap();
    let script = hex("76a9141d0f172a0ecb48aee1be1f2687d2963ae33f71a188ac");
    assert_eq!(
        segwit_v0(&tx, 1, &script, 600_000_000, 1)
            .unwrap()
            .as_slice(),
        hex("c37af31116d1b27caf68aae9e3ac82f1477929014d5b917657d0eb49478cb670")
    );
    let details = sighashlab::sighash::explain_segwit_v0(&tx, 1, &script, 600_000_000, 1).unwrap();
    assert_eq!(
        details.preimage.unwrap(),
        hex(concat!(
            "0100000096b827c8483d4e9b96712b6713a7b68d6e8003a781feba36c31143470b4efd37",
            "52b0a642eea2fb7ae638c36f6252b6750293dbe574a806984b8e4d8548339a3b",
            "ef51e1b804cc89d182d279655c3aa89e815b1b309fe287d9b2b55d57b90ec68a01000000",
            "1976a9141d0f172a0ecb48aee1be1f2687d2963ae33f71a188ac0046c32300000000ffffffff",
            "863ef3e1a92afbfdb97f31ad0fc7683ee943e9abcf2501590ff8f6551f47e5e51100000001000000"
        ))
    );
    assert!(segwit_v0(&tx, 2, &script, 600_000_000, 1).is_err());
}

#[test]
fn bip143_single_anyone_can_pay() {
    let tx = parse_transaction(&hex(concat!(
        "0100000002e9b542c5176808107ff1df906f46bb1f2583b16112b95ee5380665ba7fcfc0010000000000ffffffff",
        "80e68831516392fcd100d186b3c2c7b95c80b53c77e77c35ba03a66b429a2a1b0000000000ffffffff02",
        "80969800000000001976a914de4b231626ef508c9a74a8517e6783c0546d6b2888ac",
        "80969800000000001976a9146648a8cd4531e1ec47f35916de8e259237294d1e88ac00000000"
    ))).unwrap();
    let script =
        hex("0063ab68210392972e2eb617b2388771abe27235fd5ac44af8e61693261550447a4c3e39da98ac");
    assert_eq!(
        segwit_v0(&tx, 0, &script, 16_777_215, 0x83)
            .unwrap()
            .as_slice(),
        hex("e9071e75e25b8a1e298a72f0d2e9f4f95a0f5cdf86a533cda597eb402ed13b3a")
    );
    let script = hex("68210392972e2eb617b2388771abe27235fd5ac44af8e61693261550447a4c3e39da98ac");
    assert_eq!(
        segwit_v0(&tx, 1, &script, 16_777_215, 0x83)
            .unwrap()
            .as_slice(),
        hex("cd72f1f1a433ee9df816857fad88d8ebd97e09a75cd481583eb841c330275e54")
    );
}

#[test]
fn bitcoin_core_legacy_vectors() {
    let vectors: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/core-sighash.json")).unwrap();
    for (i, vector) in vectors.iter().enumerate().skip(1) {
        let tx = parse_transaction(&hex(vector[0].as_str().unwrap())).unwrap();
        let script = hex(vector[1].as_str().unwrap());
        let index = vector[2].as_u64().unwrap() as usize;
        let hash_type = vector[3].as_i64().unwrap() as u32;
        let mut digest = sighashlab::sighash::legacy(&tx, index, &script, hash_type).unwrap();
        digest.reverse();
        assert_eq!(
            ::hex::encode(digest),
            vector[4].as_str().unwrap(),
            "vector {i}"
        );
    }
}

#[test]
fn bip341_key_path_vectors() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/bip341.json")).unwrap();
    for case in vectors["keyPathSpending"].as_array().unwrap() {
        let tx = parse_transaction(&hex(case["given"]["rawUnsignedTx"].as_str().unwrap())).unwrap();
        let prevouts: Vec<_> = case["given"]["utxosSpent"]
            .as_array()
            .unwrap()
            .iter()
            .map(|output| sighashlab::TxOut {
                value: output["amountSats"].as_u64().unwrap(),
                script_pubkey: hex(output["scriptPubKey"].as_str().unwrap()),
            })
            .collect();
        for input in case["inputSpending"].as_array().unwrap() {
            let index = input["given"]["txinIndex"].as_u64().unwrap() as usize;
            let hash_type = input["given"]["hashType"].as_u64().unwrap() as u8;
            let digest =
                sighashlab::sighash::taproot_key_path(&tx, index, &prevouts, hash_type, None)
                    .unwrap();
            let details = sighashlab::sighash::explain_taproot_key_path(
                &tx, index, &prevouts, hash_type, None,
            )
            .unwrap();
            assert_eq!(
                &details.preimage.unwrap()[64..],
                hex(input["intermediary"]["sigMsg"].as_str().unwrap()),
                "input {index}"
            );
            assert_eq!(
                ::hex::encode(digest),
                input["intermediary"]["sigHash"].as_str().unwrap(),
                "input {index}"
            );
        }
    }
}
