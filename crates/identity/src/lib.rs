#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineIdentity {
    pub schema_version: u32,
    pub device_digest: String,
    pub device_key_reference: Option<String>,
}

pub trait MachineIdentityProvider {
    type Error;

    fn load_or_create(&self) -> Result<MachineIdentity, Self::Error>;
}
