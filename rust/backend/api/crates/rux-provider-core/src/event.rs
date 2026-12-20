#[derive(Debug, Clone)]
pub struct WebhookEvent {
    pub provider: String,
    pub payload: Vec<u8>,
    pub headers: http::HeaderMap,
    pub query: Option<String>,
}
