use std::{future::Future, pin::Pin};

use serde::{Serialize, de::DeserializeOwned};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: Method, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    pub fn post_json(url: impl Into<String>, body: &impl Serialize) -> Result<Self, NetError> {
        let bytes = serde_json::to_vec(body).map_err(|e| NetError::Decode(e.to_string()))?;
        Ok(Self {
            body: bytes,
            ..Self::new(Method::Post, url)
        }
        .header("content-type", "application/json"))
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn text(&self) -> Result<&str, NetError> {
        std::str::from_utf8(&self.body).map_err(|e| NetError::Decode(e.to_string()))
    }

    pub fn json<T: DeserializeOwned>(&self) -> Result<T, NetError> {
        serde_json::from_slice(&self.body).map_err(|e| NetError::Decode(e.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    #[error("offline: {0}")]
    Offline(String),
    #[error("refused: {0}")]
    Refused(String),
    #[error("decode: {0}")]
    Decode(String),
    #[error("http {}", .0.status)]
    Http(HttpFailure),
}

impl NetError {
    pub fn http(status: u16, retry_after: Option<u64>, message: Option<String>) -> Self {
        NetError::Http(HttpFailure {
            status,
            retry_after,
            message,
            reason: None,
        })
    }

    pub fn as_http(&self) -> Option<&HttpFailure> {
        match self {
            NetError::Http(h) => Some(h),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpFailure {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub message: Option<String>,
    pub reason: Option<String>,
}

pub type NetFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, NetError>> + 'a>>;

pub trait Transport {
    fn send(&self, request: Request) -> NetFuture<'_, Response>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_match_case_insensitively() {
        let res = Response {
            status: 204,
            headers: vec![("X-Eq-Session".into(), "s".into())],
            body: Vec::new(),
        };
        assert_eq!(res.header("x-eq-session"), Some("s"));
        assert_eq!(res.header("missing"), None);
        assert!(res.ok());
    }

    #[test]
    fn post_json_sets_body_and_content_type() {
        let req = Request::post_json("https://easyquran.fyi/x", &serde_json::json!({"a": 1}))
            .unwrap()
            .header("x-csrf-token", "t");
        assert_eq!(req.method, Method::Post);
        assert_eq!(req.body, br#"{"a":1}"#);
        assert_eq!(
            req.headers[0],
            ("content-type".into(), "application/json".into())
        );
        assert_eq!(req.headers.len(), 2);
    }
}
