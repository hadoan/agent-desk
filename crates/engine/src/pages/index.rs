//! Ephemeral substring search over an already authorized projection. Never
//! share an index across workspaces, visibility scopes or snapshot versions.
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

// Limit the auxiliary postings, not the searchable content. Long fields and
// values beyond the budget still participate in exact substring verification.
const MAX_FIELD_BYTES: usize = 8 * 1024;
const MAX_POSTINGS: usize = 256 * 1024;

#[derive(Default)]
pub(super) struct Index {
    rows: BTreeMap<usize, Vec<usize>>,
    ids: HashMap<Arc<str>, usize>,
    fields: Vec<Field>,
    grams: HashMap<[u8; 3], Vec<usize>>,
    postings: usize,
    fallback: Vec<usize>,
}

struct Field {
    text: Arc<str>,
    rows: Vec<usize>,
}

fn fold(value: &str) -> String {
    if value.is_ascii() {
        return value.to_ascii_lowercase();
    }
    // Per-character lowercase avoids context-dependent final sigma breaking
    // partial words. Also fold final sigma and both cases of sharp S.
    let mut result = String::with_capacity(value.len());
    for c in value.chars().flat_map(char::to_lowercase) {
        match c {
            'ς' => result.push('σ'),
            'ß' => result.push_str("ss"),
            _ => result.push(c),
        }
    }
    result
}

impl Index {
    pub(super) fn insert(&mut self, row: usize, value: &Value) {
        if let Some(old) = self.rows.remove(&row) {
            for id in old {
                self.fields[id].rows.retain(|&r| r != row);
            }
        }
        let mut ids = Vec::new();
        self.visit(row, value, &mut ids);
        self.rows.insert(row, ids);
    }

    fn visit(&mut self, row: usize, value: &Value, ids: &mut Vec<usize>) {
        let text = match value {
            Value::Object(object) => {
                for child in object.values() {
                    self.visit(row, child, ids);
                }
                return;
            }
            Value::Array(array) => {
                for child in array {
                    self.visit(row, child, ids);
                }
                return;
            }
            Value::String(s) if !s.is_empty() => fold(s),
            Value::Bool(v) => v.to_string(),
            Value::Number(v) => v.to_string(),
            Value::Null | Value::String(_) => return,
        };
        let id = self.intern(text);
        let rows = &mut self.fields[id].rows;
        if rows.last() != Some(&row) {
            rows.push(row);
            ids.push(id);
        }
    }

    fn intern(&mut self, text: String) -> usize {
        if let Some(&id) = self.ids.get(text.as_str()) {
            return id;
        }
        let id = self.fields.len();
        let text: Arc<str> = text.into();
        if text.len() > MAX_FIELD_BYTES
            || text.len().saturating_sub(2) > MAX_POSTINGS - self.postings
        {
            self.fallback.push(id);
        } else {
            // UTF-8 byte trigrams are a necessary condition, not proof of
            // a match. Never slice a string on the resulting byte offsets.
            let mut last = None;
            for triple in text.as_bytes().windows(3) {
                let key = [triple[0], triple[1], triple[2]];
                if last == Some(key) {
                    continue;
                }
                last = Some(key);
                let list = self.grams.entry(key).or_default();
                if list.last() != Some(&id) {
                    list.push(id);
                    self.postings += 1;
                }
            }
        }
        self.ids.insert(Arc::clone(&text), id);
        self.fields.push(Field {
            text,
            rows: Vec::new(),
        });
        id
    }

