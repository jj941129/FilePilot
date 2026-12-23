#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DataSharingConsent {
    pub allow_metadata: bool,
    pub allow_content: bool,
}

#[derive(Debug, Clone)]
pub struct RuleProposalRequest {
    pub prompt: String,
    pub file_names: Vec<String>,
    pub consent: DataSharingConsent,
}

#[derive(Debug, Clone)]
pub struct RuleProposal {
    pub serialized_rule: String,
    pub requires_user_confirmation: bool,
}

pub trait AiGateway {
    type Error;

    fn propose_rule(&self, request: RuleProposalRequest) -> Result<RuleProposal, Self::Error>;
}

#[derive(Debug, Default)]
pub struct DisabledAiGateway;

impl AiGateway for DisabledAiGateway {
    type Error = &'static str;

    fn propose_rule(&self, _request: RuleProposalRequest) -> Result<RuleProposal, Self::Error> {
        Err("AI services are disabled")
    }
}
