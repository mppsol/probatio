use probatio_xvm::{
    reconcile, reconstruct_svm_leg, Claim, GoodClaim, Mandate, MemoMode, ReconstructedLeg, SvmTransferSpec,
    Vm, XvmVerdict,
};
use solana_address::Address;

fn claim(settlement_id: &str, mint: Address, amount: u64, recipient: Address) -> Claim {
    Claim {
        payer: "tempo-payer".to_string(),
        asset: "USDC".to_string(),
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

fn evm_leg(executed: bool, amount: u64, settlement_id: Option<&str>) -> ReconstructedLeg {
    ReconstructedLeg::synthetic_evm_pay(executed, "tempo-payer", "USDC", amount, settlement_id, "pay-leg")
}

fn real_svm_leg(
    mint: Address,
    amount: u64,
    recipient: Address,
    settlement_id: Option<&str>,
    memo_mode: MemoMode,
) -> probatio_xvm::SvmReconstruction {
    reconstruct_svm_leg(&SvmTransferSpec {
        source_owner_seed: [0x11; 32],
        recipient_owner: recipient,
        mint,
        amount,
        decimals: 0,
        source_start_amount: 1_000,
        recipient_start_amount: 0,
        recovered_settlement_id: settlement_id.map(|s| s.to_string()),
        memo_mode,
    })
    .expect("real svm reconstruction")
}

#[test]
fn five_case_matrix_and_binding_rules_hold() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let base_claim = claim("settlement-1", mint, 25, recipient);

    let normal_svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    assert_eq!(normal_svm.backend, "svm");
    let normal = reconcile(&evm_leg(true, 25, Some("settlement-1")), &normal_svm.leg, &base_claim);
    assert_eq!(normal.verdict, XvmVerdict::Matched);

    let non_delivery_svm = real_svm_leg(mint, 0, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let non_delivery = reconcile(
        &evm_leg(true, 25, Some("settlement-1")),
        &non_delivery_svm.leg,
        &base_claim,
    );
    assert_eq!(non_delivery.verdict, XvmVerdict::HalfOpen);

    let delivered_svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let empty_pay = reconcile(
        &evm_leg(false, 25, Some("settlement-1")),
        &delivered_svm.leg,
        &base_claim,
    );
    assert_eq!(empty_pay.verdict, XvmVerdict::HalfOpen);

    let wrong_mint = Address::new_unique();
    let substitution_svm = real_svm_leg(
        wrong_mint,
        25,
        recipient,
        Some("settlement-1"),
        MemoMode::SettlementOnly,
    );
    let substitution = reconcile(
        &evm_leg(true, 25, Some("settlement-1")),
        &substitution_svm.leg,
        &base_claim,
    );
    assert_eq!(substitution.verdict, XvmVerdict::Mismatch);

    let amount_tamper = reconcile(
        &evm_leg(true, 24, Some("settlement-1")),
        &delivered_svm.leg,
        &base_claim,
    );
    assert_eq!(amount_tamper.verdict, XvmVerdict::Mismatch);

    let different_ids_svm =
        real_svm_leg(mint, 25, recipient, Some("settlement-2"), MemoMode::SettlementOnly);
    let different_ids = reconcile(
        &evm_leg(true, 25, Some("settlement-1")),
        &different_ids_svm.leg,
        &base_claim,
    );
    assert_eq!(different_ids.verdict, XvmVerdict::Mismatch);

    let unbound_svm = real_svm_leg(mint, 25, recipient, None, MemoMode::None);
    let unbound = reconcile(&evm_leg(true, 25, Some("settlement-1")), &unbound_svm.leg, &base_claim);
    assert_eq!(unbound.verdict, XvmVerdict::Mismatch);

    let wrong_claim = claim("claim-says-other", mint, 25, recipient);
    let wrong_claim_binding = reconcile(
        &evm_leg(true, 25, Some("settlement-1")),
        &normal_svm.leg,
        &wrong_claim,
    );
    assert_eq!(wrong_claim_binding.verdict, XvmVerdict::Mismatch);
}

#[test]
fn memo_absence_caps_spoofed_binding_at_mismatch() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let claim = claim("x", mint, 25, recipient);

    let spoofed_spec_leg = real_svm_leg(mint, 25, recipient, Some("x"), MemoMode::None);
    assert_eq!(spoofed_spec_leg.leg.recovered_settlement_id, None);

    let receipt = reconcile(&evm_leg(true, 25, Some("x")), &spoofed_spec_leg.leg, &claim);
    assert_eq!(receipt.verdict, XvmVerdict::Mismatch);
}

#[test]
fn unverifiable_precedence_dominates_half_open_and_mismatch() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let claim = claim("settlement-1", mint, 25, recipient);
    let svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let unverifiable_evm = ReconstructedLeg::synthetic_unverifiable(Vm::Evm, "missing prestate", "evm");

    let receipt = reconcile(&unverifiable_evm, &svm.leg, &claim);
    assert_eq!(receipt.verdict, XvmVerdict::Unverifiable);
}

#[test]
fn vm_tag_mismatch_is_unverifiable() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let claim = claim("settlement-1", mint, 25, recipient);
    let svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let wrong_evm_slot = ReconstructedLeg::synthetic_unverifiable(Vm::Svm, "wrong tag", "evm");

    let receipt = reconcile(&wrong_evm_slot, &svm.leg, &claim);
    assert_eq!(receipt.verdict, XvmVerdict::Unverifiable);
    assert!(
        receipt
            .reasons
            .iter()
            .any(|reason| reason.contains("leg VM tags mismatched")),
        "expected explicit VM tag mismatch reason"
    );
}
