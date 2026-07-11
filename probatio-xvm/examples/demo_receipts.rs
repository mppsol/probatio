//! Emit REAL signed cross-VM settlement receipts for the demo page.
//!
//! Every receipt below is produced by the actual pipeline — the EVM pay-leg is
//! re-executed in revm, the SVM goods-leg in LiteSVM — then signed with a fixed
//! dev attestor key. `cargo run -p probatio-xvm --example demo_receipts > demo/receipts.json`.
//!
//! This is demo/tooling: the fixed key is NOT production key management.

use ed25519_dalek::SigningKey;
use probatio_xvm::{
    attest, signature_is_self_consistent, verify_as, AttestRequest, Claim, EvmPaySpec, GoodClaim,
    Mandate, MemoMode, SettlementBindingMode, SvmTransferSpec, XvmReceipt,
};
use serde_json::json;
use solana_address::Address;

const EVM_PAYER: &str = "0x1000000000000000000000000000000000000001";
const EVM_SETTLEMENT: &str = "0x2000000000000000000000000000000000000002";
const EVM_ASSET: &str = "ETH";

fn addr(seed: u8) -> Address {
    Address::new_from_array([seed; 32])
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

fn evm(amount: u64, id: &str, mode: SettlementBindingMode) -> EvmPaySpec {
    EvmPaySpec {
        payer: EVM_PAYER.to_string(),
        settlement_contract: EVM_SETTLEMENT.to_string(),
        asset: EVM_ASSET.to_string(),
        amount,
        payer_start_balance_wei: 1_000,
        settlement_start_balance_wei: 0,
        recovered_settlement_id: Some(id.to_string()),
        settlement_binding_mode: mode,
    }
}

fn svm(mint: Address, amount: u64, recipient: Address, id: &str, memo: MemoMode) -> SvmTransferSpec {
    SvmTransferSpec {
        source_owner_seed: [0x11; 32],
        recipient_owner: recipient,
        mint,
        amount,
        decimals: 0,
        source_start_amount: 1_000,
        recipient_start_amount: 0,
        recovered_settlement_id: Some(id.to_string()),
        memo_mode: memo,
    }
}

fn main() {
    let key = SigningKey::from_bytes(&[7u8; 32]);
    let attestor_pubkey = {
        // hex-encode the verifying key so the page can display the pinned attestor.
        let vk = key.verifying_key();
        vk.to_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>()
    };

    let mint = addr(0xA1);
    let recipient = addr(0xB2);
    let wrong_mint = addr(0xC3);
    let sid = "settlement-1";

    // (id, title, headline, broker_claim, AttestRequest)
    let scenarios = vec![
        (
            "matched",
            "Legitimate atomic settlement",
            "Pay-leg and good-leg agree — one deal.",
            evm(25, sid, SettlementBindingMode::Slot0),
            svm(mint, 25, recipient, sid, MemoMode::SettlementOnly),
            claim(sid, mint, 25, recipient),
        ),
        (
            "non_delivery",
            "Payment made, good withheld",
            "Broker took the payment; Solana good never delivered.",
            evm(25, sid, SettlementBindingMode::Slot0),
            svm(mint, 0, recipient, sid, MemoMode::SettlementOnly),
            claim(sid, mint, 25, recipient),
        ),
        (
            "empty_pay",
            "Good delivered, payment absent",
            "Good moved on Solana; the EVM payment never settled.",
            evm(0, sid, SettlementBindingMode::Slot0),
            svm(mint, 25, recipient, sid, MemoMode::SettlementOnly),
            claim(sid, mint, 25, recipient),
        ),
        (
            "substitution",
            "Wrong good substituted",
            "A different token was delivered than the claim names.",
            evm(25, sid, SettlementBindingMode::Slot0),
            svm(wrong_mint, 25, recipient, sid, MemoMode::SettlementOnly),
            claim(sid, mint, 25, recipient),
        ),
        (
            "amount_tamper",
            "Payment amount tampered",
            "The EVM leg paid less than the claim states.",
            evm(24, sid, SettlementBindingMode::Slot0),
            svm(mint, 25, recipient, sid, MemoMode::SettlementOnly),
            claim(sid, mint, 25, recipient),
        ),
    ];

    let mut out = Vec::new();
    for (id, title, headline, evm_spec, svm_spec, cl) in scenarios {
        let req = AttestRequest { evm: evm_spec, svm: svm_spec, claim: cl.clone() };
        let signed = attest(&req, &key).expect("attest");
        let ok = verify_as(&signed, &attestor_pubkey);
        out.push(json!({
            "id": id,
            "title": title,
            "headline": headline,
            "broker_claim": "atomic ✅",
            "claim": cl,
            "receipt": signed.receipt,
            "attestor_pubkey": signed.attestor_pubkey,
            "signature": signed.signature,
            "verify_as": ok,
        }));
    }

    // Tamper beat: a valid MATCHED receipt with one digest corrupted → verify fails.
    {
        let req = AttestRequest {
            evm: evm(25, sid, SettlementBindingMode::Slot0),
            svm: svm(mint, 25, recipient, sid, MemoMode::SettlementOnly),
            claim: claim(sid, mint, 25, recipient),
        };
        let signed = attest(&req, &key).expect("attest");
        let mut tampered: XvmReceipt = signed.receipt.clone();
        tampered.evm_reexec_digest.push_str("00"); // flip the attested EVM digest
        let mut forged = signed.clone();
        forged.receipt = tampered;
        out.push(json!({
            "id": "tamper",
            "title": "Tampered receipt is rejected",
            "headline": "Change one attested field and the signature no longer verifies.",
            "broker_claim": "MATCHED (edited)",
            "claim": serde_json::Value::Null,
            "receipt": forged.receipt,
            "attestor_pubkey": forged.attestor_pubkey,
            "signature": forged.signature,
            "verify_as": verify_as(&forged, &attestor_pubkey),
            "self_consistent": signature_is_self_consistent(&forged),
        }));
    }

    let doc = json!({
        "attestor_pubkey": attestor_pubkey,
        "scenarios": out,
    });
    println!("{}", serde_json::to_string_pretty(&doc).expect("json"));
}
