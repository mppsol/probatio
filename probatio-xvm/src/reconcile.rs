use sha2::{Digest, Sha256};

use crate::claim::Claim;
use crate::leg::{ObservedGood, ReconstructedLeg, Vm};
use crate::verdict::{XvmReceipt, XvmVerdict};

pub fn reconcile(evm_leg: &ReconstructedLeg, svm_leg: &ReconstructedLeg, claim: &Claim) -> XvmReceipt {
    let mut reasons = Vec::new();
    let verdict = if let Some(reason) = leg_vm_mismatch_reason(evm_leg, svm_leg)
        .or_else(|| collect_unverifiable(evm_leg, svm_leg))
    {
        reasons.push(reason);
        XvmVerdict::Unverifiable
    } else if evm_leg.executed ^ svm_leg.executed {
        reasons.push("exactly one leg executed".to_string());
        XvmVerdict::HalfOpen
    } else if let Some(reason) = mismatch_reason(evm_leg, svm_leg, claim) {
        reasons.push(reason);
        XvmVerdict::Mismatch
    } else {
        XvmVerdict::Matched
    };

    XvmReceipt {
        verdict,
        reasons,
        evm_reexec_digest: evm_leg.reexec_digest.clone(),
        svm_reexec_digest: svm_leg.reexec_digest.clone(),
        claim_hash: claim_hash(claim),
        settlement_id: claim.settlement_id.clone(),
    }
}

fn leg_vm_mismatch_reason(evm_leg: &ReconstructedLeg, svm_leg: &ReconstructedLeg) -> Option<String> {
    if evm_leg.vm != Vm::Evm || svm_leg.vm != Vm::Svm {
        return Some(format!(
            "leg VM tags mismatched: expected (Evm, Svm), got ({:?}, {:?})",
            evm_leg.vm, svm_leg.vm
        ));
    }
    None
}

fn collect_unverifiable(evm_leg: &ReconstructedLeg, svm_leg: &ReconstructedLeg) -> Option<String> {
    evm_leg
        .unverifiable_reason
        .as_ref()
        .map(|r| format!("evm leg unverifiable: {r}"))
        .or_else(|| {
            svm_leg
                .unverifiable_reason
                .as_ref()
                .map(|r| format!("svm leg unverifiable: {r}"))
        })
}

fn mismatch_reason(evm_leg: &ReconstructedLeg, svm_leg: &ReconstructedLeg, claim: &Claim) -> Option<String> {
    if !evm_leg.executed && !svm_leg.executed {
        return Some("neither leg executed; v0 classifies this as mismatch rather than half-open".to_string());
    }

    if evm_leg.recovered_settlement_id.is_none() || svm_leg.recovered_settlement_id.is_none() {
        return Some("a leg carried no recoverable settlement_id".to_string());
    }

    let evm_id = evm_leg.recovered_settlement_id.as_ref().expect("checked is_some");
    let svm_id = svm_leg.recovered_settlement_id.as_ref().expect("checked is_some");
    if evm_id != svm_id {
        return Some("legs recovered different settlement_id values".to_string());
    }
    if evm_id != &claim.settlement_id {
        return Some("claim settlement_id disagrees with recovered ids".to_string());
    }

    if evm_leg.payer_or_source.as_deref() != Some(claim.payer.as_str()) {
        return Some("EVM payer/source disagrees with claim".to_string());
    }
    if evm_leg.asset.as_deref() != Some(claim.asset.as_str()) {
        return Some("EVM asset disagrees with claim".to_string());
    }
    if evm_leg.amount != Some(claim.amount) {
        return Some("EVM amount disagrees with claim".to_string());
    }

    match svm_leg.observed_good.as_ref() {
        Some(ObservedGood::SplFungible { spl_mint, amount, recipient }) => {
            if spl_mint != &claim.good.spl_mint {
                return Some("SVM mint disagrees with claim".to_string());
            }
            if amount != &claim.good.amount {
                return Some("SVM amount disagrees with claim".to_string());
            }
            if recipient != &claim.good.recipient {
                return Some("SVM recipient disagrees with claim".to_string());
            }
        }
        None => return Some("SVM leg delivered no observed good".to_string()),
    }

    None
}

fn claim_hash(claim: &Claim) -> String {
    let mut hasher = Sha256::new();
    put_bytes(&mut hasher, b"probatio-xvm-claim/v1");
    put_str(&mut hasher, &claim.payer);
    put_str(&mut hasher, &claim.asset);
    put_u64(&mut hasher, claim.amount);
    put_str(&mut hasher, &claim.good.spl_mint);
    put_u64(&mut hasher, claim.good.amount);
    put_str(&mut hasher, &claim.good.recipient);
    put_str(&mut hasher, &claim.settlement_id);
    hasher.update([u8::from(claim.mandate.atomic)]);
    hex_string(&hasher.finalize())
}

fn put_str(hasher: &mut Sha256, value: &str) {
    let bytes = value.as_bytes();
    put_u32(hasher, bytes.len() as u32);
    hasher.update(bytes);
}

fn put_bytes(hasher: &mut Sha256, bytes: &[u8]) {
    put_u32(hasher, bytes.len() as u32);
    hasher.update(bytes);
}

fn put_u64(hasher: &mut Sha256, value: u64) {
    hasher.update(value.to_be_bytes());
}

fn put_u32(hasher: &mut Sha256, value: u32) {
    hasher.update(value.to_be_bytes());
}

pub(crate) fn hex_string(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}
