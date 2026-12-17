//! Note lifecycle and explicit, offline extractive summaries.
use crate::{Answer, Args, Company, Note, digest, get, live, required};
use contracts::Action;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod credentials;
pub(crate) use credentials::contains_credential;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Retention {
    days: u32,
    pub until: i64,
}

fn retention(args: &Args, time: i64) -> Answer<Option<Retention>> {
    match get(args, "retention_days") {
        "" | "0" => Ok(None),
        value => {
            let days = value
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=3650).contains(n))
                .ok_or("retention must be 1 to 3650 days")?;
            let until = time
                .checked_add(i64::from(days) * 86400)
                .ok_or("invalid retention date")?;
            Ok(Some(Retention { days, until }))
        }
    }
}

fn pin(args: &Args) -> Answer<bool> {
    match get(args, "pinned") {
        "true" => Ok(true),
        "false" | "" => Ok(false),
        _ => Err("invalid pin".into()),
    }
}

pub(crate) const MASK: &str = "[redacted credential]";

pub(crate) fn sensitive_note(note: &Note) -> bool {
    [
        &note.id,
        &note.text,
        &note.source,
        &note.confidence,
        &note.scope,
        &note.status,
    ]
    .iter()
    .any(|s| contains_credential(s) || s.as_str() == MASK)
}

pub(crate) fn mask_field(field: &mut String) {
    if contains_credential(field) {
        *field = MASK.into();
    }
}

