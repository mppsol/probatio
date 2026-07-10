use serde::{Deserialize, Serialize};

use crate::claim::SettlementId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Vm {
    Evm,
    Svm,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObservedGood {
    SplFungible {
        spl_mint: String,
        amount: u64,
        recipient: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconstructedLeg {
    pub vm: Vm,
    pub executed: bool,
    pub reexec_digest: String,
    pub recovered_settlement_id: Option<SettlementId>,
    pub payer_or_source: Option<String>,
    pub asset: Option<String>,
    pub amount: Option<u64>,
    pub recipient: Option<String>,
    pub observed_good: Option<ObservedGood>,
    pub unverifiable_reason: Option<String>,
}

impl ReconstructedLeg {
    pub fn synthetic_evm_pay(
        executed: bool,
        payer: &str,
        asset: &str,
        amount: u64,
        settlement_id: Option<&str>,
        tag: &str,
    ) -> Self {
        Self {
            vm: Vm::Evm,
            executed,
            reexec_digest: format!("synthetic-evm:{tag}"),
            recovered_settlement_id: settlement_id.map(ToOwned::to_owned),
            payer_or_source: Some(payer.to_string()),
            asset: Some(asset.to_string()),
            amount: Some(amount),
            recipient: None,
            observed_good: None,
            unverifiable_reason: None,
        }
    }

    pub fn synthetic_unverifiable(vm: Vm, reason: &str, tag: &str) -> Self {
        Self {
            vm,
            executed: false,
            reexec_digest: format!("synthetic-{tag}"),
            recovered_settlement_id: None,
            payer_or_source: None,
            asset: None,
            amount: None,
            recipient: None,
            observed_good: None,
            unverifiable_reason: Some(reason.to_string()),
        }
    }
}
