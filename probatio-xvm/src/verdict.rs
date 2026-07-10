use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum XvmVerdict {
    Matched,
    HalfOpen,
    Mismatch,
    Unverifiable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XvmReceipt {
    pub verdict: XvmVerdict,
    pub reasons: Vec<String>,
    pub evm_reexec_digest: String,
    pub svm_reexec_digest: String,
    pub claim_hash: String,
    pub settlement_id: String,
}
