mod web;

use std::{env, process};

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let hex = args
        .next()
        .ok_or("usage: sighashlab <transaction-hex> | --serve | --version")?;
    if args.next().is_some() {
        return Err("usage: sighashlab <transaction-hex> | --serve | --version".into());
    }
    if hex == "--version" {
        println!("sighashlab {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if hex == "--serve" {
        return web::serve();
    }
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return Err("transaction must be an even-length ASCII hex string".into());
    }
    let bytes = hex
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |byte: u8| match byte {
                b'0'..=b'9' => Some(byte - b'0'),
                b'a'..=b'f' => Some(byte - b'a' + 10),
                b'A'..=b'F' => Some(byte - b'A' + 10),
                _ => None,
            };
            digit(pair[0])
                .zip(digit(pair[1]))
                .map(|(hi, lo)| hi * 16 + lo)
                .ok_or("invalid hex digit")
        })
        .collect::<Result<Vec<_>, _>>()?;
    println!("{:#?}", sighashlab::parse_transaction(&bytes)?);
    Ok(())
}
