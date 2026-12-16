//! A workspace's single-currency, integer minor-unit accounting ledger.
//! Mutations join the caller's versioned workspace save. A reservation is an
//! accounting hold only. It never authorizes or invokes a provider.
mod reconciliation;
use crate::{Answer, Args, get, required};
use contracts::Action;
pub(crate) use reconciliation::Statement;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
pub struct Ledger {
    currency: String,
    workspace: Option<Limits>,
    roles: BTreeMap<String, Limits>,
    entries: BTreeMap<String, Entry>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Limits {
    monthly: u64,
    per_run: u64,
    alert_percent: u8,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
enum Charge {
    Reserved,
    Unknown,
    Settled(u64),
    Released(String),
}

#[derive(Serialize, Deserialize)]
struct Entry {
    agent: String,
    bound: u64,
    month: String,
    charge: Charge,
    // Preserve the deduplication key without copying statement identifiers
    // or raw billing data into activity, snapshots or exports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference_hash: Option<String>,
}

impl Entry {
    fn receipt(&self, run: &str, currency: &str) -> Value {
        let status = match self.charge {
            Charge::Reserved => "reserved",
            Charge::Unknown => "unknown",
            Charge::Settled(_) => "settled",
            Charge::Released(_) => "released",
        };
        let actual = match self.charge {
            Charge::Settled(amount) => Some(amount.to_string()),
            _ => None,
        };
        json!({
            "run":run,"agent":self.agent,"month":self.month,"status":status,
            "currency":currency,"bound":self.bound.to_string(),"actual":actual,
            "exceeded_bound":matches!(self.charge,Charge::Settled(n) if n>self.bound)
        })
    }
}

#[derive(Default)]
struct Totals {
    known: u128,
    held: u128,
    unknown: u64,
    breach: bool,
}

impl Totals {
    fn include(&mut self, entry: &Entry, month: &str) {
        match entry.charge {
            Charge::Settled(actual) if entry.month == month => {
                self.known += u128::from(actual);
                self.breach |= actual > entry.bound;
            }
            // Until reconciled, an outstanding liability consumes capacity
            // across every rollover. Settled spend belongs to its origin month.
            Charge::Reserved | Charge::Unknown => {
                self.held += u128::from(entry.bound);
                self.unknown += u64::from(entry.charge == Charge::Unknown);
            }
            _ => {}
        }
    }

    fn remaining(&self, limits: Limits) -> u128 {
        u128::from(limits.monthly).saturating_sub(self.known + self.held)
    }

    fn accepts(&self, limits: Limits, bound: u64) -> bool {
        !self.breach && bound <= limits.per_run && u128::from(bound) <= self.remaining(limits)
    }

    fn view(&self, limits: Limits) -> Value {
        let alert = (self.known + self.held) * 100
            >= u128::from(limits.monthly) * u128::from(limits.alert_percent);
        json!({
            "monthly":limits.monthly.to_string(),
            "per_run":limits.per_run.to_string(),
            "alert_percent":limits.alert_percent,
            "alert":alert||self.breach,
            "known":self.known.to_string(),
            "spent":(self.unknown==0).then(||self.known.to_string()),
            "unknown":self.unknown.to_string(),
            "held":self.held.to_string(),
            "remaining":self.remaining(limits).to_string(),
            "exceeded_bound":self.breach,
            "paused":!self.accepts(limits,1)
        })
    }
}

fn month(time: i64) -> Answer<String> {
    chrono::DateTime::from_timestamp(time, 0)
        .map(|at| at.format("%Y-%m").to_string())
        .ok_or("invalid ledger time".into())
}

fn amount(raw: &str) -> Answer<u64> {
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err("integer minor units required".into());
    }
    raw.parse().map_err(|_| "invalid amount".into())
}

fn identifier<'a>(args: &'a Args, key: &str) -> Answer<&'a str> {
    let value = required(args, key)?;
    if value.len() > 128 || value.trim() != value || value.chars().any(char::is_control) {
        return Err(format!("invalid {key}"));
    }
    Ok(value)
}

impl Ledger {
    // Only for the read-only projection of an owner window. Preserve the
    // original keys so a role lookup overlapping an active charge counts once.
    pub(crate) fn load_window_entries(
        &mut self,
        entries: Vec<(String, String)>,
        role: Option<(&str, String)>,
    ) -> Answer<()> {
        for (key, raw) in entries {
            self.entries
                .insert(key, serde_json::from_str(&raw).map_err(crate::err)?);
        }
        if let Some((agent, raw)) = role {
            self.roles.insert(
                agent.to_owned(),
                serde_json::from_str(&raw).map_err(crate::err)?,
            );
        }
        Ok(())
    }

