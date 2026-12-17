//! Owner-visible accounting from persisted provider attempts. No network or ledger writes.
use super::*;
use contracts::responses::{UsageReport, UsageRow};
use execution::Attempt;

// Standard USD cents per million tokens, including five-minute cache writes.
// https://platform.claude.com/docs/en/about-claude/pricing
// Match known IDs only. No fallback rate for subscriptions or compatible servers.
fn rates(model: &str) -> Option<[u128; 4]> {
    Some(match model {
        "claude-haiku-4-5" | "claude-haiku-4-5-20251001" => [100, 500, 125, 10],
        "claude-sonnet-4-6"
        | "claude-sonnet-4-5"
        | "claude-sonnet-4-5-20250929"
        | "claude-sonnet-4-20250514" => [300, 1500, 375, 30],
        "claude-opus-4-8"
        | "claude-opus-4-7"
        | "claude-opus-4-6"
        | "claude-opus-4-5"
        | "claude-opus-4-5-20251101" => [500, 2500, 625, 50],
        "claude-sonnet-5-5" => [200, 1000, 250, 10],
        "claude-sonnet-5" => [200, 1000, 250, 20],
        _ => return None,
    })
}

#[derive(Default)]
pub(super) struct Counts {
    requests: u32,
    incomplete: u32,
    counts: [u128; 4],
    priced: u32,
    cost: u128,
}
impl Counts {
    pub(super) fn record(&mut self, a: &Attempt, provider: &str, model: &str) {
        self.requests += 1;
        let values = [a.input_tokens, a.output_tokens, a.cache_write, a.cache_read];
        for (sum, n) in self.counts.iter_mut().zip(values) {
            *sum += u128::from(n.unwrap_or_default());
        }
        let api = provider == "anthropic";
        if a.input_tokens.is_none() || a.output_tokens.is_none() || (api && values.contains(&None))
        {
            self.incomplete += 1;
        } else if api && let Some(prices) = rates(model) {
            self.priced += 1;
            for (count, rate) in values.into_iter().zip(prices) {
                self.cost += u128::from(count.unwrap()) * rate;
            }
        }
    }
    pub(super) fn row(self, label: String) -> UsageRow {
        let [input, output, write, read] = self.counts;
        UsageRow {
            label,
            requests: self.requests,
            incomplete: self.incomplete,
            input: input.to_string(),
            output: output.to_string(),
            cache_write: write.to_string(),
            cache_read: read.to_string(),
            tokens: self.counts.iter().sum::<u128>().to_string(),
            priced: self.priced,
            estimated_usd: (self.priced > 0)
                .then(|| format!("{}.{:08}", self.cost / 100_000_000, self.cost % 100_000_000)),
        }
    }
}

pub(super) fn report(state: &Company, args: &Args, now: i64) -> Answer {
    let group = get(args, "group");
    let calendar = matches!(group, "day" | "week" | "month");
    if !calendar && !matches!(group, "" | "provider" | "model" | "agent" | "task") {
        return Err("unsupported usage group".into());
    }
    let start = match get(args, "days") {
        "" | "all" => i64::MIN,
        days @ ("7" | "30" | "90") => {
            (now.div_euclid(86400) + 1 - days.parse::<i64>().map_err(err)?) * 86400
        }
        _ => return Err("unsupported usage period".into()),
    };
    let runs = state
        .data
        .runs
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect::<BTreeMap<_, _>>();
    let mut groups = BTreeMap::<String, Counts>::new();
    let mut total = Counts::default();
    for a in &state.attempts {
        if a.started < start || a.started > now {
            continue;
        }
        let Some((provider, model)) = a.runtime.split_once(" / ") else {
            continue;
        };
        if !matches!(
            provider,
            "anthropic" | "codex" | "lm-studio" | "ollama" | "llama-cpp" | "vllm"
        ) {
            continue;
        }
        let label = match group {
            "model" => a.runtime.clone(),
            "agent" | "task" => runs
                .get(a.run.0.as_str())
                .map(|r| {
                    if group == "agent" {
                        r.agent.clone()
                    } else {
                        r.task.clone()
                    }
                })
                .unwrap_or_default(),
            "day" | "week" | "month" => chrono::DateTime::from_timestamp(a.started, 0)
                .ok_or("invalid attempt time")?
                .format(match group {
                    "day" => "%Y-%m-%d",
                    "week" => "%G-W%V",
                    _ => "%Y-%m",
                })
                .to_string(),
            _ => provider.to_owned(),
        };
        total.record(a, provider, model);
        groups.entry(label).or_default().record(a, provider, model);
    }
    let mut rows = groups.into_iter().collect::<Vec<_>>();
    if calendar {
        rows.reverse();
    } else {
        rows.sort_by_key(|(_, c)| std::cmp::Reverse(c.counts.iter().sum::<u128>()));
    }
    let omitted = rows.len().saturating_sub(100) as u32;
    let rows = rows
        .into_iter()
        .take(100)
        .map(|(label, c)| c.row(label))
        .collect();
    Ok(json!(UsageReport {
        total: total.row(String::new()),
        rows,
        omitted
    }))
}
