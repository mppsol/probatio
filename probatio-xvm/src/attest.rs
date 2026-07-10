use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::claim::Claim;
use crate::evm::{reconstruct_evm_leg, EvmPaySpec};
use crate::reconcile::reconcile;
use crate::svm::{reconstruct_svm_leg, SvmTransferSpec};
use crate::verdict::{XvmReceipt, XvmVerdict};

const RECEIPT_DOMAIN: &[u8] = b"probatio-xvm-receipt/v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestRequest {
    pub evm: EvmPaySpec,
    pub svm: SvmTransferSpec,
    pub claim: Claim,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedReceipt {
    /// Binding fields are attested by signature; `receipt.reasons` remains advisory text and is not signed.
    pub receipt: XvmReceipt,
    pub attestor_pubkey: String,
    pub signature: String,
}

pub fn attest(req: &AttestRequest, signing_key: &SigningKey) -> Result<SignedReceipt, String> {
    let evm = reconstruct_evm_leg(&req.evm)?;
    let svm = reconstruct_svm_leg(&req.svm)?;
    let receipt = reconcile(&evm.leg, &svm.leg, &req.claim);
    let payload = receipt_payload(&receipt);
    let signature = signing_key.sign(&payload);
    let verifying_key = signing_key.verifying_key();

    Ok(SignedReceipt {
        receipt,
        attestor_pubkey: hex_encode(&verifying_key.to_bytes()),
        signature: hex_encode(&signature.to_bytes()),
    })
}

/// Checks only that the embedded pubkey and signature are self-consistent for the embedded receipt payload.
/// This does NOT establish attestor trust, because the signer identity is taken from the receipt itself.
pub fn signature_is_self_consistent(signed: &SignedReceipt) -> bool {
    let payload = receipt_payload(&signed.receipt);
    let verifying_key = match parse_verifying_key(&signed.attestor_pubkey) {
        Ok(key) => key,
        Err(_) => return false,
    };
    let signature = match parse_signature(&signed.signature) {
        Ok(signature) => signature,
        Err(_) => return false,
    };

    verifying_key.verify_strict(&payload, &signature).is_ok()
}

/// Verifies a signed receipt against a caller-pinned attestor public key.
/// This is the trust-establishing verification path for consumers.
pub fn verify_as(signed: &SignedReceipt, expected_attestor_pubkey_hex: &str) -> bool {
    if signed.attestor_pubkey != expected_attestor_pubkey_hex {
        return false;
    }
    signature_is_self_consistent(signed)
}

fn receipt_payload(receipt: &XvmReceipt) -> Vec<u8> {
    let mut payload = Vec::new();
    put_bytes(&mut payload, RECEIPT_DOMAIN);
    payload.push(verdict_byte(receipt.verdict));
    put_bytes(&mut payload, receipt.evm_reexec_digest.as_bytes());
    put_bytes(&mut payload, receipt.svm_reexec_digest.as_bytes());
    put_bytes(&mut payload, receipt.claim_hash.as_bytes());
    put_bytes(&mut payload, receipt.settlement_id.as_bytes());
    payload
}

fn verdict_byte(verdict: XvmVerdict) -> u8 {
    match verdict {
        XvmVerdict::Matched => 0,
        XvmVerdict::HalfOpen => 1,
        XvmVerdict::Mismatch => 2,
        XvmVerdict::Unverifiable => 3,
    }
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}

fn parse_verifying_key(hex: &str) -> Result<VerifyingKey, String> {
    let bytes = decode_hex(hex)?;
    let len = bytes.len();
    let key_bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| format!("attestor_pubkey must be 32 bytes, got {len}"))?;
    VerifyingKey::from_bytes(&key_bytes).map_err(|e| format!("invalid attestor_pubkey: {e}"))
}

fn parse_signature(hex: &str) -> Result<Signature, String> {
    let bytes = decode_hex(hex)?;
    let len = bytes.len();
    let sig_bytes: [u8; 64] = bytes
        .try_into()
        .map_err(|_| format!("signature must be 64 bytes, got {len}"))?;
    Ok(Signature::from_bytes(&sig_bytes))
}

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub(crate) fn decode_hex(value: &str) -> Result<Vec<u8>, String> {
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
