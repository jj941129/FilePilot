use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseStatus {
    Active,
    Expired,
    Revoked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicensePayload {
    pub license_id: String,
    pub device_digest: String,
    pub features: Vec<String>,
    pub issued_unix: i64,
    pub expires_unix: Option<i64>,
    pub schema_version: u32,
    pub status: LicenseStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedLicense {
    pub payload: LicensePayload,
    pub signature: String,
    pub algorithm: String,
}

pub trait LicenseVerifier {
    type Error;

    fn verify(
        &self,
        license: &SignedLicense,
        device_digest: &str,
        now_unix: i64,
    ) -> Result<(), Self::Error>;
}

pub trait ActivationClient {
    type Error;

    fn activate(
        &self,
        activation_code: &str,
        device_digest: &str,
    ) -> Result<SignedLicense, Self::Error>;
}