    pub fn configured(&self) -> bool {
        self.workspace.is_some()
    }

    fn require_currency(&self, args: &Args) -> Answer<()> {
        if self.workspace.is_none() || required(args, "currency")? != self.currency {
            return Err("unconfigured or mismatched currency".into());
        }
        Ok(())
    }

    fn configure(&mut self, args: &Args) -> Answer<()> {
        let currency = required(args, "currency")?;
        if !matches!(currency, "USD" | "EUR" | "GBP" | "VND")
            || (!self.currency.is_empty() && self.currency != currency)
        {
            return Err("unsupported or mismatched currency".into());
        }
        let limits = Limits {
            monthly: amount(required(args, "monthly")?)?,
            per_run: amount(required(args, "per_run")?)?,
            alert_percent: args
                .get("alert_percent")
                .map_or(Ok(80), |a| a.parse::<u8>())
                .map_err(|_| "invalid alert threshold")?,
        };
        if limits.per_run > limits.monthly || !(1..=100).contains(&limits.alert_percent) {
            return Err("invalid limits or alert threshold".into());
        }
        if !get(args, "agent").is_empty() {
            self.require_currency(args)?;
            let agent = identifier(args, "agent")?;
            self.roles.insert(agent.to_owned(), limits);
        } else {
            self.workspace = Some(limits);
            self.currency = currency.into();
        }
        Ok(())
    }

    fn reserve(&mut self, args: &Args, month: &str) -> Answer {
        self.require_currency(args)?;
        let run = identifier(args, "run")?;
        let agent = identifier(args, "agent")?;
        let bound = amount(required(args, "bound")?)?;
        if bound == 0 {
            return Err("positive verified upper bound required".into());
        }
        if let Some(existing) = self.entries.get(run) {
            if existing.agent != agent || existing.bound != bound {
                return Err("reservation key conflict".into());
            }
            return Ok(existing.receipt(run, &self.currency));
        }
        let mut workspace = Totals::default();
        let mut role = Totals::default();
        for item in self.entries.values() {
            workspace.include(item, month);
            if item.agent == agent {
                role.include(item, month)
            }
        }
        if !workspace.accepts(self.workspace.ok_or("configure spending first")?, bound)
            || self
                .roles
                .get(agent)
                .is_some_and(|limits| !role.accepts(*limits, bound))
        {
            return Err("spend limit reached or upper bound breached".into());
        }
        let entry = Entry {
            agent: agent.into(),
            month: month.into(),
            bound,
            charge: Charge::Reserved,
            reference_hash: None,
        };
        let receipt = entry.receipt(run, &self.currency);
        self.entries.insert(run.to_owned(), entry);
        Ok(receipt)
    }

    fn update(&mut self, args: &Args, charge: Charge) -> Answer {
        let run = identifier(args, "run")?;
        let entry = self.entries.get_mut(run).ok_or("unknown reservation")?;
        if entry.charge != charge {
            if !matches!(
                (&entry.charge, &charge),
                (Charge::Reserved, _) | (Charge::Unknown, Charge::Settled(_))
            ) {
                return Err("reservation finalized or awaiting billing evidence".into());
            }
            entry.charge = charge;
        }
        Ok(entry.receipt(run, &self.currency))
    }

    pub fn apply(&mut self, action: Action, args: &Args, time: i64) -> Answer {
        let fields: &[&str] = match action {
            Action::SpendConfig => &["currency", "monthly", "per_run", "alert_percent", "agent"],
            Action::SpendReserve => &["run", "agent", "currency", "bound"],
            Action::SpendSettle => &["run", "currency", "actual"],
            Action::SpendRelease => &["run", "reason"],
            Action::SpendEntry => &["run"],
            Action::SpendView => &[],
            _ => return Err("unknown spend action".into()),
        };
        if args.keys().any(|k| !fields.contains(&k.as_str())) {
            return Err("unsupported spend fields".into());
        }
        match action {
            Action::SpendConfig => {
                month(time)?;
                self.configure(args)?;
                Ok(self.view(time))
            }
            Action::SpendReserve => self.reserve(args, &month(time)?),
            Action::SpendSettle => {
                self.require_currency(args)?;
                let charge = match get(args, "actual") {
                    "unknown" => Charge::Unknown,
                    actual => Charge::Settled(amount(actual)?),
                };
                self.update(args, charge)
            }
            Action::SpendRelease => {
                let reason = identifier(args, "reason")?;
                self.update(args, Charge::Released(reason.into()))
            }
            Action::SpendEntry => self.entry(required(args, "run")?),
            _ => Ok(self.view(time)),
        }
    }

