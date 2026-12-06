use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sighashlab::{parse_transaction, parse_transaction_with_layout, sighash, TxOut, WireField};
use std::{fs, io::Read, path::Path, sync::Arc};
use tiny_http::{Header, Method, Response, Server};

#[derive(Deserialize)]
struct RequestBody {
    #[serde(default)]
    hex: String,
    template: Option<TemplateRequest>,
    digest: Option<DigestRequest>,
    verify: Option<Vec<PreviousOutput>>,
    block: Option<bool>,
    #[serde(default)]
    explain: bool,
}

#[derive(Serialize)]
struct ExplainedField<'a> {
    #[serde(flatten)]
    field: &'a WireField,
    committed: Option<bool>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DigestRequest {
    Legacy {
        index: usize,
        script: String,
        hash_type: u32,
    },
    Segwit {
        index: usize,
        script: String,
        value: String,
        hash_type: u32,
    },
    Taproot {
        index: usize,
        prevouts: Vec<PreviousOutput>,
        hash_type: u8,
        annex: Option<String>,
    },
}

#[derive(Deserialize)]
struct PreviousOutput {
    value: String,
    script: String,
}

#[derive(Deserialize)]
struct TemplateRequest {
    weight_limit: u32,
    candidates: Vec<TemplateCandidate>,
}

#[derive(Deserialize)]
struct TemplateCandidate {
    txid: String,
    parents: Vec<String>,
    fee: u64,
    weight: u32,
}

