use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitAppealPayload {
    pub token: String,
    pub statement: String,
}
