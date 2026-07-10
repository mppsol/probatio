use ed25519_dalek::SigningKey;
use probatio_xvm::{
    attest, verify, AttestRequest, Claim, EvmPaySpec, GoodClaim, Mandate, MemoMode, SettlementBindingMode,
    SvmTransferSpec, XvmVerdict,
};
use solana_address::Address;

const EVM_PAYER: &str = "0x1000000000000000000000000000000000000001";
const EVM_SETTLEMENT: &str = "0x2000000000000000000000000000000000000002";
const EVM_ASSET: &str = "ETH";

fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn claim(settlement_id: &str, mint: Address, amount: u64, recipient: Address) -> Claim {
    Claim {
        payer: EVM_PAYER.to_string(),
        asset: EVM_ASSET.to_string(),
        amount,
        good: GoodClaim {
            spl_mint: mint.to_string(),
            amount,
            recipient: recipient.to_string(),
        },
        settlement_id: settlement_id.to_string(),
        mandate: Mandate { atomic: true },
    }
}

fn matched_request(settlement_id: &str, mint: Address, amount: u64, recipient: Address) -> AttestRequest {
    AttestRequest {
        evm: EvmPaySpec {
            payer: EVM_PAYER.to_string(),
            settlement_contract: EVM_SETTLEMENT.to_string(),
            asset: EVM_ASSET.to_string(),
            amount,
            payer_start_balance_wei: 1_000,
            settlement_start_balance_wei: 0,
            recovered_settlement_id: Some(settlement_id.to_string()),
            settlement_binding_mode: SettlementBindingMode::Slot0,
        },
        svm: SvmTransferSpec {
            source_owner_seed: [0x11; 32],
            recipient_owner: recipient,
            mint,
            amount,
            decimals: 0,
            source_start_amount: 1_000,
            recipient_start_amount: 0,
            recovered_settlement_id: Some(settlement_id.to_string()),
            memo_mode: MemoMode::SettlementOnly,
        },
        claim: claim(settlement_id, mint, amount, recipient),
    }
}

#[test]
fn matched_receipt_verifies() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let request = matched_request("settlement-1", mint, 25, recipient);
    let signed = attest(&request, &signing_key(7)).expect("attest matched tuple");

    assert_eq!(signed.receipt.verdict, XvmVerdict::Matched);
    assert!(verify(&signed));
}

#[test]
fn tampering_any_signed_field_breaks_verification() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let request = matched_request("settlement-1", mint, 25, recipient);
    let signed = attest(&request, &signing_key(7)).expect("attest matched tuple");

    let mut tampered_verdict = signed.clone();
    tampered_verdict.receipt.verdict = XvmVerdict::Mismatch;
    assert!(!verify(&tampered_verdict));

    let mut tampered_evm_digest = signed.clone();
    tampered_evm_digest.receipt.evm_reexec_digest.push('0');
    assert!(!verify(&tampered_evm_digest));

    let mut tampered_svm_digest = signed.clone();
    tampered_svm_digest.receipt.svm_reexec_digest.push('0');
    assert!(!verify(&tampered_svm_digest));

    let mut tampered_claim_hash = signed.clone();
    tampered_claim_hash.receipt.claim_hash.push('0');
    assert!(!verify(&tampered_claim_hash));

    let mut tampered_settlement_id = signed.clone();
    tampered_settlement_id.receipt.settlement_id.push('0');
    assert!(!verify(&tampered_settlement_id));
}

#[test]
fn wrong_attestor_pubkey_fails_verification() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let request = matched_request("settlement-1", mint, 25, recipient);
    let mut signed = attest(&request, &signing_key(7)).expect("attest matched tuple");
    signed.attestor_pubkey = hex_encode(&signing_key(8).verifying_key().to_bytes());

    assert!(!verify(&signed));
}

#[test]
fn cheat_tuple_signs_half_open_and_still_verifies() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let mut request = matched_request("settlement-1", mint, 25, recipient);
    request.svm.amount = 0;
    request.svm.recovered_settlement_id = Some("settlement-1".to_string());
    request.svm.memo_mode = MemoMode::SettlementOnly;
    let signed = attest(&request, &signing_key(7)).expect("attest cheat tuple");

    assert_eq!(signed.receipt.verdict, XvmVerdict::HalfOpen);
    assert!(verify(&signed));
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}
