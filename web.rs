mod mls;
use mls::Mx12OpenMlsClient;
use serde::Serialize;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct WasmMlsClient {
    inner: Arc<Mx12OpenMlsClient>,
}

#[derive(Serialize)]
struct KeyPkgJs {
    key_package: Vec<u8>,
    proof: Vec<u8>,
    ciphersuite: u16,
}

#[derive(Serialize)]
struct AddResJs {
    commit: Vec<u8>,
    welcome: Vec<u8>,
    ratchet_tree: Vec<u8>,
    new_epoch: u64,
}

#[derive(Serialize)]
struct ProcMsgJs {
    kind: String,
    plaintext: Vec<u8>,
    epoch: u64,
}

fn jserr(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

#[wasm_bindgen]
impl WasmMlsClient {
    #[wasm_bindgen(constructor)]
    pub fn new(identity: &[u8]) -> Result<WasmMlsClient, JsValue> {
        let inner = Mx12OpenMlsClient::new(identity.to_vec()).map_err(jserr)?;
        Ok(Self { inner })
    }

    pub fn restore(snapshot: &[u8]) -> Result<WasmMlsClient, JsValue> {
        let inner = Mx12OpenMlsClient::restore(snapshot.to_vec()).map_err(jserr)?;
        Ok(Self { inner })
    }

    pub fn snapshot(&self) -> Result<Vec<u8>, JsValue> {
        self.inner.snapshot().map_err(jserr)
    }

    pub fn signature_public_key(&self) -> Result<Vec<u8>, JsValue> {
        self.inner.signature_public_key().map_err(jserr)
    }

    pub fn credential_identity(&self) -> Result<Vec<u8>, JsValue> {
        self.inner.credential_identity().map_err(jserr)
    }

    pub fn set_identity(&self, identity: &[u8]) -> Result<(), JsValue> {
        self.inner.set_identity(identity.to_vec()).map_err(jserr)
    }

    pub fn generate_key_package(
        &self,
        identity: &[u8],
        ciphersuite: u16,
    ) -> Result<String, JsValue> {
        let kp = self
            .inner
            .generate_key_package_with_ciphersuite(identity.to_vec(), ciphersuite)
            .map_err(jserr)?;
        serde_json::to_string(&KeyPkgJs {
            key_package: kp.key_package,
            proof: kp.proof,
            ciphersuite: kp.ciphersuite,
        })
        .map_err(jserr)
    }

    pub fn create_group(&self, group_id: &[u8], ciphersuite: u16) -> Result<u64, JsValue> {
        self.inner
            .create_group_with_ciphersuite(group_id.to_vec(), ciphersuite)
            .map_err(jserr)
    }

    pub fn add_member(&self, group_id: &[u8], key_package: &[u8]) -> Result<String, JsValue> {
        let res = self
            .inner
            .add_member(group_id.to_vec(), key_package.to_vec())
            .map_err(jserr)?;
        serde_json::to_string(&AddResJs {
            commit: res.commit,
            welcome: res.welcome,
            ratchet_tree: res.ratchet_tree,
            new_epoch: res.new_epoch,
        })
        .map_err(jserr)
    }

    pub fn join_from_welcome(
        &self,
        welcome: &[u8],
        ratchet_tree: &[u8],
    ) -> Result<Vec<u8>, JsValue> {
        self.inner
            .join_from_welcome(welcome.to_vec(), ratchet_tree.to_vec())
            .map_err(jserr)
    }

    pub fn has_rotation(&self, group_id: &[u8]) -> Result<bool, JsValue> {
        Ok(self
            .inner
            .pending_rotation(group_id.to_vec())
            .map_err(jserr)?
            .is_some())
    }

    pub fn stage_rotation(&self, group_id: &[u8]) -> Result<String, JsValue> {
        let res = self
            .inner
            .stage_rotation(group_id.to_vec())
            .map_err(jserr)?;
        serde_json::to_string(&serde_json::json!({"commit":res.commit, "epoch":res.previous_epoch, "new_epoch":res.new_epoch})).map_err(jserr)
    }

    pub fn complete_rotation(&self, group_id: &[u8]) -> Result<(), JsValue> {
        self.inner
            .complete_rotation(group_id.to_vec())
            .map_err(jserr)
    }

    pub fn cancel_rotation(&self, group_id: &[u8]) -> Result<(), JsValue> {
        self.inner.cancel_rotation(group_id.to_vec()).map_err(jserr)
    }

    pub fn encrypt(&self, group_id: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, JsValue> {
        self.inner
            .encrypt(group_id.to_vec(), plaintext.to_vec())
            .map_err(jserr)
    }

    pub fn process_message(&self, group_id: &[u8], serialized: &[u8]) -> Result<String, JsValue> {
        let res = self
            .inner
            .process_message(group_id.to_vec(), serialized.to_vec())
            .map_err(jserr)?;
        serde_json::to_string(&ProcMsgJs {
            kind: res.kind,
            plaintext: res.plaintext,
            epoch: res.epoch,
        })
        .map_err(jserr)
    }

    pub fn epoch(&self, group_id: &[u8]) -> Result<u64, JsValue> {
        self.inner.epoch(group_id.to_vec()).map_err(jserr)
    }
}
