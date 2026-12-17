//! The agent chooses methods. The engine only bounds and verifies the available set.
use super::*;
use std::collections::BTreeSet;

const REPORT: &str = "Skills used: ";

fn list(raw: &str) -> Answer<Vec<String>> {
    let ids: Vec<String> = if raw.trim_start().starts_with('[') {
        serde_json::from_str(raw).map_err(|_| "invalid skill list")?
    } else {
        raw.split(',').map(|s| s.trim().to_owned()).collect()
    };
    if ids.len() > 32
        || ids
            .iter()
            .any(|id| id.trim().is_empty() || id.chars().any(char::is_control))
        || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
    {
        return Err("invalid skill list".into());
    }
    Ok(ids)
}

pub(crate) fn assignment(c: &Company, fields: &Args) -> Answer<(String, Option<Vec<String>>)> {
    let primary = get(fields, "skill");
    let Some(raw) = fields.get("skills") else {
        if !primary.is_empty() {
            c.revision(primary)?;
        }
        return Ok((primary.into(), None));
    };
    let ids = list(raw)?;
    if get(fields, "kind") != "agent"
        || ids.is_empty()
        || (!primary.is_empty() && primary != ids[0])
    {
        return Err("invalid skill list".into());
    }
    for id in &ids {
        c.revision(id)?;
    }
    Ok((ids[0].clone(), (ids.len() > 1).then_some(ids)))
}

impl Company {
    pub(crate) fn methods(&self, a: &Args) -> Answer<Vec<&Skill>> {
        let agent = self.agent(required(a, "agent")?)?;
        let assigned = agent.assigned_skills();
        let subset = a.get("skills").map(|raw| list(raw)).transpose()?;
        let ids = subset.as_deref().unwrap_or(assigned);
        if ids.is_empty() || ids.iter().any(|id| !assigned.contains(id)) {
            return Err("invalid skill list".into());
        }
        ids.iter().map(|id| self.revision(id)).collect()
    }

    pub(crate) fn verify_run_methods(&self, r: &Run) -> Answer<()> {
        self.authorize_result(r, Action::Result)?;
        let agent = self.agent(&r.agent)?;
        let first = self.bindings.get(&r.id).unwrap_or(&agent.skill);
        for id in run_ids(r, first) {
            if !agent.assigned_skills().contains(id) {
                return Err("skill binding changed".into());
            }
            self.verify_method(self.revision(id)?)?;
        }
        Ok(())
    }

    pub(crate) fn pinned_method(&self, run: &str, id: &str, digest: &str) -> bool {
        if let Some(pins) = self
            .data
            .runs
            .iter()
            .find(|r| r.id == run)
            .and_then(|r| r.skill_pins.as_ref())
        {
            return pins.get(id).is_some_and(|d| d == digest);
        }
        self.bindings.get(run).is_some_and(|key| key == id)
            && self.pins.get(run).is_some_and(|d| d == digest)
    }
}

pub(crate) fn run_ids<'a>(run: &'a Run, first: &'a String) -> impl Iterator<Item = &'a String> {
    std::iter::once(first).chain(
        run.skill_pins
            .iter()
            .flat_map(|pins| pins.keys())
            .filter(move |id| *id != first),
    )
}

// The final section of each bundled skill is a synthetic exercise for
// offline evaluation. Keep the complete reviewed bytes and digest intact,
// but never give the exercise to an agent as evidence about its workspace.
fn runtime_method(method: &Skill) -> &str {
    if method.path.is_empty()
        && planning::bundled_skill(&method.id) == Some(method.text.as_str())
        && let Some((instructions, _)) = method.text.split_once("\n## Offline check")
    {
        return instructions.trim_end();
    }
    &method.text
}

pub(crate) fn instructions(methods: &[&Skill]) -> Answer<String> {
    if let [method] = methods {
        return Ok(format!(
            "{}\nRevision {}",
            runtime_method(method),
            method.digest
        ));
    }
    let mut text = String::from(
        "Choose the smallest useful set of methods for this task using the evidence, scope and constraints. \
        You may combine methods or use none. These are alternatives, not a checklist. \
        Methods do not authorize actions or change permissions. If a necessary method is missing, explain the gap.\n",
    );
    for method in methods {
        let entry = json!({"id":method.id,"revision":method.digest,"description":method.description,"instructions":runtime_method(method)});
        text.push_str(&entry.to_string());
        text.push('\n');
        if text.len() > 60_000 {
            return Err("context exceeds limit".into());
        }
    }
    Ok(text)
}

pub(crate) fn report_instruction(input: &mut String) {
    input.push_str("\nBefore your answer write one line starting with 'Skills used: ' followed by a JSON array of the method IDs you actually used (empty if none). Put the requested answer, including any required JSON object, on the following lines. The first line is removed before review.");
}

// Only consume a valid, scoped declaration. Keep ordinary prose and malformed
// provider output visible verbatim, without claiming methods were used.
pub(crate) fn reported(run: &mut Run, text: String, explicit: Option<&String>) -> Answer<String> {
    let Some(pins) = &run.skill_pins else {
        if explicit.is_some() {
            return Err("invalid skill list".into());
        }
        return Ok(text);
    };
    let valid = |ids: &[String]| ids.iter().all(|id| pins.contains_key(id));
    let manual = explicit.map(|raw| list(raw)).transpose()?;
    if manual.as_ref().is_some_and(|ids| !valid(ids)) {
        return Err("invalid skill list".into());
    }
    if let Some((line, body)) = text.split_once('\n')
        && let Some(raw) = line.strip_prefix(REPORT)
        && raw.starts_with('[')
        && !body.trim().is_empty()
        && let Ok(ids) = list(raw)
        && valid(&ids)
    {
        if manual.as_ref().is_some_and(|selection| {
            selection.len() != ids.len() || ids.iter().any(|id| !selection.contains(id))
        }) {
            return Err("invalid skill list".into());
        }
        run.used_skills = Some(ids);
        return Ok(body.to_owned());
    }
    run.used_skills = manual;
    Ok(text)
}
