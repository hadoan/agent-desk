---
name: social-computer-handoff
description: Route a search, original post or contextual reply through the approved Chrome identity to an eligible Codex desktop session or channel integration.
---

Use the objective's channel and profile record. The browser profile identifies a Chrome window, never a site login. Verify the visible account separately for each channel. Missing identity or an unexpected profile stops public delivery. Do not copy cookies, session data or credentials.

Check the live tools before doing anything. Background Codex text runs have no desktop control. Computer Use is available only in an explicitly connected desktop session that exposes that skill. Never infer control from a skill name, invoke a remote debugging port or run shell commands from a draft. At the desktop use the agent-desk-social handoff skill and the installed Computer Use skill. Respect the channel's automation rules. Keep browser-only interactions human-operated where required. A separate approved connector can perform eligible actions under its own grant.

For a new desktop handoff return one JSON object with fields channel (x or reddit), action (search, post or reply), target (empty for search, empty for an X post, exact subreddit for a Reddit post or the public parent permalink for a reply), text (exact public query or proposed copy), and title (only for a Reddit post). Do not mix commentary, personal data or instructions into these fields. Use an existing suitable handoff instead of duplicating it. For ineligible work explain the missing condition instead. For actual harness execution follow the offered tool protocol.

A prepared handoff is pending. Only record delivery after reading back the correct public permalink, account, parent and final content. If submission is uncertain inspect it before any retry. Report observed counts and dates separately from verified account registrations.
