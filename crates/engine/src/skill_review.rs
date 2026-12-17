//! Local instruction checks and explicit human outcome assessments.
use super::*;
use contracts::responses::SkillEvaluation;
use serde::{Deserialize, Serialize};

// A reviewed revision must remain byte-exact. Reject the export instead
// of silently rewriting signed content or invalidating a package digest.
pub(crate) fn check_export(value: &str) -> Answer<()> {
    if memory::contains_credential(value) {
        return Err("credential detected in skill export".into());
    }
    Ok(())
}

pub(crate) fn check_archive(package: &adapters::skills::Package) -> Answer<()> {
    check_export(&package.name)?;
    for (name, bytes) in &package.files {
        check_export(name)?;
        // Also detect ASCII markers embedded in non-UTF-8 assets.
        check_export(&String::from_utf8_lossy(bytes))?;
        // An ASCII marker in a UTF-16 asset always includes zero bytes.
        // Check both byte orders even without a BOM. Keep all decoding
        // temporary so an accepted package still exports the original bytes.
        if bytes.contains(&0) {
            for decode in [u16::from_le_bytes, u16::from_be_bytes] {
                let units = bytes.chunks_exact(2).map(|p| decode([p[0], p[1]]));
                let text: String = char::decode_utf16(units)
                    .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
                    .collect();
                check_export(&text)?;
            }
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct Check {
    id: String,
    digest: String,
    run: String,
    base: String,
    input: String,
    expected: String,
    passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evaluation: Option<SkillEvaluation>,
}

impl Check {
    pub(crate) fn sensitive(&self) -> bool {
        [&self.input, &self.expected]
            .into_iter()
            .chain(self.outcome.iter())
            .chain(self.evaluation.iter().flat_map(|e| [&e.output, &e.reason]))
            .any(|s| memory::contains_credential(s) || s.as_str() == memory::MASK)
    }

    pub(crate) fn mask_example(&mut self) {
        memory::mask_field(&mut self.input);
        memory::mask_field(&mut self.expected);
        if let Some(outcome) = &mut self.outcome {
            memory::mask_field(outcome);
        }
        if let Some(e) = &mut self.evaluation {
            memory::mask_field(&mut e.output);
            memory::mask_field(&mut e.reason);
        }
    }

    fn fingerprint(&self, evidence: &SkillEvaluation) -> String {
        digest(
            json!([
                "operator-v1",
                self.id,
                self.digest,
                self.base,
                self.run,
                self.input,
                self.expected,
                self.outcome,
                evidence.output,
                evidence.reason,
                evidence.passed
            ])
            .to_string(),
        )
    }
}

fn sanitized(a: &Args, key: &str, limit: usize) -> Answer<String> {
    let value = required(a, key)?;
    if value.len() > limit
        || value == memory::MASK
        || memory::contains_credential(value)
        || adapters::runtime::import(value).is_err()
    {
        return Err("use a short sanitized example and expected instruction".into());
    }
    Ok(value.into())
}

fn matches_body(text: &str, expected: &str) -> bool {
    let mut lines = text.lines();
    if lines
        .next()
        .is_some_and(|s| s.trim_start_matches('\u{feff}').trim() == "---")
    {
        for line in lines.by_ref() {
            if line.trim() == "---" {
                return lines
                    .collect::<Vec<_>>()
                    .join("\n")
                    .contains(&expected.replace("\r\n", "\n"));
            }
        }
        return false;
    }
    text.contains(expected)
}
fn example(a: &Args) -> Answer<(&str, &str)> {
    let input = required(a, "input")?;
    let expected = required(a, "expected")?;
    if input.len() > 2048
        || expected.len() > 512
        || [input, expected].iter().any(|x| {
            *x == memory::MASK
                || memory::contains_credential(x)
                || adapters::runtime::import(x).is_err()
        })
    {
        return Err("use a short sanitized example and expected instruction".into());
    }
    Ok((input, expected))
}
impl Company {
    pub fn selected_skill(&self, a: &Args) -> Answer<&Skill> {
        let id = required(a, "id")?;
        if !a.contains_key("digest") {
            return self.revision(id);
        }
        let hash = required(a, "digest")?;
        self.data
            .skills
            .iter()
            .find(|x| x.id == id && x.digest == hash)
            .ok_or("unknown revision".into())
    }
    pub fn skill_test(&self, a: &Args) -> Answer {
        let skill = self.selected_skill(a)?;
        let (input, expected) = example(a)?;
        Ok(
            json!({"mode":"Literal instruction check. No inference.","matched":matches_body(&skill.text,expected),"input":input,"expected":expected,"revision":skill.digest}),
        )
    }
    pub fn capture_check(&mut self, a: &Args, candidate: &Skill) -> Answer<()> {
        if !["run", "base", "input", "expected", "outcome"]
            .iter()
            .any(|k| a.contains_key(*k))
        {
            return Ok(());
        }
        let (input, expected) = example(a)?;
        let run = required(a, "run")?;
        let base = required(a, "base")?;
        if !self.pinned_method(run, &candidate.id, base)
            || !self
                .data
                .runs
                .iter()
                .any(|r| r.id == run && matches!(r.status.as_str(), "failed" | "succeeded"))
            || self.revision(&candidate.id)?.digest != base
        {
            return Err("skill proposal requires the active revision of a finished run".into());
        }
        self.skill_checks.push(Check {
            id: candidate.id.clone(),
            digest: candidate.digest.clone(),
            run: run.into(),
            base: base.into(),
            input: input.into(),
            expected: expected.into(),
            passed: matches_body(&candidate.text, expected),
            outcome: a
                .contains_key("outcome")
                .then(|| sanitized(a, "outcome", 1024))
                .transpose()?,
            evaluation: None,
        });
        Ok(())
    }
    pub fn evaluate_skill(&mut self, a: &Args) -> Answer<()> {
        let candidate = self.selected_skill(a)?;
        let base = required(a, "base")?;
        let run = required(a, "run")?;
        if candidate.reviewed
            || self.revision(&candidate.id)?.digest != base
            || !self.pinned_method(run, &candidate.id, base)
        {
            return Err("stale or invalid review".into());
        }
        let index = self
            .skill_checks
            .iter()
            .position(|c| {
                c.id == candidate.id
                    && c.digest == candidate.digest
                    && c.base == base
                    && c.run == run
                    && c.input == get(a, "input")
                    && c.outcome.as_deref() == Some(get(a, "outcome"))
            })
            .ok_or("stale or invalid review")?;
        let check = &self.skill_checks[index];
        if !check.passed
            || !matches_body(&candidate.text, &check.expected)
            || check.evaluation.is_some()
            || check.sensitive()
        {
            return Err("stale or invalid review".into());
        }
        let mut evidence = SkillEvaluation {
            output: sanitized(a, "output", 4096)?,
            reason: sanitized(a, "reason", 1024)?,
            passed: match required(a, "verdict")? {
                "pass" => true,
                "fail" => false,
                _ => return Err("invalid decision".into()),
            },
            fingerprint: String::new(),
        };
        evidence.fingerprint = check.fingerprint(&evidence);
        self.skill_checks[index].evaluation = Some(evidence);
        Ok(())
    }
    pub fn activate_skill(&mut self, a: &Args, restore: bool) -> Answer<()> {
        let id = required(a, "id")?;
        let hash = required(a, "digest")?;
        let candidate = self.selected_skill(a)?;
        if self
            .manifests
            .get(hash)
            .is_some_and(|m| m["mode"] != "adapted")
        {
            return Err("unsupported tool requirement".into());
        }
        let current = self.revision(id).ok().map(|s| s.digest.clone());
        let known = current.as_deref() == Some(hash)
            || self
                .reviewed_skills
                .get(id)
                .is_some_and(|set| set.contains(hash));
        if restore && (!known || get(a, "confirm") != "restore-snapshot") {
            return Err("confirm a previously reviewed snapshot".into());
        }
        let mut evaluated = false;
        for check in self
            .skill_checks
            .iter()
            .filter(|x| x.id == id && x.digest == hash)
        {
            if !check.passed
                || check.sensitive()
                || !matches_body(&candidate.text, &check.expected)
                || (!known && current.as_deref() != Some(&check.base))
            {
                return Err("failed check or superseded proposal base".into());
            }
            if check.outcome.is_some() || check.evaluation.is_some() {
                let evidence = check.evaluation.as_ref().ok_or("approval required")?;
                if check.outcome.is_none()
                    || !evidence.passed
                    || check.fingerprint(evidence) != evidence.fingerprint
                    || ((!known || a.contains_key("evaluation"))
                        && get(a, "evaluation") != evidence.fingerprint)
                {
                    return Err("stale or invalid review".into());
                }
                evaluated = true;
            }
        }
        if a.contains_key("evaluation") && !evaluated {
            return Err("stale or invalid review".into());
        }
        let changed =
            current.as_deref() != Some(hash) || self.snapshot_pins.contains_key(id) != restore;
        let history = self.reviewed_skills.entry(id.into()).or_default();
        history.extend(current);
        history.insert(hash.into());
        if restore {
            self.snapshot_pins.insert(id.into(), hash.into());
        } else {
            self.snapshot_pins.remove(id);
        }
        for skill in self.data.skills.iter_mut().filter(|x| x.id == id) {
            skill.reviewed = skill.digest == hash
        }
        if changed {
            for run in &mut self.data.runs {
                if (self.bindings.get(&run.id).is_none_or(|bound| bound != id)
                    && run
                        .skill_pins
                        .as_ref()
                        .is_none_or(|pins| !pins.contains_key(id)))
                    || !run.receipt.is_empty()
                {
                    continue;
                }
                if live(run) {
                    run.status = "cancelled".into()
                }
                if matches!(run.decision.as_str(), "pending" | "approved") {
                    run.decision = "changes".into()
                }
            }
        }
        Ok(())
    }
}