    pub(super) fn matches(&self, query: &str) -> Vec<usize> {
        if query.is_empty() {
            return self.rows.keys().copied().collect();
        }
        let needle = fold(query);
        let mut matches = Vec::new();
        let mut verify = |field: &Field| {
            if !field.rows.is_empty() && field.text.contains(&needle) {
                matches.extend_from_slice(&field.rows);
            }
        };
        if needle.len() < 3 {
            self.fields.iter().for_each(verify);
        } else {
            // Start with the rarest necessary trigram. A missing gram rules
            // out indexed values only. Always check the fallback separately.
            let mut candidates: Option<&[usize]> = None;
            for key in needle.as_bytes().windows(3) {
                let Some(list) = self.grams.get(key) else {
                    candidates = Some(&[]);
                    break;
                };
                if candidates.is_none_or(|old| list.len() < old.len()) {
                    candidates = Some(list);
                }
            }
            for &id in candidates.unwrap_or_default().iter().chain(&self.fallback) {
                verify(&self.fields[id]);
            }
        }
        matches.sort_unstable();
        matches.dedup();
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_substrings_of_values_only_in_stable_row_order() {
        let mut index = Index::default();
        index.insert(
            81,
            &json!({"neverSearchKeys": {"parts": ["ab", "cd", "ABC", "BCD"]}}),
        );
        index.insert(
            3,
            &json!(["abcD", {"duplicate":"ABCD","count":42,"done":true}]),
        );
        index.insert(19, &Value::Null);
        index.insert(7, &json!({}));
        assert_eq!(index.matches(""), [3, 7, 19, 81]);
        assert!(index.matches("neverSearchKeys").is_empty());
        assert!(index.matches("null").is_empty());
        assert_eq!(index.matches("ABCD"), [3]);
        assert_eq!(index.matches("bc"), [3, 81]);
        assert_eq!(index.matches("B"), [3, 81]);
        assert_eq!(index.matches("42"), [3]);
        assert_eq!(index.matches("TRUE"), [3]);
        index.insert(3, &json!("replacement"));
        assert_eq!(index.matches("bc"), [81]);
        assert_eq!(index.matches("REPLACE"), [3]);
    }

    #[test]
    fn folded_unicode_and_literal_punctuation() {
        let mut index = Index::default();
        index.insert(
            2,
            &json!("Straße Hà Nội Αθήνα ΚΌΣΜΟΣ 🪴東京 a.b* 100%_ [x] \"quote\""),
        );
        index.insert(1, &json!("STRASSE|Straße|STRAẞE"));
        assert_eq!(index.matches("straSSe"), [1, 2]);
        for needle in [
            "À NỘ",
            "ΑΘΉ",
            "ΚΌΣΜΟΣ",
            "ος",
            "Ό",
            "🪴東",
            "京",
            ".b*",
            "100%_",
            "[x]",
            "\"",
            " ",
        ] {
            assert_eq!(index.matches(needle), [2], "{needle}");
        }
        assert!(index.matches("a.b.*").is_empty());
        assert!(index.matches("100%_  ").is_empty());
    }

    #[test]
    fn missing_postings_never_hide_long_or_unindexed_values() {
        let mut index = Index::default();
        let long = format!("{}UniqueSuffix", "🪴".repeat(MAX_FIELD_BYTES / 4));
        index.insert(9, &json!(long));
        index.insert(5, &json!("Suffix"));
        assert_eq!(index.matches("suffix"), [5, 9]);
        assert_eq!(index.matches("uniqueSu"), [9]);
        assert_eq!(index.matches("🪴U"), [9]);
        assert_eq!(index.matches(&long), [9]);
        // Reach the posting budget with distinct fields without allocating
        // a huge synthetic document or bypassing the normal insertion path.
        for n in 0..1000 {
            let text = (0..256)
                .map(|k| format!("{n:03}-{k:03} "))
                .collect::<String>();
            index.insert(100 + n, &Value::String(text));
        }
        assert!(index.postings <= MAX_POSTINGS);
        assert!(index.fallback.len() > 1);
        assert_eq!(index.matches("999-255"), [1099]);
        assert_eq!(index.matches("000-255"), [100]);
    }

    #[test]
    fn ten_thousand_tasks_share_repeated_values_and_postings() {
        let mut index = Index::default();
        let mut task = json!({"title":"x".repeat(1750), "status":"pending", "id":""});
        for row in (0..10_000).rev() {
            task["id"] = Value::String(format!("task-{row:04}"));
            index.insert(row, &task);
        }
        assert_eq!(index.fields.len(), 10_002);
        assert_eq!(index.grams[b"xxx"].len(), 1);
        assert!(index.fallback.is_empty());
        assert_eq!(index.matches("TASK-0917"), [917]);
        assert_eq!(index.matches("xxx"), (0..10_000).collect::<Vec<_>>());
        assert!(index.matches(&"x".repeat(1751)).is_empty());
    }
}
