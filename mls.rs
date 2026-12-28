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

#[derive(Debug, thiserror::Error)]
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

#[derive(Clone, Debug)]
pub struct KeyPackageUpload {
    pub key_package: Vec<u8>,
    pub proof: Vec<u8>,
    pub ciphersuite: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AddMemberResult {
    pub commit: Vec<u8>,
    pub welcome: Vec<u8>,
    pub ratchet_tree: Vec<u8>,
    pub previous_epoch: u64,
    pub new_epoch: u64,
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

pub struct Mx12OpenMlsClient {
    state: Mutex<ClientState>,
}

impl Mx12OpenMlsClient {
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
            rotations: state
                .rotations
                .iter()
                .map(|(id, value)| (id.clone(), value.clone()))
                .collect(),
            recoveries: state
                .recoveries
                .iter()
                .map(|(id, value)| (id.clone(), value.clone()))
                .collect(),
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
        if state.recoveries.contains_key(&group_id) {
            return Err(Mx12MlsError::InvalidInput);
        }
        if let Some(existing) = state.rotations.get(&group_id) {
            return Ok(existing.clone());
        }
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
        let bundle = group
            .self_update(provider, signer, LeafNodeParameters::default())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let result = RotationCommit {
            commit: bundle
                .commit()
                .tls_serialize_detached()
                .map_err(|_| Mx12MlsError::CryptoFailure)?,
            previous_epoch,
            new_epoch: previous_epoch + 1,
        };
        state.rotations.insert(group_id, result.clone());
        Ok(result)
    }

    pub fn pending_rotation(
        &self,
        group_id: Vec<u8>,
    ) -> Result<Option<RotationCommit>, Mx12MlsError> {
        Ok(self.lock()?.rotations.get(&group_id).cloned())
    }

    pub fn complete_rotation(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.rotations.contains_key(&group_id) {
            return Ok(());
        }
        let ClientState {
            provider, groups, ..
        } = &mut *state;
        groups
            .get_mut(&group_id)
            .ok_or(Mx12MlsError::GroupNotFound)?
            .merge_pending_commit(provider)
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        state.rotations.remove(&group_id);
        Ok(())
    }

    /// Only call after a definite rejection (not an HTTP timeout).
    pub fn cancel_rotation(&self, group_id: Vec<u8>) -> Result<(), Mx12MlsError> {
        let mut state = self.lock()?;
        if !state.rotations.contains_key(&group_id) {
            return Ok(());
        }
        let ClientState {
            provider, groups, ..
        } = &mut *state;
        groups
            .get_mut(&group_id)
            .ok_or(Mx12MlsError::GroupNotFound)?
            .clear_pending_commit(provider.storage())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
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
        let capabilities =
            Capabilities::new(None, Some(&[CIPHERSUITE, PQ_CIPHERSUITE]), None, None, None);
        let bundle = KeyPackage::builder()
            .leaf_node_capabilities(capabilities)
            .build(cs, &state.provider, &state.signer, state.credential.clone())
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let key_package = bundle
            .key_package()
            .tls_serialize_detached()
            .map_err(|_| Mx12MlsError::CryptoFailure)?;
        let proof_payload = key_package_proof_payload_for_ciphersuite(
            &device_credential_identity,
            &key_package,
            cs_code,
        )?;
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

    pub fn create_group_with_ciphersuite(
        &self,
        group_id: Vec<u8>,
        ciphersuite: u16,
    ) -> Result<u64, Mx12MlsError> {
        let (_, cs) = resolve_ciphersuite(ciphersuite)?;
        if group_id.len() < 16 || group_id.len() > 255 {
            return Err(Mx12MlsError::InvalidInput);
        }
        let mut state = self.lock()?;
        if state.groups.contains_key(&group_id) {
            return Ok(state.groups[&group_id].epoch().as_u64());
        }
        let capabilities =
            Capabilities::new(None, Some(&[CIPHERSUITE, PQ_CIPHERSUITE]), None, None, None);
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
        let ratchet_tree = if serialized_ratchet_tree.is_empty() {
            None
        } else {
            Some(
                RatchetTreeIn::tls_deserialize_exact(&serialized_ratchet_tree)
                    .map_err(|_| Mx12MlsError::InvalidInput)?,
            )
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
        if state.recoveries.contains_key(&group_id) {
            return Err(Mx12MlsError::InvalidInput);
        }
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
        if state.recoveries.contains_key(&group_id)
            && message.content_type() != ContentType::Application
        {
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

fn key_package_proof_payload_for_ciphersuite(
    identity: &[u8],
    key_package: &[u8],
    ciphersuite: u16,
) -> Result<Vec<u8>, Mx12MlsError> {
    let identity_len = u16::try_from(identity.len()).map_err(|_| Mx12MlsError::InvalidInput)?;
    let mut output = b"MX12-MLS-KeyPackage-v1\0".to_vec();
    output.extend_from_slice(&identity_len.to_be_bytes());
    output.extend_from_slice(identity);
    output.extend_from_slice(&ciphersuite.to_be_bytes());
    output.extend_from_slice(&Sha256::digest(key_package));
    Ok(output)
}
