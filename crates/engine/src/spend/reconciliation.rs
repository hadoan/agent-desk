//! Match an owner-supplied statement against existing liabilities. Only
//! exact, final amounts can lift a hold. Missing lines have no effect.
use super::*;
use crate::{digest, memory};
use contracts::responses::{BillingMatch, BillingReview};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Statement {
    workspace: String,
    currency: String,
    rows: Vec<Line>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    reference: String,
    run: String,
    agent: String,
    month: String,
    actual: String,
}

fn opaque_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
        && !memory::contains_credential(s)
}

impl Ledger {
    pub(crate) fn match_statement(
        &self,
        w: &str,
        version: i64,
        raw: &str,
    ) -> Answer<BillingReview> {
        const INVALID: &str = "invalid billing statement";
        if raw.len() > 65536 {
            return Err("request too large".into());
        }
        let input: Statement = serde_json::from_str(raw).map_err(|_| INVALID)?;
        if input.workspace != w
            || !self.configured()
            || input.currency != self.currency
            || !(1..=100).contains(&input.rows.len())
        {
            return Err(INVALID.into());
        }
        let refs: BTreeMap<_, _> = self
            .entries
            .iter()
            .filter_map(|(id, e)| e.reference_hash.as_ref().map(|hash| (hash, id)))
            .collect();
        let mut runs = BTreeSet::new();
        let mut references = BTreeSet::new();
        let mut total = 0u128;
        let mut rows = Vec::new();
        for line in input.rows {
            if !opaque_id(&line.reference)
                || !opaque_id(&line.run)
                || !opaque_id(&line.agent)
                || !runs.insert(line.run.clone())
                || !references.insert(line.reference.clone())
            {
                return Err(INVALID.into());
            }
            let entry = self.entries.get(&line.run).ok_or("unknown reservation")?;
            let actual = amount(&line.actual).map_err(|_| INVALID)?;
            let key = digest(&line.reference);
            if entry.agent != line.agent
                || entry.month != line.month
                || refs.get(&key).is_some_and(|id| **id != line.run)
            {
                return Err("reservation key conflict".into());
            }
            let already_matched = match entry.charge {
                Charge::Unknown | Charge::Reserved if entry.reference_hash.is_none() => false,
                Charge::Settled(n)
                    if n == actual && entry.reference_hash.as_ref() == Some(&key) =>
                {
                    true
                }
                _ => return Err("reservation key conflict".into()),
            };
            total += u128::from(actual);
            rows.push(BillingMatch {
                reference: line.reference,
                run: line.run,
                agent: line.agent,
                month: line.month,
                bound: entry.bound.to_string(),
                actual: actual.to_string(),
                exceeded_bound: actual > entry.bound,
                already_matched,
            });
        }
        let fingerprint =
            digest(json!(["billing-v1", w, version, self.currency, rows]).to_string());
        Ok(BillingReview {
            workspace: w.into(),
            currency: self.currency.clone(),
            fingerprint,
            total: total.to_string(),
            rows,
        })
    }

    pub(crate) fn reconcile(&mut self, review: &BillingReview) -> Answer<bool> {
        let mut changed = false;
        for row in review.rows.iter().filter(|row| !row.already_matched) {
            let fields = Args::from([("run".into(), row.run.clone())]);
            self.update(&fields, Charge::Settled(amount(&row.actual)?))?;
            self.entries
                .get_mut(&row.run)
                .ok_or("unknown reservation")?
                .reference_hash = Some(digest(&row.reference));
            changed = true;
        }
        Ok(changed)
    }
}
