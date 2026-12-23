#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    FileOrganization,
    ImageProcessing,
    MediaProcessing,
    DuplicateDetection,
    OperationHistory,
    AiServices,
    OnlineServices,
}

pub trait FeatureAccess {
    fn is_allowed(&self, feature: Feature) -> bool;
}

#[derive(Debug, Default)]
pub struct FreeFirstRelease;

impl FeatureAccess for FreeFirstRelease {
    fn is_allowed(&self, feature: Feature) -> bool {
        !matches!(feature, Feature::AiServices | Feature::OnlineServices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_release_features_do_not_require_activation() {
        let access = FreeFirstRelease;
        assert!(access.is_allowed(Feature::FileOrganization));
        assert!(access.is_allowed(Feature::MediaProcessing));
        assert!(!access.is_allowed(Feature::OnlineServices));
    }
}
