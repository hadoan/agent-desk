//! Owner-only working copies. A card never mutates its source or grants authority.
use super::*;
use contracts::responses::{HandoffCard, HandoffQueue};

mod compose;

fn status(value: &str) -> Answer<&str> {
    match value {
        "pending" | "ready" | "hold" | "skipped" | "posted" => Ok(value),
        _ => Err("invalid handoff status".into()),
    }
}

impl Company {
    pub fn handoff_url(&self, args: &Args) -> Answer<reqwest::Url> {
        let card = self
            .handoffs
            .get(required(args, "id")?)
            .ok_or("unknown handoff")?;
        if required(args, "revision")? != card.revision.to_string() {
            return Err("stale version".into());
        }
        let raw = match required(args, "field")? {
            "compose" => {
                return compose::target(card)
                    .map(|(_, url)| url)
                    .ok_or_else(|| "invalid handoff composer".into());
            }
            "destination" => card.destination.as_str(),
            "reference" => card.reference.split_whitespace().next().unwrap_or_default(),
            "permalink" => card
                .posted
                .as_ref()
                .map(|p| p.permalink.as_str())
                .unwrap_or_default(),
            _ => return Err("invalid handoff link".into()),
        };
        adapters::browser::https(raw)
    }

    pub fn handoff_queue(&self, args: &Args) -> Answer {
        let filter = args.get("status").map(|v| status(v)).transpose()?;
        let offset = args
            .get("offset")
            .map(|v| v.parse::<usize>())
            .transpose()
            .map_err(|_| "invalid handoff offset")?
            .unwrap_or_default();
        let mut cards: Vec<_> = self
            .handoffs
            .values()
            .filter(|card| args.get("id").is_none_or(|id| id == &card.id))
            .filter(|card| filter.is_none_or(|s| card.status == s))
            .collect();
        cards.sort_by_key(|card| (std::cmp::Reverse(card.updated), &card.id));
        let total = cards.len() as u32;
        let items: Vec<_> = cards.into_iter().skip(offset).take(20).cloned().collect();
        let composers = items
            .iter()
            .filter_map(|card| {
                compose::target(card).map(|(kind, _)| (card.id.clone(), kind.to_owned()))
            })
            .collect();
        Ok(json!(HandoffQueue {
            total,
            items,
            composers
        }))
    }

    pub fn review_card(&mut self, action: Action, args: &Args, time: i64) -> Answer {
        let mut card = if action == Action::HandoffsCreate {
            let run = args
                .get("run")
                .map(|id| {
                    self.data
                        .runs
                        .iter()
                        .find(|r| r.id == *id && r.status == "succeeded")
                        .ok_or("select a successful run")
                })
                .transpose()?;
            if args
                .get("fingerprint")
                .is_some_and(|pin| run.is_none_or(|r| &r.fingerprint != pin))
            {
                return Err("stale handoff source".into());
            }
            HandoffCard {
                posted: None,
                id: uid(),
                revision: 1,
                title: String::new(),
                text: run.map(|r| r.text.clone()).unwrap_or_default(),
                destination: run.map(|r| r.destination.clone()).unwrap_or_default(),
                reference: String::new(),
                reason: String::new(),
                status: "pending".into(),
                run: get(args, "run").into(),
                agent: run.map(|r| r.agent.clone()).unwrap_or_default(),
                fingerprint: run.map(|r| r.fingerprint.clone()).unwrap_or_default(),
                updated: time,
            }
        } else {
            let mut card = self
                .handoffs
                .get(required(args, "id")?)
                .ok_or("unknown handoff")?
                .clone();
            if required(args, "revision")? != card.revision.to_string() || card.posted.is_some() {
                return Err("stale version".into());
            }
            card.revision = card
                .revision
                .checked_add(1)
                .ok_or("handoff revision limit")?;
            card.updated = time;
            card
        };
        if action == Action::HandoffsReport {
            let report = self.report_manual_post(&card, args, time)?;
            card.status = "posted".into();
            card.posted = Some(report);
            let result = json!(card);
            self.handoffs.insert(card.id.clone(), card);
            return Ok(result);
        }
        let mut changed = false;
        for (key, value, max) in [
            ("title", &mut card.title, 256),
            ("text", &mut card.text, 16384),
            ("destination", &mut card.destination, 2048),
            ("reference", &mut card.reference, 2048),
            ("reason", &mut card.reason, 2048),
        ] {
            if let Some(next) = args.get(key)
                && next != value
            {
                value.clone_from(next);
                changed = true;
            }
            if value.len() > max || value.contains('\0') || memory::contains_credential(value) {
                return Err(format!("invalid handoff {key}"));
            }
        }
        if card.title.trim().is_empty() || card.text.trim().is_empty() {
            return Err("handoff needs a title and draft".into());
        }
        if let Some(next) = args.get("status") {
            if next == "posted" {
                return Err("invalid handoff status".into());
            }
            card.status = status(next)?.into();
        } else if changed {
            card.status = "pending".into();
        } else {
            return Err("no handoff change".into());
        }
        if matches!(card.status.as_str(), "hold" | "skipped") && card.reason.trim().is_empty() {
            return Err("add a reason to hold or skip a handoff".into());
        }
        if card.status == "ready" && card.destination.trim().is_empty() {
            return Err("add a destination before marking ready".into());
        }
        let result = json!(card);
        self.handoffs.insert(card.id.clone(), card);
        Ok(result)
    }
}
