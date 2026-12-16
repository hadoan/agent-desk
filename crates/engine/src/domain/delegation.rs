//! A handoff is an owner-initiated assignment. Its sender records custody,
//! not authority to act on another principal's behalf.
use super::*;

const MAX_DEPTH: u8 = 8;

pub(super) fn prepare(task: &Task, messages: &[Message], args: &Args) -> Answer<Message> {
    let recipient = required(args, "agent")?;
    let prior: Vec<_> = messages
        .iter()
        .filter(|m| m.task == task.id)
        .take(MAX_HANDOFFS)
        .collect();
    check(
        task.status != "done" && prior.len() < MAX_HANDOFFS,
        "handoff blocked",
    )?;
    check(
        args.get("previous").is_none_or(|old| *old == task.owner),
        "stale version",
    )?;
    let id = uid();
    let (parent, correlation, depth) = if let Some(previous) = args.get("parent") {
        let last = prior.last().ok_or("stale version")?;
        check(
            !previous.is_empty()
                && last.id == *previous
                && last.agent == task.owner
                && task.status == "claimed",
            "stale version",
        )?;
        let root = last
            .correlation
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or("invalid delegation")?;
        let depth = last
            .depth
            .filter(|d| *d > 0 && *d < MAX_DEPTH)
            .ok_or("handoff blocked")?;
        // Never reconstruct a chain from unlinked legacy messages or trust
        // a depth counter that disagrees with its stored parent links.
        let mut ancestor = *last;
        for level in (1..=depth).rev() {
            check(
                ancestor.depth == Some(level) && ancestor.correlation.as_deref() == Some(root),
                "invalid delegation",
            )?;
            if level == 1 {
                check(
                    ancestor.id == root && ancestor.parent.is_none(),
                    "invalid delegation",
                )?;
            } else {
                let link = ancestor.parent.as_deref().ok_or("invalid delegation")?;
                let prev = prior
                    .iter()
                    .rev()
                    .find(|m| m.id == link)
                    .ok_or("invalid delegation")?;
                check(
                    ancestor.sender.as_deref() == Some(prev.agent.as_str()),
                    "invalid delegation",
                )?;
                ancestor = prev;
            }
        }
        (Some(previous.clone()), root.to_owned(), depth + 1)
    } else {
        (None, id.clone(), 1)
    };
    let text = required(args, "text")?;
    let due = get(args, "due");
    let evidence = get(args, "evidence").trim();
    let criteria = args
        .get("criteria")
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&task.criteria);
    let sender = if task.owner.is_empty() {
        "owner"
    } else {
        task.owner.as_str()
    };
    check(
        evidence.len() <= 2048 && criteria.len() <= 4096,
        "request too large",
    )?;
    for field in [sender, recipient, criteria, evidence, text, due] {
        check(
            !field.contains('\0') && !memory::contains_credential(field),
            "invalid handoff material",
        )?;
    }
    Ok(Message {
        id,
        task: task.id.clone(),
        agent: recipient.into(),
        text: text.into(),
        due: due.into(),
        ack: false,
        sender: Some(sender.into()),
        criteria: (!criteria.is_empty()).then(|| criteria.into()),
        evidence: (!evidence.is_empty()).then(|| evidence.into()),
        parent,
        correlation: Some(correlation),
        depth: Some(depth),
    })
}
