#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRequest {
    pub service_name: String,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceResponse {
    pub payload: Vec<u8>,
}

pub trait ServiceGateway {
    type Error;

    fn send(&self, request: ServiceRequest) -> Result<ServiceResponse, Self::Error>;
}

#[derive(Debug, Default)]
pub struct OfflineServiceGateway;

impl ServiceGateway for OfflineServiceGateway {
    type Error = &'static str;

    fn send(&self, _request: ServiceRequest) -> Result<ServiceResponse, Self::Error> {
        Err("online services are disabled in the first release")
    }
}
