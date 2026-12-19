//! Ephemeral substring search over an already authorized projection. Never
//! share an index across workspaces or visibility scopes. Exclusively owned
//! projections can advance with verified task, run and message deltas.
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
    free: Vec<usize>,
    grams: HashMap<[u8; 3], Vec<usize>>,
    postings: usize,
    fallback: Vec<usize>,
}

struct Field {
    text: Arc<str>,
    rows: Vec<usize>,
    keys: Option<Vec<[u8; 3]>>,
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
    #[cfg(test)]
    pub(super) fn interned(&self, text: &str) -> Arc<str> {
        Arc::clone(&self.fields[self.ids[text]].text)
    }

    // Exhaustive patterns force a decision when the serialized contract
    // grows. Feed the same nonempty scalar values as the generic JSON walker.
    pub(super) fn insert_row(&mut self, row: usize, value: &super::Row) {
        use super::{Message, Payload, Run, Task};
        let mut ids = Vec::with_capacity(14);
        match &value.payload {
            Payload::Json(json) => return self.insert(row, json),
            Payload::Task(t) => {
                let Task {
                    id,
                    title,
                    owner,
                    priority,
                    due,
                    criteria,
                    dependencies,
                    branch,
                    link,
                    collaborators,
                    status,
                } = t.as_ref();
                self.strings(
                    &mut ids,
                    [
                        id,
                        title,
                        owner,
                        priority,
                        due,
                        criteria,
                        dependencies,
                        branch,
                        link,
                        collaborators,
                        status,
                    ],
                );
            }
            Payload::Run(r) => {
                let Run {
                    id,
                    agent,
                    task,
                    runtime,
                    status,
                    input,
                    text,
                    destination,
                    fingerprint,
                    decision,
                    receipt,
                    created,
                    expires,
                    attempt,
                    skill_pins,
                    used_skills,
                    picking,
                    approval,
                } = r.as_ref();
                if let Some(goal) = picking {
                    self.strings(&mut ids, [goal]);
                }
                // Matches the wire spelling that the generic projection indexes.
                if let Some(Value::String(mode)) = approval.map(|mode| serde_json::json!(mode)) {
                    self.strings(&mut ids, [&mode]);
                }
                if let Some(pins) = skill_pins {
                    for revision in pins.values() {
                        self.strings(&mut ids, [revision]);
                    }
                }
                if let Some(used) = used_skills {
                    for id in used {
                        self.strings(&mut ids, [id]);
                    }
                }
                self.strings(
                    &mut ids,
                    [
                        id,
                        agent,
                        task,
                        runtime,
                        status,
                        input,
                        text,
                        destination,
                        fingerprint,
                        decision,
                        receipt,
                    ],
                );
                ids.push(self.intern(created.to_string()));
                ids.push(self.intern(expires.to_string()));
                ids.push(self.intern(attempt.to_string()));
            }
            Payload::Message(m) => {
                let Message {
                    id,
                    task,
                    agent,
                    text,
                    due,
                    ack,
                    sender,
                    evidence,
                    criteria,
                    parent,
                    correlation,
                    depth,
                } = m.as_ref();
                self.strings(&mut ids, [id, task, agent, text, due]);
                for value in [sender, evidence, criteria, parent, correlation]
                    .into_iter()
                    .flatten()
                {
                    self.strings(&mut ids, [value]);
                }
                if let Some(depth) = depth {
                    ids.push(self.intern(depth.to_string()));
                }
                ids.push(self.intern(ack.to_string()));
            }
        }
        self.update(row, ids);
    }

    fn strings<const N: usize>(&mut self, ids: &mut Vec<usize>, values: [&String; N]) {
        for text in values {
            if !text.is_empty() {
                ids.push(self.intern(fold(text)));
            }
        }
    }

    pub(super) fn insert(&mut self, row: usize, value: &Value) {
        let mut ids = Vec::new();
        self.visit(value, &mut ids);
        self.update(row, ids);
    }

    fn update(&mut self, row: usize, mut ids: Vec<usize>) {
        ids.sort_unstable();
        ids.dedup();
        let old = self.rows.remove(&row).unwrap_or_default();
        for &id in &ids {
            if old.binary_search(&id).is_err() {
                self.fields[id].rows.push(row);
            }
        }
        for id in old {
            if ids.binary_search(&id).is_err() {
                self.remove(row, id);
            }
        }
        self.rows.insert(row, ids);
    }

    // Task, run and message appends move later collections. Shift their numeric
    // references without re-reading their text.
    pub(super) fn make_room(&mut self, start: usize, count: usize) {
        if count == 0 {
            return;
        }
        let tail = self.rows.split_off(&start);
        if tail.is_empty() {
            return;
        }
        let affected: std::collections::HashSet<_> = tail.values().flatten().copied().collect();
        for id in affected {
            for row in &mut self.fields[id].rows {
                if *row >= start {
                    *row += count;
                }
            }
        }
        self.rows
            .extend(tail.into_iter().map(|(row, fields)| (row + count, fields)));
    }