fn quoted(value: &str) -> String {
    value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Company {
    pub(crate) fn needs_knowledge_mask(&self) -> bool {
        self.data
            .notes
            .iter()
            .chain(&self.history)
            .any(sensitive_note)
            || self.skill_checks.iter().any(|c| c.sensitive())
            || self.note_versions.keys().any(|id| contains_credential(id))
            || self
                .review_dates
                .iter()
                .any(|(id, date)| contains_credential(id) || contains_credential(date))
            || self.retention.keys().any(|id| contains_credential(id))
            || self
                .context_notes
                .values()
                .any(|refs| refs.keys().any(|id| contains_credential(id)))
    }

    // Apply only to disposable projections. Persisting a projection in place
    // would silently rewrite the owner's original notes and review evidence.
    pub(crate) fn mask_knowledge_view(&mut self) {
        for note in self.data.notes.iter_mut().chain(&mut self.history) {
            for field in [
                &mut note.text,
                &mut note.source,
                &mut note.confidence,
                &mut note.scope,
                &mut note.status,
            ] {
                mask_field(field);
            }
        }
        // A sensitive identifier cannot safely be used as an editable key.
        // Omit those records and their indexes rather than merging aliases.
        self.data.notes.retain(|n| !contains_credential(&n.id));
        self.history.retain(|n| !contains_credential(&n.id));
        self.note_versions.retain(|id, _| !contains_credential(id));
        self.review_dates.retain(|id, _| !contains_credential(id));
        for date in self.review_dates.values_mut() {
            mask_field(date);
        }
        self.retention.retain(|id, _| !contains_credential(id));
        self.context_notes
            .retain(|_, refs| !refs.keys().any(|id| contains_credential(id)));
        for check in &mut self.skill_checks {
            check.mask_example();
        }
    }

    fn note_version(&self, id: &str) -> u32 {
        self.note_versions.get(id).copied().unwrap_or_default()
    }

    fn check_version(&self, id: &str, a: &Args) -> Answer<()> {
        let current = self.note_version(id);
        if (a.contains_key("version") || current != 0) && get(a, "version") != current.to_string() {
            return Err("note changed, refresh before editing".into());
        }
        Ok(())
    }

    fn invalidate_note(&mut self, id: &str) -> Answer<u32> {
        self.invalidate_notes(&BTreeSet::from([id.to_owned()]))?;
        Ok(self.note_version(id))
    }

    // A single scheduler tick may expire many notes. Advance every revision
    // once, then invalidate their dependent runs in one pass over history.
    fn invalidate_notes(&mut self, ids: &BTreeSet<String>) -> Answer<()> {
        for id in ids {
            let version = self.note_versions.entry(id.clone()).or_default();
            *version = version.checked_add(1).ok_or("note revision exhausted")?;
        }
        for run in &mut self.data.runs {
            if live(run)
                && self
                    .context_notes
                    .get(&run.id)
                    .is_some_and(|notes| notes.keys().any(|key| ids.contains(key)))
            {
                run.status = if run.status == "supervising" {
                    "needs_reconciliation"
                } else {
                    "cancelled"
                }
                .into();
            }
        }
        Ok(())
    }

    pub(crate) fn archive_due_notes(&mut self, time: i64) -> Answer<bool> {
        let due = self
            .data
            .notes
            .iter()
            .filter(|n| {
                matches!(n.status.as_str(), "active" | "proposed") && self.note_due(&n.id, time)
            })
            .map(|n| n.id.clone())
            .collect::<BTreeSet<_>>();
        if due.is_empty() {
            return Ok(false);
        }
        self.invalidate_notes(&due)?;
        for note in &mut self.data.notes {
            if due.contains(&note.id) {
                self.history.push(note.clone());
                note.status = "archived".into();
            }
        }
        Ok(true)
    }

    pub fn check_removal(&self, a: &Args) -> Answer<()> {
        let id = required(a, "id")?;
        if required(a, "confirm")? != id || !self.data.notes.iter().any(|n| n.id == id) {
            return Err("confirm the current note ID".into());
        }
        required(a, "version")?;
        self.check_version(id, a)
    }

    pub fn remove_note(&mut self, a: &Args) -> Answer<()> {
        self.check_removal(a)?;
        let id = required(a, "id")?;
        self.invalidate_note(id)?;
        self.history.retain(|n| n.id != id);
        self.data.notes.retain(|n| n.id != id);
        self.review_dates.remove(id);
        self.retention.remove(id);
        Ok(())
    }

    pub fn change_memory(&mut self, action: Action, a: &Args, time: i64) -> Answer {
        let id = required(a, "id")?;
        let existing = self.data.notes.iter().position(|n| n.id == id);
        if existing.is_none()
            && (id.len() > 96 || id.trim() != id || id.chars().any(char::is_control))
        {
            return Err("invalid note ID".into());
        }
        self.check_version(id, a)?;
        if action == Action::NotePin {
            let index = existing.ok_or("unknown note")?;
            required(a, "pinned")?;
            let pinned = pin(a)?;
            if self.data.notes[index].pinned != pinned {
                self.invalidate_note(id)?;
                self.history.push(self.data.notes[index].clone());
                self.data.notes[index].pinned = pinned;
            }
            return Ok(json!({"ok":true,"version":self.note_version(id)}));
        }
        let scope = required(a, "scope")?;
        if !matches!(scope, "private" | "shared") && self.agent(scope)?.kind != "agent" {
            return Err("select a role in this workspace".into());
        }
        let note = if action == Action::NotePropose {
            let summary = self.summary(a, time)?;
            if existing.is_some() || summary["digest"] != required(a, "digest")? {
                return Err("preview changed or note ID already used".into());
            }
            Note {
                id: id.into(),
                scope: scope.into(),
                status: "proposed".into(),
                text: summary["text"].as_str().ok_or("invalid summary")?.into(),
                source: summary["source"].as_str().ok_or("invalid summary")?.into(),
                confidence: "low".into(),
                pinned: false,
            }
        } else {
            if !matches!(get(a, "status"), "active" | "proposed" | "archived") {
                return Err("invalid note status".into());
            }
            Note {
                id: id.into(),
                scope: scope.into(),
                status: get(a, "status").into(),
                text: required(a, "text")?.into(),
                source: get(a, "source").into(),
                confidence: get(a, "confidence").into(),
                pinned: pin(a)?,
            }
        };
        if note.text.len() > 8192 || note.source.len() > 512 || note.confidence.len() > 64 {
            return Err("note exceeds context limit".into());
        }
        if sensitive_note(&note) {
            return Err("remove credentials before saving".into());
        }
        let date = match get(a, "review_date") {
            "" => None,
            value => Some(
                chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
                    .map_err(|_| "invalid review date")?
                    .to_string(),
            ),
        };
        let rule = if a.contains_key("retention_days") {
            retention(a, time)?
        } else {
            self.retention.get(id).copied()
        };
        let revision = self.invalidate_note(id)?;
        if let Some(i) = existing {
            self.history.push(self.data.notes.remove(i))
        }
        self.review_dates.remove(id);
        if let Some(date) = date {
            self.review_dates.insert(id.into(), date);
        }
        self.retention.remove(id);
        if let Some(rule) = rule {
            self.retention.insert(id.into(), rule);
        }
        self.data.notes.push(note);
        Ok(json!({"ok":true,"id":id,"version":revision}))
    }

    pub fn summary(&self, args: &Args, time: i64) -> Answer {
        let scope = required(args, "scope")?;
        let mut selected = self
            .data
            .notes
            .iter()
            .rev()
            .filter(|n| {
                n.scope == scope
                    && n.status == "active"
                    && !sensitive_note(n)
                    && !self.note_due(&n.id, time)
                    && !n.source.starts_with("Extracts · ")
            })
            .collect::<Vec<_>>();
        selected.sort_by_key(|n| !n.pinned);
        let mut source = String::from("Extracts · ");
        let mut lines = vec![];
        for n in selected.into_iter().take(8) {
            let reference = format!("{}@{}", n.id, self.note_version(&n.id));
            if source.len() + reference.len() + 2 > 512 {
                break;
            }
            if !lines.is_empty() {
                source.push_str(", ")
            }
            source.push_str(&reference);
            let line = n
                .text
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default();
            let mut excerpt = line.chars().take(224).collect::<String>();
            if line.len() > excerpt.len() {
                excerpt.push('…')
            }
            lines.push(format!("• {excerpt}"));
        }
        if lines.is_empty() {
            return Err("No active notes in this scope".into());
        }
        let text = lines.join("\n");
        let hash =
            digest(json!(["memory-summary-v1", self.workspace, scope, source, text]).to_string());
        Ok(json!({"scope":scope,"source":source,"text":text,"digest":hash}))
    }

    pub fn export_memory(&self, a: &Args) -> Answer {
        let scope = required(a, "scope")?;
        let notes = self
            .data
            .notes
            .iter()
            .filter(|n| n.scope == scope)
            .collect::<Vec<_>>();
        let result=match get(a,"format"){
            ""|"json"=>Value::Array(notes.iter().map(|n|{
                let mut row=json!(n);
                row["version"]=json!(self.note_version(&n.id));
                row["review_date"]=json!(self.review_dates.get(&n.id));
                row["retention"]=json!(self.retention.get(&n.id));
                row
            }).collect()),
            "markdown"=>json!(notes.iter().enumerate().map(|(i,n)|{
                let meta=format!("ID {} · v{}\nScope {}\nSource {}\nConfidence {}\nStatus {}\nPinned {}\nReview date {}\nArchive at (UTC seconds) {}",
                    n.id,self.note_version(&n.id),n.scope,n.source,n.confidence,n.status,n.pinned,
                    self.review_dates.get(&n.id).map_or("—",String::as_str),
                    self.retention.get(&n.id).map_or_else(||"—".into(),|r|r.until.to_string()));
                format!("## Note {}\n\n{}\n\n{}",i+1,quoted(&meta),quoted(&n.text))
            }).collect::<Vec<_>>().join("\n\n")),
            _=>return Err("select json or markdown".into()),
        };
        if result.to_string().len() > 8 * 1024 * 1024 {
            return Err("memory export exceeds 8 MiB".into());
        }
        Ok(result)
    }
}
