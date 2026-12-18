//! Build a fresh, user-opened composer URL from the pinned working copy.
//! Never forward destination query parameters, source metadata or review notes.
use contracts::responses::HandoffCard;
use reqwest::Url;

fn name(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.len() <= limit
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub(super) fn target(card: &HandoffCard) -> Option<(&'static str, Url)> {
    if card.posted.is_some()
        || !matches!(card.status.as_str(), "hold" | "pending" | "ready")
        || card.text.trim().is_empty()
    {
        return None;
    }
    let (kind, url) = compose(&card.destination, &card.title, &card.text)?;
    // Match the browser adapter's navigation limit without truncating drafts.
    adapters::browser::https(url.as_str())
        .ok()
        .map(|valid| (kind, valid))
}

fn compose(destination: &str, title: &str, text: &str) -> Option<(&'static str, Url)> {
    let dest = adapters::browser::https(destination).ok()?;
    if dest.port().is_some() || dest.fragment().is_some() {
        return None;
    }
    let path = dest
        .path()
        .trim_end_matches('/')
        .split('/')
        .skip(1)
        .collect::<Vec<_>>();
    match dest.host_str()? {
        "x.com" | "www.x.com" | "twitter.com" | "www.twitter.com" => {
            let mut url = Url::parse("https://x.com/intent/tweet").ok()?;
            let kind = match path.as_slice() {
                ["compose", "post"] | ["intent", "tweet"] | ["intent", "post"]
                    if dest.query().is_none() =>
                {
                    "x-post"
                }
                [handle, "status", id] if name(handle, 15) => {
                    reply(&mut url, id)?;
                    "x-reply"
                }
                ["i", "web", "status", id] => {
                    reply(&mut url, id)?;
                    "x-reply"
                }
                _ => return None,
            };
            url.query_pairs_mut().append_pair("text", text);
            Some((kind, url))
        }
        "reddit.com" | "www.reddit.com" | "old.reddit.com" if dest.query().is_none() => {
            // A comment permalink must never become a standalone submission.
            let ["r", community, "submit"] = path.as_slice() else {
                return None;
            };
            if !name(community, 21)
                || title.trim().is_empty()
                || title.chars().any(char::is_control)
            {
                return None;
            }
            let mut url =
                Url::parse(&format!("https://old.reddit.com/r/{community}/submit")).ok()?;
            url.query_pairs_mut()
                .append_pair("selftext", "true")
                .append_pair("title", title)
                .append_pair("text", text);
            Some(("reddit-post", url))
        }
        _ => None,
    }
}

fn reply(url: &mut Url, id: &str) -> Option<()> {
    if !id.bytes().all(|b| b.is_ascii_digit()) || id.parse::<u64>().ok()? == 0 {
        return None;
    }
    url.query_pairs_mut().append_pair("in_reply_to", id);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_text_and_parent_survive_encoding() {
        let text = "Đổi & review + 50%?\n#Berlin 🪴&in_reply_to=8";
        let (kind, url) = compose(
            "https://x.com/writer/status/123?s=20&text=other",
            "private title",
            text,
        )
        .unwrap();
        assert_eq!(kind, "x-reply");
        assert_eq!(url.host_str(), Some("x.com"));
        let fields = url.query_pairs().collect::<Vec<_>>();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].0, "in_reply_to");
        assert_eq!(fields[0].1, "123");
        assert_eq!(fields[1].0, "text");
        assert_eq!(fields[1].1, text);
        let (kind, url) = compose("https://x.com/compose/post", "Private", text).unwrap();
        assert_eq!(kind, "x-post");
        assert_eq!(url.query_pairs().count(), 1);
        let (kind, url) =
            compose("https://www.reddit.com/r/Example_2/submit/", "A + B", text).unwrap();
        assert_eq!(kind, "reddit-post");
        assert_eq!(url.path(), "/r/Example_2/submit");
        let fields = url
            .query_pairs()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(fields["title"], "A + B");
        assert_eq!(fields["text"], text);
    }

    #[test]
    fn never_convert_comments_unrelated_sites_or_ambiguous_intents() {
        for dest in [
            "https://www.reddit.com/r/test/comments/abc/topic/",
            "https://x.com.evil.example/a/status/123",
            "https://x.com:444/abc/status/123",
            "https://x.com/intent/tweet?in_reply_to=7",
            "https://x.com/user/status/zero",
            "https://x.com/user/status/0",
            "https://reddit.com/r/abc%2Fother/submit",
            "https://example.com/submit",
            "https://x.com/home",
        ] {
            assert!(compose(dest, "Title", "Draft").is_none(), "{dest}");
        }
    }
}
