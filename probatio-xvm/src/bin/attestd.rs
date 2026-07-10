use std::env;
use std::fs;

use ed25519_dalek::SigningKey;
use tiny_http::{Header, Method, Response, Server, StatusCode};

use probatio_xvm::{attest, AttestRequest};

fn main() -> Result<(), String> {
    let bind = env::var("ATTESTD_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let signing_key = load_signing_key()?;
    let server = Server::http(&bind).map_err(|e| format!("bind {bind} failed: {e}"))?;

    eprintln!("attestd listening on {bind}");
    for mut request in server.incoming_requests() {
        if request.method() != &Method::Post || request.url() != "/attest" {
            let response = Response::from_string("not found").with_status_code(StatusCode(404));
            let _ = request.respond(response);
            continue;
        }

        let mut body = String::new();
        let read_ok = std::io::Read::read_to_string(&mut request.as_reader(), &mut body).is_ok();
        let response = if !read_ok {
            Response::from_string("failed to read request body").with_status_code(StatusCode(400))
        } else {
            match serde_json::from_str::<AttestRequest>(&body) {
                Ok(attest_request) => match attest(&attest_request, &signing_key) {
                    Ok(signed) => json_response(StatusCode(200), &signed),
                    Err(err) => Response::from_string(err).with_status_code(StatusCode(400)),
                },
                Err(err) => Response::from_string(format!("bad json: {err}")).with_status_code(StatusCode(400)),
            }
        };
        let _ = request.respond(response);
    }

    Ok(())
}

fn json_response<T: serde::Serialize>(status: StatusCode, value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).expect("serialize json response");
    let mut response = Response::from_data(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes(b"Content-Type".as_slice(), b"application/json".as_slice()) {
        response = response.with_header(header);
    }
    response
}

fn load_signing_key() -> Result<SigningKey, String> {
    if let Ok(hex) = env::var("ATTESTD_SIGNING_KEY_HEX") {
        return signing_key_from_hex(&hex);
    }
    if let Ok(path) = env::var("ATTESTD_SIGNING_KEY_FILE") {
        let contents = fs::read_to_string(&path)
            .map_err(|e| format!("read ATTESTD_SIGNING_KEY_FILE {path} failed: {e}"))?;
        return signing_key_from_hex(contents.trim());
    }
    Err(
        "missing signing key: set ATTESTD_SIGNING_KEY_HEX or ATTESTD_SIGNING_KEY_FILE (dev only; not production key management)"
            .to_string(),
    )
}

fn signing_key_from_hex(hex: &str) -> Result<SigningKey, String> {
    let bytes = decode_hex(hex)?;
    let len = bytes.len();
    let key_bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| format!("signing key must be 32 bytes, got {len}"))?;
    Ok(SigningKey::from_bytes(&key_bytes))
}

fn decode_hex(value: &str) -> Result<Vec<u8>, String> {
    let value = value.strip_prefix("0x").unwrap_or(value);
    if value.len() % 2 != 0 {
        return Err(format!("hex string had odd length: {value}"));
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for i in (0..value.len()).step_by(2) {
        let pair = &value[i..i + 2];
        let byte = u8::from_str_radix(pair, 16).map_err(|e| format!("invalid hex byte {pair}: {e}"))?;
        bytes.push(byte);
    }
    Ok(bytes)
}
