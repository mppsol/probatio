use probatio_xvm::{
    reconcile, reconstruct_evm_leg, reconstruct_svm_leg, Claim, EvmPaySpec, GoodClaim, Mandate, MemoMode,
    ReconstructedLeg, SettlementBindingMode, SvmTransferSpec, Vm, XvmVerdict,
};
use solana_address::Address;

const EVM_PAYER: &str = "0x1000000000000000000000000000000000000001";
const EVM_SETTLEMENT: &str = "0x2000000000000000000000000000000000000002";
const EVM_ASSET: &str = "ETH";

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

fn real_evm_leg(
    amount: u64,
    settlement_id: Option<&str>,
    settlement_binding_mode: SettlementBindingMode,
) -> probatio_xvm::EvmReconstruction {
    reconstruct_evm_leg(&EvmPaySpec {
        payer: EVM_PAYER.to_string(),
        settlement_contract: EVM_SETTLEMENT.to_string(),
        asset: EVM_ASSET.to_string(),
        amount,
        payer_start_balance_wei: 1_000,
        settlement_start_balance_wei: 0,
        recovered_settlement_id: settlement_id.map(|id| id.to_string()),
        settlement_binding_mode,
    })
    .expect("real evm reconstruction")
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
    let matched_evm = real_evm_leg(25, Some("settlement-1"), SettlementBindingMode::Slot0);
    assert_eq!(matched_evm.backend, "evm");

    let normal_svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    assert_eq!(normal_svm.backend, "svm");
    let normal = reconcile(&matched_evm.leg, &normal_svm.leg, &base_claim);
    assert_eq!(normal.verdict, XvmVerdict::Matched);

    let non_delivery_svm = real_svm_leg(mint, 0, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let non_delivery = reconcile(
        &matched_evm.leg,
        &non_delivery_svm.leg,
        &base_claim,
    );
    assert_eq!(non_delivery.verdict, XvmVerdict::HalfOpen);

    let delivered_svm = real_svm_leg(mint, 25, recipient, Some("settlement-1"), MemoMode::SettlementOnly);
    let empty_pay_evm = real_evm_leg(0, Some("settlement-1"), SettlementBindingMode::Slot0);
    let empty_pay = reconcile(
        &empty_pay_evm.leg,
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
    let substitution = reconcile(&matched_evm.leg, &substitution_svm.leg, &base_claim);
    assert_eq!(substitution.verdict, XvmVerdict::Mismatch);

    let amount_tamper_evm = real_evm_leg(24, Some("settlement-1"), SettlementBindingMode::Slot0);
    let amount_tamper = reconcile(
        &amount_tamper_evm.leg,
        &delivered_svm.leg,
        &base_claim,
    );
    assert_eq!(amount_tamper.verdict, XvmVerdict::Mismatch);

    let different_ids_svm =
        real_svm_leg(mint, 25, recipient, Some("settlement-2"), MemoMode::SettlementOnly);
    let different_ids = reconcile(&matched_evm.leg, &different_ids_svm.leg, &base_claim);
    assert_eq!(different_ids.verdict, XvmVerdict::Mismatch);

    let unbound_svm = real_svm_leg(mint, 25, recipient, None, MemoMode::None);
    let unbound = reconcile(&matched_evm.leg, &unbound_svm.leg, &base_claim);
    assert_eq!(unbound.verdict, XvmVerdict::Mismatch);

    let wrong_claim = claim("claim-says-other", mint, 25, recipient);
    let wrong_claim_binding = reconcile(&matched_evm.leg, &normal_svm.leg, &wrong_claim);
    assert_eq!(wrong_claim_binding.verdict, XvmVerdict::Mismatch);
}

#[test]
fn evm_binding_absence_caps_spoofed_settlement_at_mismatch() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let claim = claim("x", mint, 25, recipient);
    let spoofed_evm = real_evm_leg(25, Some("x"), SettlementBindingMode::None);
    let svm = real_svm_leg(mint, 25, recipient, Some("x"), MemoMode::SettlementOnly);

    assert_eq!(spoofed_evm.leg.recovered_settlement_id, None);

    let receipt = reconcile(&spoofed_evm.leg, &svm.leg, &claim);
    assert_eq!(receipt.verdict, XvmVerdict::Mismatch);
}

#[test]
fn svm_memo_absence_caps_spoofed_binding_at_mismatch() {
    let mint = Address::new_unique();
    let recipient = Address::new_unique();
    let claim = claim("x", mint, 25, recipient);
    let matched_evm = real_evm_leg(25, Some("x"), SettlementBindingMode::Slot0);
    let spoofed_svm = real_svm_leg(mint, 25, recipient, Some("x"), MemoMode::None);

    assert_eq!(spoofed_svm.leg.recovered_settlement_id, None);

    let receipt = reconcile(&matched_evm.leg, &spoofed_svm.leg, &claim);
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
