use std::collections::HashSet;

use serde_json::{Value, json};

pub fn adopt(mine: &mut Value, guest: &mut Value, keys: &HashSet<String>) {
    for key in keys {
        let Some(text) = take(guest, "notes", key) else {
            continue;
        };
        let meta = take(guest, "meta", key);
        put(mine, "notes", key, text);
        if let Some(meta) = meta {
            put(mine, "meta", key, meta);
        }
    }
}

fn take(envelope: &mut Value, section: &str, key: &str) -> Option<Value> {
    envelope.get_mut(section)?.as_object_mut()?.remove(key)
}

fn put(envelope: &mut Value, section: &str, key: &str, value: Value) {
    let Some(root) = envelope.as_object_mut() else {
        return;
    };
    let slot = root.entry(section).or_insert_with(|| json!({}));
    if let Some(entries) = slot.as_object_mut() {
        entries.insert(key.to_owned(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_notes_typed_before_the_account_bound_move_into_it() {
        let mut mine = json!({ "v": 1, "notes": { "1:1": "account" }, "meta": {} });
        let mut guest = json!({
            "v": 1,
            "notes": { "2:2": "typed early", "3:3": "guest" },
            "meta": { "2:2": { "updatedAt": 5 } },
        });
        adopt(&mut mine, &mut guest, &HashSet::from(["2:2".to_owned()]));
        assert_eq!(
            mine["notes"],
            json!({ "1:1": "account", "2:2": "typed early" })
        );
        assert_eq!(mine["meta"]["2:2"]["updatedAt"], 5);
        assert_eq!(guest["notes"], json!({ "3:3": "guest" }));
    }
}
