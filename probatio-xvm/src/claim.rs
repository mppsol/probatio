use serde::{Deserialize, Serialize};

pub type SettlementId = String;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mandate {
    pub atomic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoodClaim {
    pub spl_mint: String,
    pub amount: u64,
    pub recipient: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub payer: String,
    pub asset: String,
    pub amount: u64,
    pub good: GoodClaim,
    pub settlement_id: SettlementId,
    pub mandate: Mandate,
}
