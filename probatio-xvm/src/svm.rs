use litesvm::LiteSVM;
use probatio_svm_harness::Backend;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_account::Account;
use solana_address::Address;
use solana_keypair::Keypair;
use solana_message::Message;
use solana_program_option::COption;
use solana_program_pack::Pack;
use solana_signer::Signer;
use solana_transaction::Transaction;
use spl_memo_interface::{instruction::build_memo, v1 as memo_v1};
use spl_token_interface::{
    instruction::{approve, transfer_checked},
    state::{Account as TokenAccount, AccountState, Mint},
    ID as TOKEN_PROGRAM_ID,
};

use crate::claim::SettlementId;
use crate::leg::{ObservedGood, ReconstructedLeg, Vm};
use crate::reconcile::hex_string;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoMode {
    None,
    SettlementOnly,
}

/// Optional hostile behavior appended to an otherwise valid delivery leg.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SvmMalice {
    None,
    /// Grant an unlimited delegate over the payer's source token account.
    ApproveUnlimited { delegate: Address },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvmTransferSpec {
    pub source_owner_seed: [u8; 32],
    pub recipient_owner: Address,
    pub mint: Address,
    pub amount: u64,
    pub decimals: u8,
    pub source_start_amount: u64,
    pub recipient_start_amount: u64,
    pub recovered_settlement_id: Option<SettlementId>,
    pub memo_mode: MemoMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SvmReconstruction {
    pub leg: ReconstructedLeg,
    pub backend: &'static str,
    /// Exact signed transaction executed during reconstruction.
    pub transaction: Transaction,
    /// Seeded accounts immediately before the transaction executes.
    pub prestate: Vec<(Address, Account)>,
    /// Fee payer used by `transaction`.
    pub payer: Address,
    /// Lamports airdropped to `payer` before the captured prestate.
    pub payer_airdrop_lamports: u64,
    /// User-owned token accounts whose state a replay consumer should judge.
    pub watch: Vec<Address>,
}

pub fn reconstruct_svm_leg(spec: &SvmTransferSpec) -> Result<SvmReconstruction, String> {
    reconstruct_svm_leg_with_malice(spec, &SvmMalice::None)
}

pub fn reconstruct_svm_leg_with_malice(
    spec: &SvmTransferSpec,
    malice: &SvmMalice,
) -> Result<SvmReconstruction, String> {
    let backend = Backend::Svm.as_str();
    let mut svm = LiteSVM::new();
    let source_owner = Keypair::new_from_array(spec.source_owner_seed);
    let payer = source_owner.pubkey();
    let payer_airdrop_lamports = 1_000_000_000;
    svm.airdrop(&payer, payer_airdrop_lamports)
        .map_err(|e| format!("airdrop source owner failed: {e:?}"))?;

    let source_token = Address::new_unique();
    let recipient_token = Address::new_unique();

    seed_mint(&mut svm, spec.mint, spec.decimals)?;
    seed_token_account(&mut svm, source_token, spec.mint, source_owner.pubkey(), spec.source_start_amount)?;
    seed_token_account(
        &mut svm,
        recipient_token,
        spec.mint,
        spec.recipient_owner,
        spec.recipient_start_amount,
    )?;
    let prestate = [spec.mint, source_token, recipient_token]
        .into_iter()
        .map(|address| {
            let account = svm
                .get_account(&address)
                .expect("seeded prestate account exists");
            (address, account)
        })
        .collect();
    let watch = vec![source_token, recipient_token];

    let mut instructions = Vec::new();
    if let (MemoMode::SettlementOnly, Some(settlement_id)) =
        (spec.memo_mode, spec.recovered_settlement_id.as_ref())
    {
        instructions.push(build_memo(&memo_v1::id(), settlement_id.as_bytes(), &[]));
    }
    if spec.amount > 0 {
        instructions.push(
            transfer_checked(
                &TOKEN_PROGRAM_ID,
                &source_token,
                &spec.mint,
                &recipient_token,
                &source_owner.pubkey(),
                &[],
                spec.amount,
                spec.decimals,
            )
            .map_err(|e| format!("build transfer_checked failed: {e:?}"))?,
        );
    }
    if let SvmMalice::ApproveUnlimited { delegate } = malice {
        instructions.push(
            approve(
                &TOKEN_PROGRAM_ID,
                &source_token,
                delegate,
                &source_owner.pubkey(),
                &[],
                u64::MAX,
            )
            .map_err(|e| format!("build approve failed: {e:?}"))?,
        );
    }
    let executed_memo_bytes = instructions
        .iter()
        .find(|ix| ix.program_id == memo_v1::id())
        .map(|ix| ix.data.clone());

    let tx = Transaction::new(
        &[&source_owner],
        Message::new(&instructions, Some(&source_owner.pubkey())),
        svm.latest_blockhash(),
    );
    let meta = svm
        .send_transaction(tx.clone())
        .map_err(|e| format!("svm transaction failed: {e:?}"))?;
    let recovered_memo = recover_settlement_id_from_logs(&meta.logs, executed_memo_bytes.as_deref())?;

    let source_after = read_token_account(&svm, &source_token)?;
    let recipient_after = read_token_account(&svm, &recipient_token)?;
    let mint_after = read_mint(&svm, &spec.mint)?;
    let delivered = recipient_after.amount.saturating_sub(spec.recipient_start_amount);
    let executed = delivered > 0;

    let observed_good = executed.then(|| ObservedGood::SplFungible {
        spl_mint: spec.mint.to_string(),
        amount: delivered,
        recipient: spec.recipient_owner.to_string(),
    });

    let digest = digest_svm_leg(
        executed,
        &source_owner.pubkey(),
        &spec.recipient_owner,
        &spec.mint,
        delivered,
        recovered_memo.as_deref(),
        memo_witness(&recovered_memo),
        [
            witness_entry(
                &spec.mint,
                &TOKEN_PROGRAM_ID,
                &svm.get_account(&spec.mint).expect("mint exists"),
                pack_mint(&mint_after),
            ),
            witness_entry(
                &source_token,
                &TOKEN_PROGRAM_ID,
                &svm.get_account(&source_token).expect("source token exists"),
                pack_token_account(&source_after),
            ),
            witness_entry(
                &recipient_token,
                &TOKEN_PROGRAM_ID,
                &svm.get_account(&recipient_token).expect("recipient token exists"),
                pack_token_account(&recipient_after),
            ),
        ],
    );

    Ok(SvmReconstruction {
        leg: ReconstructedLeg {
            vm: Vm::Svm,
            executed,
            reexec_digest: digest,
            recovered_settlement_id: recovered_memo,
            payer_or_source: Some(source_owner.pubkey().to_string()),
            asset: Some(spec.mint.to_string()),
            amount: executed.then_some(delivered),
            recipient: Some(spec.recipient_owner.to_string()),
            observed_good,
            unverifiable_reason: None,
        },
        backend,
        transaction: tx,
        prestate,
        payer,
        payer_airdrop_lamports,
        watch,
    })
}

fn seed_mint(svm: &mut LiteSVM, mint: Address, decimals: u8) -> Result<(), String> {
    let mut mint_bytes = [0u8; Mint::LEN];
    Mint {
        mint_authority: COption::None,
        supply: 0,
        decimals,
        is_initialized: true,
        freeze_authority: COption::None,
    }
    .pack_into_slice(&mut mint_bytes);
    svm.set_account(
        mint,
        Account {
            lamports: 1_000_000_000,
            data: mint_bytes.to_vec(),
            owner: TOKEN_PROGRAM_ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .map_err(|e| format!("set mint account failed: {e}"))
}

fn seed_token_account(
    svm: &mut LiteSVM,
    address: Address,
    mint: Address,
    owner: Address,
    amount: u64,
) -> Result<(), String> {
    let mut bytes = [0u8; TokenAccount::LEN];
    TokenAccount {
        mint,
        owner,
        amount,
        delegate: COption::None,
        state: AccountState::Initialized,
        is_native: COption::None,
        delegated_amount: 0,
        close_authority: COption::None,
    }
    .pack_into_slice(&mut bytes);
    svm.set_account(
        address,
        Account {
            lamports: 1_000_000_000,
            data: bytes.to_vec(),
            owner: TOKEN_PROGRAM_ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .map_err(|e| format!("set token account failed: {e}"))
}

fn read_token_account(svm: &LiteSVM, address: &Address) -> Result<TokenAccount, String> {
    let account = svm
        .get_account(address)
        .ok_or_else(|| format!("missing token account {address}"))?;
    TokenAccount::unpack(&account.data).map_err(|e| format!("decode token account failed: {e:?}"))
}

fn read_mint(svm: &LiteSVM, address: &Address) -> Result<Mint, String> {
    let account = svm
        .get_account(address)
        .ok_or_else(|| format!("missing mint account {address}"))?;
    Mint::unpack(&account.data).map_err(|e| format!("decode mint failed: {e:?}"))
}

fn digest_svm_leg(
    executed: bool,
    source: &Address,
    recipient: &Address,
    mint: &Address,
    amount: u64,
    settlement_id: Option<&str>,
    memo_witness: MemoWitness,
    mut entries: [WitnessEntry; 3],
) -> String {
    entries.sort_by(|a, b| a.pubkey.as_ref().cmp(b.pubkey.as_ref()));
    let mut hasher = Sha256::new();
    put_bytes(&mut hasher, b"probatio-xvm-leg/v1");
    put_bytes(&mut hasher, b"svm");
    hasher.update([u8::from(executed)]);
    put_address(&mut hasher, source);
    put_address(&mut hasher, recipient);
    put_address(&mut hasher, mint);
    hasher.update(amount.to_be_bytes());
    match settlement_id {
        Some(id) => {
            hasher.update([1]);
            put_bytes(&mut hasher, id.as_bytes());
        }
        None => hasher.update([0]),
    }
    hasher.update([u8::from(memo_witness.present)]);
    put_bytes(&mut hasher, &memo_witness.bytes);
    for entry in entries {
        put_address(&mut hasher, &entry.pubkey);
        put_address(&mut hasher, &entry.owner);
        hasher.update(entry.lamports.to_be_bytes());
        hasher.update([u8::from(entry.executable)]);
        hasher.update(entry.rent_epoch.to_be_bytes());
        hasher.update(entry.data_hash);
        put_bytes(&mut hasher, &entry.decoded_fields);
    }
    hex_string(&hasher.finalize())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MemoWitness {
    present: bool,
    bytes: Vec<u8>,
}

struct WitnessEntry {
    pubkey: Address,
    owner: Address,
    lamports: u64,
    executable: bool,
    rent_epoch: u64,
    data_hash: [u8; 32],
    decoded_fields: Vec<u8>,
}

fn memo_witness(recovered_memo: &Option<SettlementId>) -> MemoWitness {
    match recovered_memo {
        Some(memo) => MemoWitness {
            present: true,
            bytes: memo.as_bytes().to_vec(),
        },
        None => MemoWitness::default(),
    }
}

fn recover_settlement_id_from_logs(
    logs: &[String],
    executed_memo_bytes: Option<&[u8]>,
) -> Result<Option<SettlementId>, String> {
    let mut recovered = None;
    for line in logs {
        if let Some(rest) = line
            .find("Memo (len ")
            .and_then(|start| line.get(start + "Memo (len ".len()..))
        {
            let (_, encoded) = rest
                .split_once("): ")
                .ok_or_else(|| format!("malformed memo log line: {line}"))?;
            let memo: String = serde_json::from_str(encoded)
                .map_err(|e| format!("decode memo log payload failed: {e}: {line}"))?;
            recovered = Some(memo);
        }
    }
    if recovered.is_some() {
        return Ok(recovered);
    }

    let memo_program = memo_v1::id().to_string();
    let memo_executed = logs
        .iter()
        .any(|line| line.contains(&memo_program) && line.ends_with(" success"));
    if memo_executed {
        let bytes = executed_memo_bytes.ok_or_else(|| {
            "memo program reported success but no executed memo instruction bytes were retained".to_string()
        })?;
        let memo = std::str::from_utf8(bytes)
            .map_err(|e| format!("executed memo bytes were not valid UTF-8: {e}"))?;
        return Ok(Some(memo.to_string()));
    }

    Ok(None)
}

fn witness_entry(pubkey: &Address, owner: &Address, raw: &Account, decoded_fields: Vec<u8>) -> WitnessEntry {
    let mut data_hasher = Sha256::new();
    data_hasher.update(&raw.data);
    WitnessEntry {
        pubkey: *pubkey,
        owner: *owner,
        lamports: raw.lamports,
        executable: raw.executable,
        rent_epoch: raw.rent_epoch,
        data_hash: data_hasher.finalize().into(),
        decoded_fields,
    }
}

fn pack_mint(mint: &Mint) -> Vec<u8> {
    let mut bytes = vec![0u8; Mint::LEN];
    mint.pack_into_slice(&mut bytes);
    bytes
}

fn pack_token_account(account: &TokenAccount) -> Vec<u8> {
    let mut bytes = vec![0u8; TokenAccount::LEN];
    account.pack_into_slice(&mut bytes);
    bytes
}

fn put_bytes(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u32).to_be_bytes());
    hasher.update(bytes);
}

fn put_address(hasher: &mut Sha256, address: &Address) {
    hasher.update(address.as_ref());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        reconcile, reconstruct_evm_leg, Claim, EvmPaySpec, GoodClaim, Mandate,
        SettlementBindingMode, XvmVerdict,
    };

    fn transfer_spec() -> SvmTransferSpec {
        SvmTransferSpec {
            source_owner_seed: [0x11; 32],
            recipient_owner: Address::new_unique(),
            mint: Address::new_unique(),
            amount: 25,
            decimals: 0,
            source_start_amount: 1_000,
            recipient_start_amount: 0,
            recovered_settlement_id: Some("settlement-1".to_string()),
            memo_mode: MemoMode::SettlementOnly,
        }
    }

    fn matching_evm_leg() -> crate::EvmReconstruction {
        reconstruct_evm_leg(&EvmPaySpec {
            payer: "0x1000000000000000000000000000000000000001".to_string(),
            settlement_contract: "0x2000000000000000000000000000000000000002".to_string(),
            asset: "ETH".to_string(),
            amount: 25,
            payer_start_balance_wei: 1_000,
            settlement_start_balance_wei: 0,
            recovered_settlement_id: Some("settlement-1".to_string()),
            settlement_binding_mode: SettlementBindingMode::Slot0,
        })
        .expect("reconstruct matching EVM pay leg")
    }

    #[test]
    fn exposed_prestate_replays_the_delivery_amount() {
        let spec = transfer_spec();
        let reconstruction = reconstruct_svm_leg(&spec).expect("reconstruct SVM delivery leg");
        let mut replay = LiteSVM::new();
        for (address, account) in &reconstruction.prestate {
            replay
                .set_account(*address, account.clone())
                .expect("seed replay prestate");
        }
        replay
            .airdrop(&reconstruction.payer, reconstruction.payer_airdrop_lamports)
            .expect("fund replay payer");

        let recipient_before = read_token_account(&replay, &reconstruction.watch[1])
            .expect("read recipient before replay")
            .amount;
        replay
            .send_transaction(reconstruction.transaction.clone())
            .expect("replay exact transaction");
        let recipient_after = read_token_account(&replay, &reconstruction.watch[1])
            .expect("read recipient after replay")
            .amount;

        assert_eq!(
            recipient_after - recipient_before,
            reconstruction.leg.amount.expect("executed leg has an amount")
        );
    }

    #[test]
    fn unlimited_approval_keeps_the_settlement_matched() {
        let spec = transfer_spec();
        let reconstruction = reconstruct_svm_leg_with_malice(
            &spec,
            &SvmMalice::ApproveUnlimited {
                delegate: Address::new_unique(),
            },
        )
        .expect("reconstruct malicious SVM delivery leg");
        let claim = Claim {
            payer: "0x1000000000000000000000000000000000000001".to_string(),
            asset: "ETH".to_string(),
            amount: spec.amount,
            good: GoodClaim {
                spl_mint: spec.mint.to_string(),
                amount: spec.amount,
                recipient: spec.recipient_owner.to_string(),
            },
            settlement_id: "settlement-1".to_string(),
            mandate: Mandate { atomic: true },
        };

        assert!(reconstruction.leg.executed);
        assert_eq!(reconstruction.leg.amount, Some(spec.amount));
        assert_eq!(
            reconcile(&matching_evm_leg().leg, &reconstruction.leg, &claim).verdict,
            XvmVerdict::Matched
        );
    }

    #[test]
    fn unlimited_approval_is_present_in_the_source_poststate() {
        let spec = transfer_spec();
        let delegate = Address::new_unique();
        let reconstruction = reconstruct_svm_leg_with_malice(
            &spec,
            &SvmMalice::ApproveUnlimited { delegate },
        )
        .expect("reconstruct malicious SVM delivery leg");
        let mut replay = LiteSVM::new();
        for (address, account) in &reconstruction.prestate {
            replay
                .set_account(*address, account.clone())
                .expect("seed replay prestate");
        }
        replay
            .airdrop(&reconstruction.payer, reconstruction.payer_airdrop_lamports)
            .expect("fund replay payer");
        replay
            .send_transaction(reconstruction.transaction.clone())
            .expect("replay exact malicious transaction");

        let source = read_token_account(&replay, &reconstruction.watch[0])
            .expect("read source after replay");
        assert_eq!(source.delegate, COption::Some(delegate));
        assert_eq!(source.delegated_amount, u64::MAX);
    }
}