fn select_template(request: TemplateRequest) -> Result<Value, Box<dyn std::error::Error>> {
    use sighashlab::template::{build_template, Candidate};
    if request.candidates.len() > 256
        || request
            .candidates
            .iter()
            .any(|candidate| candidate.parents.len() > 64)
    {
        return Err(
            "the browser tool accepts at most 256 candidates and 64 parent IDs per candidate"
                .into(),
        );
    }
    let decode_id = |hex: String| -> Result<[u8; 32], Box<dyn std::error::Error>> {
        hex::decode(hex)?
            .try_into()
            .map_err(|_| "expected a 32-byte transaction ID".into())
    };
    let candidates = request
        .candidates
        .into_iter()
        .map(|candidate| {
            Ok(Candidate {
                txid: decode_id(candidate.txid)?,
                fee: candidate.fee,
                weight: candidate.weight,
                parents: candidate
                    .parents
                    .into_iter()
                    .map(decode_id)
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let result =
        build_template(&candidates, request.weight_limit).map_err(|error| format!("{error:?}"))?;
    Ok(
        json!({"transactions": result.transactions.into_iter().map(hex::encode).collect::<Vec<_>>(),
        "fee": result.fee.to_string(), "weight": result.weight}),
    )
}

fn decode_prevouts(outputs: Vec<PreviousOutput>) -> Result<Vec<TxOut>, Box<dyn std::error::Error>> {
    outputs
        .into_iter()
        .map(|output| {
            Ok(TxOut {
                value: output.value.trim().parse()?,
                script_pubkey: hex::decode(output.script.trim())?,
            })
        })
        .collect()
}

fn inspect(body: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let request: RequestBody = serde_json::from_str(body)?;
    if let Some(template) = request.template {
        return select_template(template);
    }
    let bytes = hex::decode(request.hex.trim())?;
    if request.block.unwrap_or(false) {
        let block = sighashlab::parse_block(&bytes)?;
        let display_hash = |mut bytes: [u8; 32]| {
            bytes.reverse();
            hex::encode(bytes)
        };
        return Ok(json!({
            "version": block.version, "previousBlock": display_hash(block.previous_block),
            "merkleRoot": display_hash(block.merkle_root), "time": block.time, "bits": block.bits,
            "nonce": block.nonce, "transactions": block.transactions.len()
        }));
    }
    let (tx, layout) = if request.explain {
        let (tx, layout) = parse_transaction_with_layout(&bytes)?;
        (tx, Some(layout))
    } else {
        (parse_transaction(&bytes)?, None)
    };
    let verified = request
        .verify
        .map(|outputs| -> Result<usize, Box<dyn std::error::Error>> {
            let outputs = decode_prevouts(outputs)?;
            for index in 0..tx.inputs.len() {
                sighashlab::script::verify_input(&tx, index, &outputs)?;
            }
            Ok(tx.inputs.len())
        })
        .transpose()?;
    let inputs: Vec<_> = tx
        .inputs
        .iter()
        .map(|input| {
            let mut txid = input.previous_txid;
            txid.reverse();
            json!({
                "txid": hex::encode(txid), "vout": input.previous_output_index,
                "script": hex::encode(&input.script_sig), "sequence": input.sequence,
                "witness": input.witness.iter().map(hex::encode).collect::<Vec<_>>()
            })
        })
        .collect();
    let outputs: Vec<_> = tx
        .outputs
        .iter()
        .map(|output| {
            json!({
                "value": output.value.to_string(), "script": hex::encode(&output.script_pubkey)
            })
        })
        .collect();

    let explanation = request
        .digest
        .map(
            |request| -> Result<sighash::SignatureHash, Box<dyn std::error::Error>> {
                let digest = match request {
                    DigestRequest::Legacy {
                        index,
                        script,
                        hash_type,
                    } => sighash::explain_legacy(
                        &tx,
                        index,
                        &hex::decode(script.trim())?,
                        hash_type,
                    )?,
                    DigestRequest::Segwit {
                        index,
                        script,
                        value,
                        hash_type,
                    } => sighash::explain_segwit_v0(
                        &tx,
                        index,
                        &hex::decode(script.trim())?,
                        value.trim().parse()?,
                        hash_type,
                    )?,
                    DigestRequest::Taproot {
                        index,
                        prevouts,
                        hash_type,
                        annex,
                    } => {
                        let prevouts = decode_prevouts(prevouts)?;
                        let annex = annex.map(|value| hex::decode(value.trim())).transpose()?;
                        sighash::explain_taproot_key_path(
                            &tx,
                            index,
                            &prevouts,
                            hash_type,
                            annex.as_deref(),
                        )?
                    }
                };
                Ok(digest)
            },
        )
        .transpose()?;

    let digest = explanation
        .as_ref()
        .map(|details| hex::encode(details.digest));
    let layout = layout.map(|layout| {
        let fields = layout
            .fields
            .iter()
            .map(|field| ExplainedField {
                field,
                committed: explanation
                    .as_ref()
                    .map(|details| details.commits_to(field)),
            })
            .collect::<Vec<_>>();
        json!({ "fields": fields, "truncated": layout.truncated })
    });
    let explanation = if request.explain {
        explanation.map(|details| {
            json!({
                "preimage": details.preimage.as_ref().map(hex::encode),
                "hashFunction": details.hash_function(),
            })
        })
    } else {
        None
    };

    Ok(json!({
        "version": tx.version, "lockTime": tx.lock_time, "hasWitness": tx.has_witness,
        "size": bytes.len(), "inputs": inputs, "outputs": outputs, "digest": digest, "verified": verified, "layout": layout, "explanation": explanation
    }))
}

pub fn serve() -> Result<(), Box<dyn std::error::Error>> {
    WorkbenchServer::bind(Path::new("web/dist"), "127.0.0.1:4173").map(WorkbenchServer::run)
}

struct WorkbenchServer<'a> {
    listener: Arc<Server>,
    root: &'a Path,
}

impl<'a> WorkbenchServer<'a> {
    fn bind(root: &'a Path, address: &str) -> Result<Self, Box<dyn std::error::Error>> {
        if !root.join("index.html").is_file() {
            return Err("build the visualiser first with npm --prefix web run build".into());
        }
        let listener = Server::http(address).map_err(|error| error.to_string())?;
        println!("SighashLab is running at http://{}", listener.server_addr());
        Ok(Self {
            listener: Arc::new(listener),
            root,
        })
    }

    fn run(self) {
        for request in self.listener.incoming_requests() {
            respond(request, self.root);
        }
    }
}

fn respond(mut request: tiny_http::Request, root: &Path) {
    let header_value = |name: &str| {
        request
            .headers()
            .iter()
            .find(|header| header.field.as_str().as_str().eq_ignore_ascii_case(name))
            .map(|header| header.value.as_str())
    };
    let local_host =
        |host: &str| host.eq_ignore_ascii_case("localhost:4173") || host == "127.0.0.1:4173";
    let local_origin = |origin: &str| origin.strip_prefix("http://").is_some_and(local_host);
    let host_valid = header_value("host").is_some_and(local_host);
    let is_api = request.url() == "/api/inspect";
    let origin_valid = header_value("origin").is_none_or(local_origin)
        && header_value("sec-fetch-site").is_none_or(|site| matches!(site, "same-origin" | "none"));
    let json_content = header_value("content-type").is_some_and(|value| {
        value
            .split(';')
            .next()
            .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
    });
    let (status, mime, content) = match (request.method(), request.url()) {
        _ if !host_valid => (403, "text/plain; charset=utf-8", b"Invalid host".to_vec()),
        (&Method::Post, "/api/inspect") if !origin_valid => (
            403,
            "application/json",
            br#"{"error":"cross-origin requests are disabled"}"#.to_vec(),
        ),
        (&Method::Post, "/api/inspect") if !json_content => (
            415,
            "application/json",
            br#"{"error":"expected application/json"}"#.to_vec(),
        ),
        (&Method::Post, "/api/inspect") => {
            const BODY_LIMIT: u64 = 12_000_000;
            let mut body = String::new();
            let result = request
                .as_reader()
                .take(BODY_LIMIT + 1)
                .read_to_string(&mut body);
            match result {
                Ok(size) if size as u64 > BODY_LIMIT => (
                    413,
                    "application/json",
                    br#"{"error":"request too large"}"#.to_vec(),
                ),
                Ok(_) => match inspect(&body) {
                    Ok(value) => (200, "application/json", value.to_string().into_bytes()),
                    Err(error) => (
                        400,
                        "application/json",
                        json!({"error": error.to_string()}).to_string().into_bytes(),
                    ),
                },
                Err(_) => (
                    400,
                    "application/json",
                    br#"{"error":"invalid request body"}"#.to_vec(),
                ),
            }
        }
        (&Method::Get | &Method::Head, url) => {
            let asset = url.strip_prefix("/assets/").filter(|name| {
                name.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            });
            let file = match asset {
                Some(name) if name.ends_with(".js") => {
                    Some((root.join("assets").join(name), "text/javascript"))
                }
                Some(name) if name.ends_with(".css") => {
                    Some((root.join("assets").join(name), "text/css"))
                }
                _ if url == "/favicon.svg" => Some((root.join("favicon.svg"), "image/svg+xml")),
                _ if url == "/apple-touch-icon.png" => {
                    Some((root.join("apple-touch-icon.png"), "image/png"))
                }
                _ if matches!(url, "/icon-192.png" | "/icon-512.png" | "/og-image.png") => {
                    Some((root.join(&url[1..]), "image/png"))
                }
                _ if url == "/manifest.webmanifest" => Some((
                    root.join("manifest.webmanifest"),
                    "application/manifest+json",
                )),
                _ if matches!(
                    url,
                    "/llms.txt" | "/llms-full.txt" | "/llms.md" | "/robots.txt"
                ) =>
                {
                    Some((root.join(&url[1..]), "text/plain; charset=utf-8"))
                }
                _ if url == "/" => Some((root.join("index.html"), "text/html; charset=utf-8")),
                _ => None,
            };
            match file.and_then(|(path, mime)| fs::read(path).ok().map(|bytes| (mime, bytes))) {
                Some((mime, bytes)) => (200, mime, bytes),
                None => (404, "text/plain", b"Not found".to_vec()),
            }
        }
        _ => (405, "text/plain", b"Method not allowed".to_vec()),
    };
    let mut response = Response::from_data(content).with_status_code(status);
    for (name, value) in [
            ("Content-Type", mime),
            ("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; manifest-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'self'"),
            ("X-Content-Type-Options", "nosniff"),
            ("X-Frame-Options", "DENY"),
            ("Referrer-Policy", "no-referrer"),
            ("Cross-Origin-Resource-Policy", "same-origin"),
            ("Permissions-Policy", "camera=(), microphone=(), geolocation=()"),
            ("Cache-Control", if is_api { "no-store" } else { "no-cache" }),
        ] {
            response.add_header(Header::from_bytes(name, value).expect("valid response header"));
        }
    let _ = request.respond(response);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn local_http_routes_and_security_policy() {
        let cases: &[(&str, &str, &str, &[u8], u16)] = &[
            ("GET", "/favicon.svg", "", b"", 200),
            ("GET", "/apple-touch-icon.png", "", b"", 200),
            ("GET", "/", "", b"", 404),
            ("HEAD", "/manifest.webmanifest", "", b"", 200),
            ("GET", "/llms.txt", "", b"", 200),
            ("GET", "/icon-192.png", "", b"", 200),
            ("GET", "/assets/missing.js", "", b"", 404),
            ("GET", "/assets/missing.css", "", b"", 404),
            ("GET", "/assets/../Cargo.toml", "", b"", 404),
            ("OPTIONS", "/api/inspect", "", b"", 405),
            (
                "POST",
                "/api/inspect",
                "Origin: https://outside.example\r\n",
                b"{}",
                403,
            ),
            (
                "POST",
                "/api/inspect",
                "Sec-Fetch-Site: same-origin\r\nContent-Type: application/json\r\n",
                b"{}",
                400,
            ),
            (
                "POST",
                "/api/inspect",
                "Content-Type: text/plain\r\n",
                b"{}",
                415,
            ),
            (
                "POST",
                "/api/inspect",
                "Content-Type: application/json\r\n",
                b"not JSON",
                400,
            ),
            (
                "POST",
                "/api/inspect",
                "Content-Type: application/json\r\n",
                b"\xff",
                400,
            ),
            (
                "POST",
                "/api/inspect",
                "Content-Type: application/json\r\n",
                br#"{"block":true,"hex":""}"#,
                400,
            ),
            (
                "POST",
                "/api/inspect",
                "Content-Type: application/json\r\n",
                br#"{"template":{"weight_limit":800,"candidates":[]}}"#,
                200,
            ),
        ];
        let missing_build = WorkbenchServer::bind(Path::new("web/public"), "127.0.0.1:0");
        assert!(
            matches!(missing_build, Err(error) if error.to_string().contains("build the visualiser first"))
        );
        let server = WorkbenchServer::bind(Path::new("web"), "127.0.0.1:0").unwrap();
        let address = server.listener.server_addr().to_ip().unwrap();
        let address_in_use = address.to_string();
        assert!(WorkbenchServer::bind(Path::new("web"), &address_in_use).is_err());
        let listener = Arc::clone(&server.listener);
        let worker = thread::spawn(move || {
            WorkbenchServer {
                root: Path::new("web/public"),
                ..server
            }
            .run()
        });
        let issue = |method: &str, path: &str, host: &str, headers: &str, body: &[u8]| {
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .unwrap();
            write!(stream, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{headers}Content-Length: {}\r\n\r\n", body.len()).unwrap();
            stream.write_all(body).unwrap();
            let mut response = Vec::new();
            stream
                .read_to_end(&mut response)
                .expect("read the complete HTTP response");
            String::from_utf8_lossy(&response).into_owned()
        };
        for &(method, path, headers, body, status) in cases {
            let response = issue(method, path, "127.0.0.1:4173", headers, body);
            assert!(
                response.starts_with(&format!("HTTP/1.1 {status} ")),
                "{method} {path}: {response}"
            );
            assert!(response.contains("X-Content-Type-Options: nosniff"));
        }
        let response = issue("GET", "/", "outside.example", "", b"");
        assert!(response.starts_with("HTTP/1.1 403 "));
        let response = issue(
            "POST",
            "/api/inspect",
            "localhost:4173",
            "Content-Type: application/json\r\n",
            &vec![b' '; 12_000_001],
        );
        listener.unblock();
        worker.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 413 "));
    }

    #[test]
    fn api_routes_process_valid_signature_and_digest_requests() {
        let fixture: Vec<Value> =
            serde_json::from_str(include_str!("../tests/fixtures/regtest-spends.json")).unwrap();
        assert_eq!(fixture.len(), 3);
        for (index, request) in fixture.into_iter().enumerate() {
            let parsed = inspect(&request.to_string()).unwrap();
            assert_eq!(parsed["verified"], 1);
            let tx_hex = request["hex"].as_str().unwrap();
            let spent = &request["verify"][0];
            let prev_script = spent["script"].as_str().unwrap();
            let digests = [
                json!({"kind":"legacy","index":0,"hash_type":1,"script":prev_script}),
                json!({"kind":"segwit","index":0,"hash_type":1,
                    "script":format!("76a914{}88ac", &prev_script[4..]),"value":spent["value"]}),
                json!({"kind":"taproot","index":0,"hash_type":0,"prevouts":[spent],"annex":"50"}),
            ];
            let digest = &digests[index];
            let result =
                inspect(&json!({"hex":tx_hex,"digest":digest,"explain":true}).to_string()).unwrap();
            assert_eq!(result["digest"].as_str().unwrap().len(), 64);
            assert!(result["explanation"]["preimage"].is_string());
            assert_eq!(result["layout"]["fields"][0]["committed"], true);
        }
    }

    #[test]
    fn api_reports_invalid_signature_and_digest_requests() {
        let tx = "01000000011111111111111111111111111111111111111111111111111111111111111111020000000151ffffffff0150c3000000000000015100000000";
        let previous = json!({"value":"75000","script":"51"});
        let cases = [
            (json!({"verify":[]}), "expected one spent output per input"),
            (
                json!({"digest":{"kind":"legacy","index":1,"script":"51","hash_type":1}}),
                "input index out of range",
            ),
            (
                json!({"digest":{"kind":"segwit","index":1,"script":"51","value":"75000","hash_type":1}}),
                "input index out of range",
            ),
            (
                json!({"digest":{"kind":"taproot","index":0,"prevouts":[previous],"hash_type":0,"annex":"51"}}),
                "invalid annex prefix",
            ),
        ];
        for (mut request, expected) in cases {
            request["hex"] = json!(tx);
            assert_eq!(
                inspect(&request.to_string()).unwrap_err().to_string(),
                expected
            );
        }
    }

    #[test]
    fn api_rejects_malformed_hex_and_spent_output_data() {
        let tx = "01000000011111111111111111111111111111111111111111111111111111111111111111020000000151ffffffff0150c3000000000000015100000000";
        assert!(inspect(r#"{"hex":"gg"}"#).is_err());
        assert!(inspect(r#"{"hex":"00","explain":true}"#).is_err());
        let cases = [
            (
                json!({"verify":[{"value":"x","script":"51"}]}),
                "invalid digit",
            ),
            (
                json!({"verify":[{"value":"1","script":"gg"}]}),
                "Invalid character",
            ),
            (
                json!({"digest":{"kind":"legacy","index":0,"script":"gg","hash_type":1}}),
                "Invalid character",
            ),
            (
                json!({"digest":{"kind":"segwit","index":0,"script":"gg","value":"1","hash_type":1}}),
                "Invalid character",
            ),
            (
                json!({"digest":{"kind":"segwit","index":0,"script":"51","value":"x","hash_type":1}}),
                "invalid digit",
            ),
            (
                json!({"digest":{"kind":"taproot","index":0,"prevouts":[{"value":"x","script":"51"}],"hash_type":0}}),
                "invalid digit",
            ),
            (
                json!({"digest":{"kind":"taproot","index":0,"prevouts":[{"value":"1","script":"51"}],"hash_type":0,"annex":"gg"}}),
                "Invalid character",
            ),
        ];
        for (mut request, expected) in cases {
            request["hex"] = json!(tx);
            assert!(inspect(&request.to_string())
                .unwrap_err()
                .to_string()
                .contains(expected));
        }
    }

    #[test]
    fn api_decodes_a_block_header_and_checks_template_candidates() {
        let header = concat!(
            "01000000",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a",
            "29ab5f49ffff001d1dac2b7c00",
        );
        let block = inspect(&json!({"block":true,"hex":header}).to_string()).unwrap();
        assert_eq!(block["previousBlock"], "00".repeat(32));
        assert_eq!(
            block["merkleRoot"],
            "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b"
        );
        assert_eq!(block["time"], 1_231_006_505);
        assert_eq!(block["transactions"], 0);

        let parent_id = "11".repeat(32);
        let child_id = "22".repeat(32);
        let parent = json!({"txid":parent_id,"fee":200,"weight":400,"parents":[]});
        let child = json!({"txid":child_id,"fee":2000,"weight":400,"parents":[parent_id]});
        let build = |candidates: Vec<Value>| {
            inspect(&json!({"template":{"weight_limit":800,"candidates":candidates}}).to_string())
        };
        let package = build(vec![child.clone(), parent.clone()]).unwrap();
        assert_eq!(package["transactions"], json!([parent_id, child_id]));
        assert_eq!(package["fee"], "2200");
        assert_eq!(package["weight"], 800);

        for candidates in [
            vec![parent; 257],
            vec![json!({"txid":child_id,"fee":1,"weight":1,"parents":vec![parent_id;65]})],
        ] {
            assert!(build(candidates)
                .unwrap_err()
                .to_string()
                .contains("at most 256"));
        }
        let mut invalid = child;
        invalid["txid"] = json!("11");
        assert_eq!(
            build(vec![invalid]).unwrap_err().to_string(),
            "expected a 32-byte transaction ID"
        );
        let invalid_parent = json!({"txid":child_id,"fee":1,"weight":1,"parents":["gg"]});
        assert!(build(vec![invalid_parent])
            .unwrap_err()
            .to_string()
            .contains("Invalid character"));
        let zero_weight = json!({"txid":child_id,"fee":1,"weight":0,"parents":[]});
        assert!(build(vec![zero_weight])
            .unwrap_err()
            .to_string()
            .contains("ZeroWeight"));
    }
}