    pub fn entry(&self, run: &str) -> Answer {
        self.entries
            .get(run)
            .map(|e| e.receipt(run, &self.currency))
            .ok_or("unknown reservation".into())
    }

    pub fn view(&self, time: i64) -> Value {
        let Ok(current) = month(time) else {
            return json!({"paused":true,"error":"invalid time"});
        };
        let Some(limits) = self.workspace else {
            return json!({"configured":false,"paused":true,"month":current});
        };
        let mut workspace = Totals::default();
        let mut agents: BTreeMap<&str, Totals> = self
            .roles
            .keys()
            .map(|k| (k.as_str(), Totals::default()))
            .collect();
        for entry in self.entries.values() {
            workspace.include(entry, &current);
            agents
                .entry(&entry.agent)
                .or_default()
                .include(entry, &current);
        }
        let roles = agents
            .into_iter()
            .map(|(id, totals)| {
                let role = self.roles.get(id).copied().unwrap_or(limits);
                let mut view = totals.view(role);
                view["paused"] = json!(!workspace.accepts(limits, 1) || !totals.accepts(role, 1));
                view["effective_remaining"] = json!(
                    totals
                        .remaining(role)
                        .min(workspace.remaining(limits))
                        .to_string()
                );
                view["effective_per_run"] = json!(limits.per_run.min(role.per_run).to_string());
                (id, view)
            })
            .collect::<BTreeMap<_, _>>();
        json!({
            "month":current,
            "configured":true,
            "currency":self.currency,
            "paused":!workspace.accepts(limits,1),
            "workspace":workspace.view(limits),
            "roles":roles
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FEBRUARY: i64 = 31 * 86400;
    fn fields(items: &[(&str, &str)]) -> Args {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn policy(monthly: &str, per_run: &str) -> Args {
        fields(&[
            ("currency", "EUR"),
            ("monthly", monthly),
            ("per_run", per_run),
        ])
    }
    fn hold(run: &str, agent: &str, bound: &str) -> Args {
        fields(&[
            ("currency", "EUR"),
            ("run", run),
            ("agent", agent),
            ("bound", bound),
        ])
    }
    fn bill(run: &str, actual: &str) -> Args {
        fields(&[("currency", "EUR"), ("run", run), ("actual", actual)])
    }
    fn configured() -> Ledger {
        let mut ledger = Ledger::default();
        ledger
            .apply(Action::SpendConfig, &policy("100", "80"), 0)
            .unwrap();
        ledger
    }

    #[test]
    fn role_and_workspace_have_independent_ceilings() {
        let mut ledger = configured();
        let mut role = policy("60", "40");
        role.insert("agent".into(), "cpo".into());
        ledger.apply(Action::SpendConfig, &role, 0).unwrap();
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("a", "cpo", "41"), 0)
                .is_err()
        );
        ledger
            .apply(Action::SpendReserve, &hold("a", "cpo", "40"), 0)
            .unwrap();
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("b", "cpo", "21"), 0)
                .is_err()
        );
        ledger
            .apply(Action::SpendReserve, &hold("b", "cpo", "20"), 0)
            .unwrap();
        assert_eq!(ledger.view(0)["roles"]["cpo"]["paused"], true);
        assert_eq!(ledger.view(0)["workspace"]["alert"], false);
        ledger
            .apply(Action::SpendReserve, &hold("c", "cto", "20"), 0)
            .unwrap();
        assert_eq!(ledger.view(0)["workspace"]["alert"], true);
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("d", "cto", "21"), 0)
                .is_err()
        );
        ledger
            .apply(Action::SpendReserve, &hold("d", "cto", "20"), 0)
            .unwrap();
        assert_eq!(ledger.view(0)["paused"], true);
    }

    #[test]
    fn unknown_liability_survives_restart_rollover_and_replay() {
        let mut ledger = configured();
        let reservation = hold("a", "cto", "80");
        let first = ledger.apply(Action::SpendReserve, &reservation, 0).unwrap();
        assert_eq!(
            ledger.apply(Action::SpendReserve, &reservation, 0).unwrap(),
            first
        );
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("a", "cpo", "80"), 0)
                .is_err()
        );
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("a", "cto", "30"), 0)
                .is_err()
        );
        ledger
            .apply(Action::SpendSettle, &bill("a", "unknown"), 0)
            .unwrap();
        let mut restored: Ledger =
            serde_json::from_slice(&serde_json::to_vec(&ledger).unwrap()).unwrap();
        let next = restored.view(FEBRUARY);
        assert_eq!(next["month"], "1970-02");
        assert!(next["workspace"]["spent"].is_null());
        assert_eq!(next["workspace"]["remaining"], "20");
        assert!(
            restored
                .apply(
                    Action::SpendRelease,
                    &fields(&[("run", "a"), ("reason", "unused")]),
                    FEBRUARY
                )
                .is_err()
        );
        let known = restored
            .apply(Action::SpendSettle, &bill("a", "30"), FEBRUARY)
            .unwrap();
        assert_eq!(
            known,
            restored
                .apply(Action::SpendSettle, &bill("a", "30"), FEBRUARY)
                .unwrap()
        );
        assert_eq!(restored.view(0)["workspace"]["spent"], "30");
        assert_eq!(restored.view(FEBRUARY)["workspace"]["remaining"], "100");
        assert_eq!(
            restored
                .apply(Action::SpendReserve, &reservation, FEBRUARY)
                .unwrap()["status"],
            "settled"
        );
        assert!(
            restored
                .apply(Action::SpendSettle, &bill("a", "20"), FEBRUARY)
                .is_err()
        );
    }

    #[test]
    fn unused_release_is_terminal_and_idempotent() {
        let mut ledger = configured();
        ledger
            .apply(Action::SpendReserve, &hold("a", "cto", "70"), 0)
            .unwrap();
        let release = fields(&[("run", "a"), ("reason", "unused")]);
        let result = ledger.apply(Action::SpendRelease, &release, 0).unwrap();
        assert_eq!(
            ledger.apply(Action::SpendRelease, &release, 0).unwrap(),
            result
        );
        assert_eq!(ledger.view(0)["workspace"]["held"], "0");
        assert!(
            ledger
                .apply(Action::SpendSettle, &bill("a", "30"), 0)
                .is_err()
        );
    }

    #[test]
    fn refuse_unbounded_or_mixed_charges_and_account_for_overage() {
        let mut ledger = Ledger::default();
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("a", "cto", "20"), 0)
                .is_err()
        );
        ledger
            .apply(Action::SpendConfig, &policy("100", "80"), 0)
            .unwrap();
        for invalid in ["0", "-1", "unknown", "2.25", "81", "18446744073709551616"] {
            assert!(
                ledger
                    .apply(Action::SpendReserve, &hold("a", "cto", invalid), 0)
                    .is_err()
            );
        }
        let mut foreign = hold("a", "cto", "20");
        foreign.insert("currency".into(), "USD".into());
        assert!(ledger.apply(Action::SpendReserve, &foreign, 0).is_err());
        ledger
            .apply(Action::SpendReserve, &hold("a", "cto", "20"), 0)
            .unwrap();
        ledger
            .apply(Action::SpendSettle, &bill("a", "21"), 0)
            .unwrap();
        assert_eq!(ledger.view(0)["workspace"]["spent"], "21");
        assert!(
            ledger
                .apply(Action::SpendReserve, &hold("b", "cto", "1"), 0)
                .is_err()
        );
        assert_eq!(ledger.view(FEBRUARY)["paused"], false);
    }

    #[tokio::test]
    async fn concurrent_sqlite_holds_cannot_oversubscribe() {
        let root = tempfile::tempdir().unwrap();
        let desk = crate::Desk::at(root.path().to_owned(), || 12345)
            .await
            .unwrap();
        let request = |action: Action, args: Args| contracts::Request {
            workspace: "trial".into(),
            action: action.name().into(),
            args,
        };
        desk.call(request(Action::Init, fields(&[("template", "solo")])))
            .await
            .unwrap();
        desk.call(request(Action::SpendConfig, policy("100", "80")))
            .await
            .unwrap();
        let (first, second) = tokio::join!(
            desk.call(request(Action::SpendReserve, hold("one", "cto", "70"))),
            desk.call(request(Action::SpendReserve, hold("two", "cpo", "70")))
        );
        assert_ne!(first.is_ok(), second.is_ok());
        let view = desk
            .call(request(Action::SpendView, Args::new()))
            .await
            .unwrap();
        assert_eq!(view["workspace"]["held"], "70");
    }
}
