//! MX12 Chat RFC 9420 boundary.
//!
//! Kotlin and Swift receive only opaque MLS wire messages through UniFFI.
//! No plaintext, signature private key, KeyPackage private material, group
//! state or epoch secret is exposed to the Django delivery service.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use openmls::prelude::*;
use openmls_basic_credential::SignatureKeyPair;
use openmls_rust_crypto::{MemoryStorage, RustCrypto};
use openmls_traits::{OpenMlsProvider, signatures::Signer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tls_codec::{Deserialize as TlsDeserialize, Serialize as TlsSerialize};

uniffi::setup_scaffolding!();

pub const MX12_CIPHERSUITE: u16 = 0x0001;
pub const MX12_PQ_CIPHERSUITE: u16 = 0x004F;
const CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;
const PQ_CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_MLKEM768X25519_AES128GCM_SHA256_Ed25519;

fn resolve_ciphersuite(value: u16) -> Result<(u16, Ciphersuite), Mx12MlsError> {
    match value {
        MX12_CIPHERSUITE => Ok((MX12_CIPHERSUITE, CIPHERSUITE)),
        MX12_PQ_CIPHERSUITE => Ok((MX12_PQ_CIPHERSUITE, PQ_CIPHERSUITE)),
        _ => Err(Mx12MlsError::InvalidInput),
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum Mx12MlsError {
    #[error("Invalid MLS input")]
    InvalidInput,
    #[error("The MLS group does not exist on this device")]
    GroupNotFound,
    #[error("The OpenMLS operation failed")]
    CryptoFailure,
    #[error("The OpenMLS client state is unavailable")]
    StateUnavailable,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct KeyPackageUpload {
    pub key_package: Vec<u8>,
    pub proof: Vec<u8>,
    pub ciphersuite: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, uniffi::Record)]
pub struct AddMemberResult {
    pub commit: Vec<u8>,
    pub welcome: Vec<u8>,
    pub ratchet_tree: Vec<u8>,
    pub previous_epoch: u64,
    pub new_epoch: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct ProcessedMessage {
    /// `application`, `commit`, `proposal`, or `ignored`.
    pub kind: String,
    pub plaintext: Vec<u8>,
    pub epoch: u64,
}

struct ClientState {
    provider: Mx12Provider,
    signer: SignatureKeyPair,
    credential: CredentialWithKey,
    groups: HashMap<Vec<u8>, MlsGroup>,
    rotations: HashMap<Vec<u8>, RotationCommit>,
    recoveries: HashMap<Vec<u8>, AddMemberResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize, uniffi::Record)]
pub struct RotationCommit {
    pub commit: Vec<u8>,
    pub previous_epoch: u64,
    pub new_epoch: u64,
}

#[derive(Debug, Default)]
struct Mx12Provider {
    crypto: RustCrypto,
    storage: MemoryStorage,
}

impl OpenMlsProvider for Mx12Provider {
    type CryptoProvider = RustCrypto;
    type RandProvider = RustCrypto;
    type StorageProvider = MemoryStorage;

    fn storage(&self) -> &Self::StorageProvider {
        &self.storage
    }

    fn crypto(&self) -> &Self::CryptoProvider {
        &self.crypto
    }

    fn rand(&self) -> &Self::RandProvider {
        &self.crypto
    }
}

#[derive(Serialize, Deserialize)]
struct PersistedClientState {
    version: u16,
    signer: SignatureKeyPair,
    identity: Vec<u8>,
    group_ids: Vec<Vec<u8>>,
    storage: Vec<(Vec<u8>, Vec<u8>)>,
    #[serde(default)]
    rotations: Vec<(Vec<u8>, RotationCommit)>,
    #[serde(default)]
    recoveries: Vec<(Vec<u8>, AddMemberResult)>,
}

#[derive(uniffi::Object)]
pub struct Mx12OpenMlsClient {
    state: Mutex<ClientState>,
}

#[uniffi::export]
impl Mx12OpenMlsClient {
    #[uniffi::constructor]
    pub fn new(identity: Vec<u8>) -> Result<Arc<Self>, Mx12MlsError> {
        if identity.is_empty() || identity.len() > u16::MAX as usize {
            return Err(Mx12MlsError::InvalidInput);
        }
        let provider = Mx12Provider::default();
        let signer = SignatureKeyPair::new(CIPHERSUITE.signature_algorithm())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        signer
            .store(provider.storage())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let credential = CredentialWithKey {
            credential: BasicCredential::new(identity).into(),
            signature_key: signer.public().into(),
        };
        Ok(Arc::new(Self {
            state: Mutex::new(ClientState {
                provider,
                signer,
                credential,
                groups: HashMap::new(),
                rotations: HashMap::new(),
                recoveries: HashMap::new(),
            }),
        }))
    }

    /// Restore the complete MLS state previously returned by `snapshot`.
    /// The caller must keep this blob in Keychain/EncryptedSharedPreferences.
    #[uniffi::constructor]
    pub fn restore(snapshot: Vec<u8>) -> Result<Arc<Self>, Mx12MlsError> {
        let persisted: PersistedClientState =
            serde_json::from_slice(&snapshot).map_err(|_| Mx12MlsError::InvalidInput)?;
        if persisted.version != 1 || persisted.identity.is_empty() {
            return Err(Mx12MlsError::InvalidInput);
        }
        let provider = Mx12Provider {
            crypto: RustCrypto::default(),
            storage: MemoryStorage {
                values: std::sync::RwLock::new(persisted.storage.into_iter().collect()),
            },
        };
        let credential = CredentialWithKey {
            credential: BasicCredential::new(persisted.identity).into(),
            signature_key: persisted.signer.public().into(),
        };
        let mut groups = HashMap::new();
        for group_id in persisted.group_ids {
            let loaded = MlsGroup::load(provider.storage(), &GroupId::from_slice(&group_id))
                .map_err(|_| Mx12MlsError::CryptoFailure)?
                .ok_or(Mx12MlsError::CryptoFailure)?;
            groups.insert(group_id, loaded);
        }
        Ok(Arc::new(Self {
            state: Mutex::new(ClientState {
                provider,
                signer: persisted.signer,
                credential,
                groups,
                rotations: persisted.rotations.into_iter().collect(),
                recoveries: persisted.recoveries.into_iter().collect(),
            }),
        }))
    }

    /// Export the complete MLS device state for encrypted at-rest storage.
    pub fn snapshot(&self) -> Result<Vec<u8>, Mx12MlsError> {
        let state = self.lock()?;
        if state.credential.credential.credential_type() != CredentialType::Basic {
            return Err(Mx12MlsError::CryptoFailure);
        }
        let storage = state
            .provider
            .storage
            .values
            .read()
            .map_err(|_| Mx12MlsError::StateUnavailable)?
            .clone();
        serde_json::to_vec(&PersistedClientState {
            version: 1,
            signer: state.signer.clone(),
            identity: state.credential.credential.serialized_content().to_vec(),
            group_ids: state.groups.keys().cloned().collect(),
            storage: storage.into_iter().collect(),
            rotations: state.rotations.iter().map(|(id, value)| (id.clone(), value.clone())).collect(),
            recoveries: state.recoveries.iter().map(|(id, value)| (id.clone(), value.clone())).collect(),
        })
        .map_err(|_| Mx12MlsError::CryptoFailure)
    }

    pub fn signature_public_key(&self) -> Result<Vec<u8>, Mx12MlsError> {
        let state = self.lock()?;
        Ok(state.signer.public().to_vec())
    }

    /// Stage a key rotation. Keep the exact wire message across retries/restarts;
    /// merge only after the delivery service acknowledges it.
    pub fn stage_rotation(&self, group_id: Vec<u8>) -> Result<RotationCommit, Mx12MlsError> {
        let mut state = self.lock()?;
        if state.recoveries.contains_key(&group_id) { return Err(Mx12MlsError::InvalidInput); }
        if let Some(existing) = state.rotations.get(&group_id) { return Ok(existing.clone()); }
        let ClientState { provider, signer, groups, .. } = &mut *state;
        let group = groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?;
        let previous_epoch = group.epoch().as_u64();
        let bundle = group.self_update(provider, signer, LeafNodeParameters::default())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let result = RotationCommit {
            commit: bundle.commit().tls_serialize_detached().map_err(|_| Mx12MlsError::CryptoFailure)?,
            previous_epoch,
            new_epoch: previous_epoch + 1,
        };
        state.rotations.insert(group_id, result.clone());
        Ok(result)
    }

    pub fn pending_rotation(&self, group_id: Vec<u8>) -> Result<Option<RotationCommit>, Mx12MlsError> {
        Ok(self.lock()?.rotations.get(&group_id).cloned())
    }

    pub fn complete_rotation(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.rotations.contains_key(&group_id) { return Ok(()); }
        let ClientState { provider, groups, .. } = &mut *state;
        groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?
            .merge_pending_commit(provider).map_err(|_| Mx12MlsError::CryptoFailure)?;
        state.rotations.remove(&group_id);
        Ok(())
    }

    /// Only call after a definite rejection (not an HTTP timeout).
    pub fn cancel_rotation(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.rotations.contains_key(&group_id) { return Ok(()); }
        let ClientState { provider, groups, .. } = &mut *state;
        groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?
            .clear_pending_commit(provider.storage()).map_err(|_| Mx12MlsError::CryptoFailure)?;
        state.rotations.remove(&group_id);
        Ok(())
    }

    pub fn credential_identity(&self) -> Result<Vec<u8>, Mx12MlsError> {
        let state = self.lock()?;
        Ok(state.credential.credential.serialized_content().to_vec())
    }

    /// Bind the local signing key to the canonical identity returned by MX12.
    /// This is only allowed before the device has joined or created a group.
    pub fn set_identity(&self, identity: Vec<u8>) -> Result<(), Mx12MlsError> {
        if identity.is_empty() || identity.len() > u16::MAX as usize {
            return Err(Mx12MlsError::InvalidInput);
        }
        let mut state = self.lock()?;
        if !state.groups.is_empty() {
            return Err(Mx12MlsError::InvalidInput);
        }
        state.credential = CredentialWithKey {
            credential: BasicCredential::new(identity).into(),
            signature_key: state.signer.public().into(),
        };
        Ok(())
    }

    /// Generate a one-time KeyPackage and the server ownership proof.
    pub fn generate_key_package(
        &self,
        device_credential_identity: Vec<u8>,
    ) -> Result<KeyPackageUpload, Mx12MlsError> {
        self.generate_key_package_with_ciphersuite(device_credential_identity, MX12_CIPHERSUITE)
    }

    pub fn generate_key_package_with_ciphersuite(
        &self,
        device_credential_identity: Vec<u8>,
        ciphersuite: u16,
    ) -> Result<KeyPackageUpload, Mx12MlsError> {
        let (cs_code, cs) = resolve_ciphersuite(ciphersuite)?;
        if device_credential_identity.is_empty()
            || device_credential_identity.len() > u16::MAX as usize
        {
            return Err(Mx12MlsError::InvalidInput);
        }
        let state = self.lock()?;
        let capabilities = Capabilities::new(
            None,
            Some(&[CIPHERSUITE, PQ_CIPHERSUITE]),
            None,
            None,
            None,
        );
        let bundle = KeyPackage::builder()
            .leaf_node_capabilities(capabilities)
            .build(
                cs,
                &state.provider,
                &state.signer,
                state.credential.clone(),
            )
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let key_package = bundle
            .key_package()
            .tls_serialize_detached()
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let proof_payload = key_package_proof_payload_for_ciphersuite(&device_credential_identity, &key_package, cs_code)?;
        let proof = state
            .signer
            .sign(&proof_payload)
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        Ok(KeyPackageUpload {
            key_package,
            proof,
            ciphersuite: cs_code,
        })
    }

    pub fn create_group(&self, group_id: Vec<u8>) -> Result<u64, Mx12MlsError> {
        self.create_group_with_ciphersuite(group_id, MX12_CIPHERSUITE)
    }

    pub fn create_group_with_ciphersuite(&self, group_id: Vec<u8>, ciphersuite: u16) -> Result<u64, Mx12MlsError> {
        let (_, cs) = resolve_ciphersuite(ciphersuite)?;
        if group_id.len() < 16 || group_id.len() > 255 {
            return Err(Mx12MlsError::InvalidInput);
        }
        let mut state = self.lock()?;
        if state.groups.contains_key(&group_id) {
            return Ok(state.groups[&group_id].epoch().as_u64());
        }
        let capabilities = Capabilities::new(
            None,
            Some(&[CIPHERSUITE, PQ_CIPHERSUITE]),
            None,
            None,
            None,
        );
        let config = MlsGroupCreateConfig::builder()
            .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
            .capabilities(capabilities)
            .ciphersuite(cs)
            .build();
        let group = MlsGroup::new_with_group_id(
            &state.provider,
            &state.signer,
            &config,
            GroupId::from_slice(&group_id),
            state.credential.clone(),
        )
        .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let epoch = group.epoch().as_u64();
        state.groups.insert(group_id, group);
        Ok(epoch)
    }

    pub fn group_ciphersuite(&self, group_id: Vec<u8>) -> Result<u16, Mx12MlsError> {
        let state = self.lock()?;
        let group = state.groups.get(&group_id).ok_or(Mx12MlsError::GroupNotFound)?;
        Ok(u16::from(group.ciphersuite()))
    }

    pub fn add_member(
        &self,
        group_id: Vec<u8>,
        serialized_key_package: Vec<u8>,
    ) -> Result<AddMemberResult, Mx12MlsError> {
        let mut state = self.lock()?;
        if state.recoveries.contains_key(&group_id) || state.rotations.contains_key(&group_id) {
            return Err(Mx12MlsError::InvalidInput);
        }
        let key_package = KeyPackageIn::tls_deserialize_exact(&serialized_key_package)
            .map_err(|_| Mx12MlsError::InvalidInput)?
            .validate(state.provider.crypto(), ProtocolVersion::Mls10)
            .map_err(|_| Mx12MlsError::InvalidInput)?;

        let ClientState {
            provider,
            signer,
            groups,
            ..
        } = &mut *state;
        let group = groups
            .get_mut(&group_id)
            .ok_or(Mx12MlsError::GroupNotFound)?;
        let previous_epoch = group.epoch().as_u64();
        let (commit, welcome, _) = group
            .add_members(provider, signer, &[key_package])
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        group
            .merge_pending_commit(provider)
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let new_epoch = group.epoch().as_u64();
        let ratchet_tree: RatchetTreeIn = group.export_ratchet_tree().into();
        Ok(AddMemberResult {
            commit: commit
                .tls_serialize_detached()
                .map_err(|_| Mx12MlsError::CryptoFailure)?,
            welcome: welcome
                .tls_serialize_detached()
                .map_err(|_| Mx12MlsError::CryptoFailure)?,
            ratchet_tree: ratchet_tree
                .tls_serialize_detached()
                .map_err(|_| Mx12MlsError::CryptoFailure)?,
            previous_epoch,
            new_epoch,
        })
    }

    /// Stage a remove+add of the SAME existing device identity and signing key.
    /// The delivery service must independently authorize its recovery request.
    /// Do not merge locally until the exact commit has been acknowledged.
    pub fn stage_member_recovery(
        &self, group_id: Vec<u8>, serialized_key_package: Vec<u8>,
    ) -> Result<AddMemberResult, Mx12MlsError> {
        let mut state = self.lock()?;
        // A pending operation must be retried through pending_member_recovery,
        // never silently substituted for a request for another device/package.
        if state.recoveries.contains_key(&group_id) || state.rotations.contains_key(&group_id) {
            return Err(Mx12MlsError::InvalidInput);
        }
        let package = KeyPackageIn::tls_deserialize_exact(&serialized_key_package)
            .map_err(|_| Mx12MlsError::InvalidInput)?
            .validate(state.provider.crypto(), ProtocolVersion::Mls10)
            .map_err(|_| Mx12MlsError::InvalidInput)?;
        let ClientState { provider, signer, groups, .. } = &mut *state;
        let group = groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?;
        let matches: Vec<_> = group.members().filter(|member| {
            member.credential == *package.leaf_node().credential()
                && member.signature_key.as_slice() == package.leaf_node().signature_key().as_slice()
        }).collect();
        if matches.len() != 1 || matches[0].index == group.own_leaf_index() {
            return Err(Mx12MlsError::InvalidInput);
        }
        let previous_epoch = group.epoch().as_u64();
        let bundle = group.commit_builder()
            .consume_proposal_store(false)
            .propose_removals([matches[0].index])
            .propose_adds([package])
            .load_psks(provider.storage()).map_err(|_| Mx12MlsError::CryptoFailure)?
            .use_ratchet_tree_extension(true)
            .build(provider.rand(), provider.crypto(), signer, |_| true)
            .map_err(|_| Mx12MlsError::CryptoFailure)?
            .stage_commit(provider).map_err(|_| Mx12MlsError::CryptoFailure)?;
        let result = AddMemberResult {
            commit: bundle.commit().tls_serialize_detached().map_err(|_| Mx12MlsError::CryptoFailure)?,
            welcome: bundle.to_welcome_msg().ok_or(Mx12MlsError::CryptoFailure)?
                .tls_serialize_detached().map_err(|_| Mx12MlsError::CryptoFailure)?,
            // The new tree is authenticated inside the Welcome extension.
            ratchet_tree: vec![], previous_epoch, new_epoch: previous_epoch + 1,
        };
        state.recoveries.insert(group_id, result.clone());
        Ok(result)
    }

    pub fn pending_member_recovery(&self, group_id: Vec<u8>) -> Result<Option<AddMemberResult>, Mx12MlsError> {
        Ok(self.lock()?.recoveries.get(&group_id).cloned())
    }

    pub fn complete_member_recovery(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.recoveries.contains_key(&group_id) { return Ok(()); }
        let ClientState { provider, groups, .. } = &mut *state;
        groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?
            .merge_pending_commit(provider).map_err(|_| Mx12MlsError::CryptoFailure)?;
        state.recoveries.remove(&group_id);
        Ok(())
    }

    /// Only after a definite server rejection, never after an ambiguous timeout.
    pub fn cancel_member_recovery(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.recoveries.contains_key(&group_id) { return Ok(()); }
        let ClientState { provider, groups, .. } = &mut *state;
        groups.get_mut(&group_id).ok_or(Mx12MlsError::GroupNotFound)?
            .clear_pending_commit(provider.storage()).map_err(|_| Mx12MlsError::CryptoFailure)?;
        state.recoveries.remove(&group_id);
        Ok(())
    }

    pub fn join_from_welcome(
        &self,
        serialized_welcome: Vec<u8>,
        serialized_ratchet_tree: Vec<u8>,
    ) -> Result<Vec<u8>, Mx12MlsError> {
        let message = MlsMessageIn::tls_deserialize_exact(&serialized_welcome)
            .map_err(|_| Mx12MlsError::InvalidInput)?;
        let welcome = match message.extract() {
            MlsMessageBodyIn::Welcome(welcome) => welcome,
            _ => return Err(Mx12MlsError::InvalidInput),
        };
        let ratchet_tree = if serialized_ratchet_tree.is_empty() { None } else {
            Some(RatchetTreeIn::tls_deserialize_exact(&serialized_ratchet_tree)
                .map_err(|_| Mx12MlsError::InvalidInput)?)
        };

        let mut state = self.lock()?;
        let staged = StagedWelcome::new_from_welcome(
            &state.provider,
            &MlsGroupJoinConfig::default(),
            welcome,
            ratchet_tree,
        )
        .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let group = staged
            .into_group(&state.provider)
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let group_id = group.group_id().as_slice().to_vec();
        state.groups.insert(group_id.clone(), group);
        Ok(group_id)
    }

    pub fn encrypt(&self, group_id: Vec<u8>, plaintext: Vec<u8>) -> Result<Vec<u8>, Mx12MlsError> {
        if plaintext.is_empty() {
            return Err(Mx12MlsError::InvalidInput);
        }
        let mut state = self.lock()?;
        if state.recoveries.contains_key(&group_id) { return Err(Mx12MlsError::InvalidInput); }
        let ClientState {
            provider,
            signer,
            groups,
            ..
        } = &mut *state;
        let group = groups
            .get_mut(&group_id)
            .ok_or(Mx12MlsError::GroupNotFound)?;
        group
            .create_message(provider, signer, &plaintext)
            .map_err(|_| Mx12MlsError::CryptoFailure)?
            .tls_serialize_detached()
            .map_err(|_| Mx12MlsError::CryptoFailure)
    }

    pub fn process_message(
        &self,
        group_id: Vec<u8>,
        serialized_message: Vec<u8>,
    ) -> Result<ProcessedMessage, Mx12MlsError> {
        let message = MlsMessageIn::tls_deserialize_exact(&serialized_message)
            .map_err(|_| Mx12MlsError::InvalidInput)?
            .try_into_protocol_message()
            .map_err(|_| Mx12MlsError::InvalidInput)?;
        let mut state = self.lock()?;
        // Drain authenticated applications at the current epoch, but resolve
        // the staged delivery before accepting a competing membership change.
        if state.recoveries.contains_key(&group_id) && message.content_type() != ContentType::Application {
            return Err(Mx12MlsError::InvalidInput);
        }
        let ClientState {
            provider, groups, ..
        } = &mut *state;
        let group = groups
            .get_mut(&group_id)
            .ok_or(Mx12MlsError::GroupNotFound)?;
        let processed = group
            .process_message(provider, message)
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let kind;
        let mut plaintext = Vec::new();
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(message) => {
                kind = "application";
                plaintext = message.into_bytes();
            }
            ProcessedMessageContent::ProposalMessage(proposal)
            | ProcessedMessageContent::ExternalJoinProposalMessage(proposal) => {
                group
                    .store_pending_proposal(provider.storage(), *proposal)
                    .map_err(|_| Mx12MlsError::CryptoFailure)?;
                kind = "proposal";
            }
            ProcessedMessageContent::StagedCommitMessage(commit) => {
                group
                    .merge_staged_commit(provider, *commit)
                    .map_err(|_| Mx12MlsError::CryptoFailure)?;
                kind = "commit";
            }
            ProcessedMessageContent::OwnPendingCommit => {
                group
                    .merge_pending_commit(provider)
                    .map_err(|_| Mx12MlsError::CryptoFailure)?;
                kind = "commit";
            }
            ProcessedMessageContent::OwnPrivateMessage => kind = "ignored",
        }
        Ok(ProcessedMessage {
            kind: kind.to_owned(),
            plaintext,
            epoch: group.epoch().as_u64(),
        })
    }

    pub fn epoch(&self, group_id: Vec<u8>) -> Result<u64, Mx12MlsError> {
        let state = self.lock()?;
        state
            .groups
            .get(&group_id)
            .map(|group| group.epoch().as_u64())
            .ok_or(Mx12MlsError::GroupNotFound)
    }
}

impl Mx12OpenMlsClient {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, ClientState>, Mx12MlsError> {
        self.state
            .lock()
            .map_err(|_| Mx12MlsError::StateUnavailable)
    }
}

fn key_package_proof_payload(identity: &[u8], key_package: &[u8]) -> Result<Vec<u8>, Mx12MlsError> {
    key_package_proof_payload_for_ciphersuite(identity, key_package, MX12_CIPHERSUITE)
}

fn key_package_proof_payload_for_ciphersuite(identity: &[u8], key_package: &[u8], ciphersuite: u16) -> Result<Vec<u8>, Mx12MlsError> {
    let identity_len = u16::try_from(identity.len()).map_err(|_| Mx12MlsError::InvalidInput)?;
    let mut output = b"MX12-MLS-KeyPackage-v1\0".to_vec();
    output.extend_from_slice(&identity_len.to_be_bytes());
    output.extend_from_slice(identity);
    output.extend_from_slice(&ciphersuite.to_be_bytes());
    output.extend_from_slice(&Sha256::digest(key_package));
    Ok(output)
}

#[uniffi::export]
pub fn protocol_version() -> String {
    "MLS 1.0 / RFC 9420 / OpenMLS 0.9.0".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_ownership_proof_preserves_legacy_group_credential() {
        use openmls_traits::crypto::OpenMlsCrypto;
        let legacy = b"legacy-device-credential".to_vec();
        let canonical = b"mx12:user:41:device:canonical-test-device".to_vec();
        let device = Mx12OpenMlsClient::new(legacy.clone()).unwrap();
        device.create_group(b"legacy-proof-regression-group".to_vec()).unwrap();
        assert!(device.set_identity(canonical.clone()).is_err());
        let restored = Mx12OpenMlsClient::restore(device.snapshot().unwrap()).unwrap();
        let package = restored.generate_key_package(canonical.clone()).unwrap();
        assert_eq!(restored.credential_identity().unwrap(), legacy.clone());
        let verifier = RustCrypto::default();
        verifier.verify_signature(SignatureScheme::ED25519, &key_package_proof_payload(&canonical, &package.key_package).unwrap(),
            &restored.signature_public_key().unwrap(), &package.proof).unwrap();
        assert!(verifier.verify_signature(SignatureScheme::ED25519, &key_package_proof_payload(&legacy, &package.key_package).unwrap(),
            &restored.signature_public_key().unwrap(), &package.proof).is_err());
    }

    #[test]
    fn rejected_recovery_can_cancel_then_process_competing_commit() {
        let id = b"recovery-epoch-race-regression".to_vec();
        let alice = Mx12OpenMlsClient::new(b"alice".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"bob".to_vec()).unwrap();
        alice.create_group(id.clone()).unwrap();
        let joined = alice.add_member(id.clone(), bob.generate_key_package(b"bob".to_vec()).unwrap().key_package).unwrap();
        bob.join_from_welcome(joined.welcome, joined.ratchet_tree).unwrap();
        alice.stage_member_recovery(id.clone(), bob.generate_key_package(b"bob".to_vec()).unwrap().key_package).unwrap();
        let competing = bob.stage_rotation(id.clone()).unwrap();
        assert!(alice.process_message(id.clone(), competing.commit.clone()).is_err());
        assert_eq!(alice.epoch(id.clone()).unwrap(), 1);
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        // Only a definite server rejection authorizes this cancellation.
        alice.cancel_member_recovery(id.clone()).unwrap();
        alice.process_message(id.clone(), competing.commit).unwrap();
        bob.complete_rotation(id.clone()).unwrap();
        let retry = alice.stage_member_recovery(id.clone(), bob.generate_key_package(b"bob".to_vec()).unwrap().key_package).unwrap();
        assert_eq!(retry.previous_epoch, 2);
        alice.cancel_member_recovery(id.clone()).unwrap();
        let wire = bob.encrypt(id.clone(), b"race resolved".to_vec()).unwrap();
        assert_eq!(alice.process_message(id, wire).unwrap().plaintext, b"race resolved");
    }

    #[test]
    fn recovery_preserves_third_device_and_blocks_overlapping_operations() {
        let id = b"recovery-three-device-regression".to_vec();
        let alice = Mx12OpenMlsClient::new(b"alice".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"bob".to_vec()).unwrap();
        let carol = Mx12OpenMlsClient::new(b"carol".to_vec()).unwrap();
        let bob_before_join = bob.snapshot().unwrap();
        alice.create_group(id.clone()).unwrap();
        let joined = alice.add_member(id.clone(), bob.generate_key_package(b"bob".to_vec()).unwrap().key_package).unwrap();
        bob.join_from_welcome(joined.welcome, joined.ratchet_tree).unwrap();
        let joined = alice.add_member(id.clone(), carol.generate_key_package(b"carol".to_vec()).unwrap().key_package).unwrap();
        bob.process_message(id.clone(), joined.commit).unwrap();
        carol.join_from_welcome(joined.welcome, joined.ratchet_tree).unwrap();

        let recovered = Mx12OpenMlsClient::restore(bob_before_join).unwrap();
        let staged = alice.stage_member_recovery(id.clone(), recovered.generate_key_package(b"bob".to_vec()).unwrap().key_package).unwrap();
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        let waiting = carol.encrypt(id.clone(), b"before recovery".to_vec()).unwrap();
        assert_eq!(alice.process_message(id.clone(), waiting).unwrap().plaintext, b"before recovery");
        assert!(alice.encrypt(id.clone(), b"must wait".to_vec()).is_err());
        assert!(alice.stage_rotation(id.clone()).is_err());
        let extra = Mx12OpenMlsClient::new(b"extra".to_vec()).unwrap();
        assert!(alice.add_member(id.clone(), extra.generate_key_package(b"extra".to_vec()).unwrap().key_package).is_err());
        assert_eq!(alice.epoch(id.clone()).unwrap(), 2);
        assert_eq!(alice.pending_member_recovery(id.clone()).unwrap().unwrap().commit, staged.commit);

        alice.complete_member_recovery(id.clone()).unwrap();
        carol.process_message(id.clone(), staged.commit).unwrap();
        recovered.join_from_welcome(staged.welcome, staged.ratchet_tree).unwrap();
        let devices = [&alice, &recovered, &carol];
        for (sender_index, sender) in devices.iter().enumerate() {
            let wire = sender.encrypt(id.clone(), b"after recovery".to_vec()).unwrap();
            for (receiver_index, receiver) in devices.iter().enumerate() {
                if sender_index != receiver_index {
                    assert_eq!(receiver.process_message(id.clone(), wire.clone()).unwrap().plaintext, b"after recovery");
                }
            }
        }
    }

    #[test]
    fn lost_group_recovers_with_same_device_key_after_staged_restart() {
        let id = b"account-history-recovery-regression".to_vec();
        let alice = Mx12OpenMlsClient::new(b"owner-device-a".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"owner-device-b".to_vec()).unwrap();
        let before_join = bob.snapshot().unwrap();
        alice.create_group(id.clone()).unwrap();
        let package = bob.generate_key_package(b"owner-device-b".to_vec()).unwrap();
        let join = alice.add_member(id.clone(), package.key_package).unwrap();
        bob.join_from_welcome(join.welcome, join.ratchet_tree).unwrap();
        let lost = Mx12OpenMlsClient::restore(before_join).unwrap();
        assert!(lost.epoch(id.clone()).is_err());
        let package = lost.generate_key_package(b"owner-device-b".to_vec()).unwrap();
        let staged = alice.stage_member_recovery(id.clone(), package.key_package.clone()).unwrap();
        assert_eq!(alice.epoch(id.clone()).unwrap(), 1);
        assert!(alice.stage_member_recovery(id.clone(), package.key_package).is_err());
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        let retry = alice.pending_member_recovery(id.clone()).unwrap().unwrap();
        assert_eq!(retry.commit, staged.commit);
        assert_eq!(retry.welcome, staged.welcome);
        assert!(retry.ratchet_tree.is_empty());
        alice.complete_member_recovery(id.clone()).unwrap();
        alice.complete_member_recovery(id.clone()).unwrap();
        lost.join_from_welcome(retry.welcome, retry.ratchet_tree).unwrap();
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        let lost = Mx12OpenMlsClient::restore(lost.snapshot().unwrap()).unwrap();
        let wire = alice.encrypt(id.clone(), b"restored history".to_vec()).unwrap();
        assert_eq!(lost.process_message(id.clone(), wire.clone()).unwrap().plaintext, b"restored history");
        // Old leaf secrets cannot decrypt traffic after the replacement.
        assert!(bob.process_message(id.clone(), wire).is_err());
        let reply = lost.encrypt(id.clone(), b"received".to_vec()).unwrap();
        assert_eq!(alice.process_message(id, reply).unwrap().plaintext, b"received");
    }

    #[test]
    fn recovery_rejects_other_signer_and_cancels_without_advancing_epoch() {
        let id = b"account-history-recovery-authorization".to_vec();
        let alice = Mx12OpenMlsClient::new(b"device-a".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"device-b".to_vec()).unwrap();
        alice.create_group(id.clone()).unwrap();
        let joined = alice.add_member(id.clone(), bob.generate_key_package(b"device-b".to_vec()).unwrap().key_package).unwrap();
        bob.join_from_welcome(joined.welcome, joined.ratchet_tree).unwrap();
        let imposter = Mx12OpenMlsClient::new(b"device-b".to_vec()).unwrap();
        assert!(alice.stage_member_recovery(id.clone(), imposter.generate_key_package(b"device-b".to_vec()).unwrap().key_package).is_err());
        assert!(alice.stage_member_recovery(id.clone(), alice.generate_key_package(b"device-a".to_vec()).unwrap().key_package).is_err());
        alice.stage_member_recovery(id.clone(), bob.generate_key_package(b"device-b".to_vec()).unwrap().key_package).unwrap();
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        alice.cancel_member_recovery(id.clone()).unwrap();
        assert!(alice.pending_member_recovery(id.clone()).unwrap().is_none());
        assert_eq!(alice.epoch(id.clone()).unwrap(), 1);
        let wire = alice.encrypt(id.clone(), b"old channel preserved".to_vec()).unwrap();
        assert_eq!(bob.process_message(id, wire).unwrap().plaintext, b"old channel preserved");
    }

    #[test]
    fn twelve_account_devices_join_after_restart_and_exchange_messages() {
        let group_id = b"twelve-device-account-regression".to_vec();
        let owner = Mx12OpenMlsClient::new(b"mx12:user:41:device:0".to_vec()).unwrap();
        owner.create_group(group_id.clone()).unwrap();
        let mut devices = vec![owner.clone()];
        for index in 1..12 {
            let identity = format!("mx12:user:41:device:{index}").into_bytes();
            let new = Mx12OpenMlsClient::new(identity.clone()).unwrap();
            let package = new.generate_key_package(identity).unwrap();
            // Enrollment and Welcome delivery can occur in different launches.
            let new = Mx12OpenMlsClient::restore(new.snapshot().unwrap()).unwrap();
            let added = owner.add_member(group_id.clone(), package.key_package).unwrap();
            for existing in devices.iter().skip(1) {
                assert_eq!(existing.process_message(group_id.clone(), added.commit.clone()).unwrap().kind, "commit");
            }
            assert_eq!(new.join_from_welcome(added.welcome, added.ratchet_tree).unwrap(), group_id);
            let new = Mx12OpenMlsClient::restore(new.snapshot().unwrap()).unwrap();
            devices.push(new);
        }
        for (sender_index, sender) in devices.iter().enumerate() {
            let text = format!("message from device {sender_index}").into_bytes();
            let wire = sender.encrypt(group_id.clone(), text.clone()).unwrap();
            for (recipient_index, recipient) in devices.iter().enumerate() {
                if recipient_index != sender_index {
                    assert_eq!(recipient.process_message(group_id.clone(), wire.clone()).unwrap().plaintext, text);
                }
            }
        }
        assert!(devices.iter().all(|device| device.epoch(group_id.clone()).unwrap() == 11));
    }

    #[test]
    fn offline_member_decrypts_after_expired_applications_are_removed() {
        let alice = Mx12OpenMlsClient::new(b"retention-alice".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"retention-bob".to_vec()).unwrap();
        let package = bob.generate_key_package(b"retention-bob".to_vec()).unwrap();
        let id = b"retention-offline-regression-group".to_vec();
        alice.create_group(id.clone()).unwrap();
        let joined = alice.add_member(id.clone(), package.key_package).unwrap();
        bob.join_from_welcome(joined.welcome, joined.ratchet_tree).unwrap();
        for _ in 0..999 { alice.encrypt(id.clone(), b"expired".to_vec()).unwrap(); }
        let current = alice.encrypt(id.clone(), b"still alive".to_vec()).unwrap();
        assert_eq!(bob.process_message(id.clone(), current).unwrap().plaintext, b"still alive");
        let rotation = alice.stage_rotation(id.clone()).unwrap();
        bob.process_message(id.clone(), rotation.commit).unwrap();
        alice.complete_rotation(id.clone()).unwrap();
        let current = alice.encrypt(id.clone(), b"new epoch".to_vec()).unwrap();
        assert_eq!(bob.process_message(id, current).unwrap().plaintext, b"new epoch");
    }

    #[test]
    fn new_account_uses_fresh_identity_without_destroying_previous_groups() {
        let old_identity = b"mx12:user:1:device:old".to_vec();
        let old = Mx12OpenMlsClient::new(old_identity.clone()).unwrap();
        let group_id = b"account-isolation-regression".to_vec();
        old.create_group(group_id.clone()).unwrap();
        let preserved = old.snapshot().unwrap();
        let new_identity = b"mx12:user:2:device:new".to_vec();
        assert!(old.set_identity(new_identity.clone()).is_err());
        let new = Mx12OpenMlsClient::new(b"pending-new-account".to_vec()).unwrap();
        new.set_identity(new_identity.clone()).unwrap();
        let package = new.generate_key_package(new_identity.clone()).unwrap();
        assert_eq!(package.proof.len(), 64);
        let restored = Mx12OpenMlsClient::restore(preserved).unwrap();
        assert_eq!(restored.credential_identity().unwrap(), old_identity);
        assert_eq!(restored.epoch(group_id).unwrap(), 0);
        assert_ne!(restored.signature_public_key().unwrap(), new.signature_public_key().unwrap());
    }

    #[test]
    fn two_devices_exchange_real_openmls_ciphertexts() {
        let alice = Mx12OpenMlsClient::new(b"mx12:user:1:device:alice".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"pending-device-identity".to_vec()).unwrap();
        bob.set_identity(b"mx12:user:2:device:bob".to_vec())
            .unwrap();
        let bob_package = bob
            .generate_key_package(b"mx12:user:2:device:bob".to_vec())
            .unwrap();
        assert_eq!(bob_package.ciphersuite, MX12_CIPHERSUITE);
        assert_eq!(bob_package.proof.len(), 64);

        let group_id = b"mx12-chat-test-group-00000001".to_vec();
        assert_eq!(alice.create_group(group_id.clone()).unwrap(), 0);
        let added = alice
            .add_member(group_id.clone(), bob_package.key_package)
            .unwrap();
        assert_eq!(added.previous_epoch, 0);
        assert_eq!(added.new_epoch, 1);
        assert_eq!(
            bob.join_from_welcome(added.welcome, added.ratchet_tree)
                .unwrap(),
            group_id
        );

        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        let bob = Mx12OpenMlsClient::restore(bob.snapshot().unwrap()).unwrap();

        let rotation = alice.stage_rotation(group_id.clone()).unwrap();
        bob.stage_rotation(group_id.clone()).unwrap();
        bob.cancel_rotation(group_id.clone()).unwrap();
        assert!(bob.pending_rotation(group_id.clone()).unwrap().is_none());
        assert_eq!(alice.epoch(group_id.clone()).unwrap(), 1);
        let alice = Mx12OpenMlsClient::restore(alice.snapshot().unwrap()).unwrap();
        assert_eq!(alice.stage_rotation(group_id.clone()).unwrap().commit, rotation.commit);
        assert_eq!(bob.process_message(group_id.clone(), rotation.commit).unwrap().kind, "commit");
        alice.complete_rotation(group_id.clone()).unwrap();
        alice.complete_rotation(group_id.clone()).unwrap();
        assert_eq!(alice.epoch(group_id.clone()).unwrap(), 2);

        let plaintext = b"real OpenMLS message from Alice".to_vec();
        let ciphertext = alice.encrypt(group_id.clone(), plaintext.clone()).unwrap();
        assert!(
            !ciphertext
                .windows(plaintext.len())
                .any(|window| window == plaintext)
        );
        let received = bob.process_message(group_id.clone(), ciphertext).unwrap();
        assert_eq!(received.kind, "application");
        assert_eq!(received.plaintext, plaintext);

        let reply = b"encrypted reply from Bob".to_vec();
        let ciphertext = bob.encrypt(group_id.clone(), reply.clone()).unwrap();
        let received = alice.process_message(group_id, ciphertext).unwrap();
        assert_eq!(received.plaintext, reply);
    }

    #[test]
    fn two_devices_exchange_post_quantum_xwing_openmls_ciphertexts() {
        let alice = Mx12OpenMlsClient::new(b"mx12:user:11:device:alice".to_vec()).unwrap();
        let bob = Mx12OpenMlsClient::new(b"mx12:user:12:device:bob".to_vec()).unwrap();
        let bob_package = bob
            .generate_key_package_with_ciphersuite(b"mx12:user:12:device:bob".to_vec(), MX12_PQ_CIPHERSUITE)
            .unwrap();
        assert_eq!(bob_package.ciphersuite, MX12_PQ_CIPHERSUITE);
        assert_eq!(bob_package.proof.len(), 64);

        let group_id = b"mx12-chat-pq-group-00000001".to_vec();
        assert_eq!(alice.create_group_with_ciphersuite(group_id.clone(), MX12_PQ_CIPHERSUITE).unwrap(), 0);
        assert_eq!(alice.group_ciphersuite(group_id.clone()).unwrap(), MX12_PQ_CIPHERSUITE);

        let added = alice.add_member(group_id.clone(), bob_package.key_package).unwrap();
        assert_eq!(bob.join_from_welcome(added.welcome, added.ratchet_tree).unwrap(), group_id);
        assert_eq!(bob.group_ciphersuite(group_id.clone()).unwrap(), MX12_PQ_CIPHERSUITE);

        let plaintext = b"post-quantum X-Wing message".to_vec();
        let ct = alice.encrypt(group_id.clone(), plaintext.clone()).unwrap();
        assert!(!ct.windows(plaintext.len()).any(|w| w == plaintext));
        let rx = bob.process_message(group_id, ct).unwrap();
        assert_eq!(rx.kind, "application");
        assert_eq!(rx.plaintext, plaintext);
    }
}
