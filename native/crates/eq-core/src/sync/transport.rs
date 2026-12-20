use serde_json::Value;

use crate::net::NetFuture;

pub trait SyncPost {
    fn post_json(&self, path: &str, body: Value) -> NetFuture<'_, Value>;
}

pub trait SyncGet {
    fn get_json(&self, path: &str) -> NetFuture<'_, Value>;
}
