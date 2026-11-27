//! Contract shared by source-profile inspection and report persistence.
use crate::ValidationError;
use serde_json::Value;

pub fn validate(analysis: &Value, pages: Option<u32>) -> Result<(), ValidationError> {
    if analysis["schemaVersion"] != 1
        || analysis["profile"] != "org.jrip.source-color-profiles-v1"
        || analysis["automaticSelection"] != false
        || analysis["outputIntentIsInputProfile"] != false
        || !matches!(
            analysis["status"].as_str(),
            Some("DECLARATIONS_INSPECTED" | "INCOMPLETE")
        )
        || !analysis["profiles"]
            .as_array()
            .is_some_and(|profiles| profiles.len() <= 64)
    {
        return Err(ValidationError("invalid_source_profile_analysis"));
    }
    crate::pages::validate_page_profile_declarations(analysis, pages)
}