    fn remove(&mut self, row: usize, id: usize) {
        let field = &mut self.fields[id];
        field.rows.retain(|&r| r != row);
        if !field.rows.is_empty() {
            return;
        }
        self.ids.remove(&field.text);
        if let Some(keys) = field.keys.take() {
            for key in keys {
                if let Some(list) = self.grams.get_mut(&key) {
                    if let Some(i) = list.iter().position(|&n| n == id) {
                        list.swap_remove(i);
                        self.postings -= 1;
                    }
                    if list.is_empty() {
                        self.grams.remove(&key);
                    }
                }
            }
        } else {
            self.fallback.retain(|&n| n != id);
        }
        field.text = Arc::default();
        self.free.push(id);
    }

    fn visit(&mut self, value: &Value, ids: &mut Vec<usize>) {
        let text = match value {
            Value::Object(object) => {
                for child in object.values() {
                    self.visit(child, ids);
                }
                return;
            }
            Value::Array(array) => {
                for child in array {
                    self.visit(child, ids);
                }
                return;
            }
            Value::String(s) if !s.is_empty() => fold(s),
            Value::Bool(v) => v.to_string(),
            Value::Number(v) => v.to_string(),
            Value::Null | Value::String(_) => return,
        };
        ids.push(self.intern(text));
    }

    fn intern(&mut self, text: String) -> usize {
        if let Some(&id) = self.ids.get(text.as_str()) {
            return id;
        }
        let id = self.free.pop().unwrap_or(self.fields.len());
        let text: Arc<str> = text.into();
        let keys = if text.len() > MAX_FIELD_BYTES
            || text.len().saturating_sub(2) > MAX_POSTINGS - self.postings
        {
            self.fallback.push(id);
            None
        } else {
            let mut keys = Vec::new();
            // UTF-8 byte trigrams are a necessary condition, not proof of
            // a match. Never slice a string on the resulting byte offsets.
            // Repeated phrases would otherwise hash the same grams once
            // per occurrence. A collision only evicts a hint, never a posting.
            let mut recent = [None; 256];
            for triple in text.as_bytes().windows(3) {
                let key = [triple[0], triple[1], triple[2]];
                let slot = &mut recent[usize::from(triple[0])];
                if *slot == Some(key) {
                    continue;
                }
                *slot = Some(key);
                let list = self.grams.entry(key).or_default();
                if list.last() != Some(&id) {
                    list.push(id);
                    keys.push(key);
                    self.postings += 1;
                }
            }
            Some(keys)
        };
        self.ids.insert(Arc::clone(&text), id);
        let field = Field {
            text,
            rows: Vec::new(),
            keys,
        };
        if id == self.fields.len() {
            self.fields.push(field);
        } else {
            self.fields[id] = field;
        }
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
    fn typed_history_indexes_exactly_the_rendered_scalars_and_preserves_wire_cost() {
        use super::super::{Message, Payload, Row, Run};
        let run = Run {
            id: "R-51".into(),
            agent: "role".into(),
            task: "T-1".into(),
            runtime: "offline".into(),
            status: "succeeded".into(),
            input: "Straße".into(),
            text: "結果\t\n".into(),
            destination: "Desk".into(),
            fingerprint: "digest".into(),
            decision: "pending".into(),
            receipt: "proof".into(),
            created: -56,
            expires: 123456,
            attempt: 7,
            skill_pins: None,
            used_skills: None,
            picking: None,
            approval: Some(contracts::responses::ApprovalMode::Auto),
        };
        let message = Message {
            id: "M-7".into(),
            task: "T-6".into(),
            agent: "owner".into(),
            text: "ΛΟΣ ĐIỆN %_".into(),
            due: "Soon".into(),
            ack: true,
            sender: Some("owner".into()),
            evidence: Some("Exhibit".into()),
            criteria: Some("Result".into()),
            parent: Some("M-6".into()),
            correlation: Some("M-1".into()),
            depth: Some(2),
        };
        let mut scratch = Vec::new();
        for row in [
            Row::typed("/runs", run, &mut scratch, Payload::Run).unwrap(),
            Row::typed("/messages", message, &mut scratch, Payload::Message).unwrap(),
        ] {
            let wire = row.json();
            let mut reference = Index::default();
            let mut typed = Index::default();
            reference.insert(0, &wire);
            typed.insert_row(0, &row);
            assert_eq!(typed.ids.len(), reference.ids.len());
            assert_eq!(
                row.cost,
                serde_json::to_vec(wire.as_ref()).unwrap().len() + 8
            );
            for text in reference.ids.keys() {
                assert!(typed.ids.contains_key(text), "{text}");
                assert_eq!(typed.matches(text), [0]);
            }
        }
    }

    #[test]
    fn edits_release_orphaned_values_and_reuse_slots() {
        let mut index = Index::default();
        index.insert(0, &json!(["same", "same", "old".repeat(MAX_FIELD_BYTES)]));
        index.insert(1, &json!(["same", "xyz"]));
        for i in 0..500 {
            index.insert(0, &json!(["same", format!("replacement-{i}")]));
        }
        assert!(index.fallback.is_empty());
        assert!(index.fields.len() <= 4);
        assert_eq!(index.ids.len(), 3);
        assert!(index.matches("replacement-498").is_empty());
        assert_eq!(index.matches("replacement-499"), [0]);
        assert_eq!(index.matches("same"), [0, 1]);
        assert_eq!(
            index.grams.values().map(Vec::len).sum::<usize>(),
            index.postings
        );
        index.insert(0, &Value::Null);
        index.insert(1, &Value::Null);
        assert_eq!(index.postings, 0);
        assert!(index.ids.is_empty() && index.grams.is_empty());
    }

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
