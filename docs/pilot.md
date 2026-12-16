# Two-week delivery pilot

Open **Outbox → 14-day report** in a local workspace. The report reads delivery records from that workspace only. It never contacts a recipient, publishes copy, launches a provider or writes an activity event. The desktop refreshes the report once a minute while the Outbox is open and after a save.

## Establish a baseline

Use the same definition of a qualified response, delivery scope and follow-up interval throughout the pilot. Record actual completed deliveries during the prior 14 days. Then observe the next 14 days. No baseline is assumed. The first window remains unknown until eligible records exist. A copied template has no delivery history.

1. Prepare a draft with release evidence and the intended destination. Obtain a human release confirmation and review the exact final copy as described in [Planning and review](planning.md#release-copy-and-manual-delivery).
2. A human delivers the approved material independently. Record the actual delivery receipt promptly. Receipt time determines the reporting window. Use an opaque local reference. Keep addresses, customer records and credentials out of the report.
3. Enter observed whole numbers only. Leave unknown fields blank. Enter zero only for an observed zero. Drafts, unconfirmed releases, rejected versions and approvals without a receipt are excluded.
4. To record a later outcome, choose **Open delivery records**, select the delivery, update the measured fields and choose **Update measurements**. The update replaces the measured values. It cannot change the approved copy, audience, destination, delivery receipt or timestamp. The prior values, operator and correction time remain in measurement history. The owner may correct personal records up to 64 times. Shared team receipts are read-only here.

## Interpret the comparison

The current period spans the 14 elapsed days ending at report time. The baseline is the preceding 14 elapsed days. Each period excludes its opening instant and includes its closing instant. The desktop shows local date and time. The engine uses UTC seconds, so a daylight-saving transition can change the local hour shown at either boundary.

| Measure | What to record |
|---|---|
| Preparation | Minutes spent preparing the delivered item |
| Review | Minutes a human reviewer actively spent checking it |
| Corrections | Count of corrections required before delivery |
| Approval delay | Calculated seconds between the final submission and its approval. This includes waiting time |
| Qualified responses | Independently verified responses that meet the agreed qualification criteria. Count an outcome once. Impressions, drafts and message volume are excluded |

Choose **Totals** to compare observed workload and response counts. Choose **Per delivery** to compare averages when the number of receipts differs. The change is the current value minus the prior value. A positive change is an increase, with no automatic judgment about its desirability. The small fraction beneath each measurement shows the number of records with a measurement divided by all receipts in that period. If any record lacks the measure, its total and mean remain unknown. If either period lacks a comparable value, its change remains unknown. Review missing entries and the age of recent deliveries before interpreting a trend. These figures describe the recorded periods and cannot establish causation.

## CLI and verification

Use `agentdesk --workspace <workspace> action post_report` for the read-only JSON report. Each period includes its boundaries, delivery IDs, count, coverage, totals and means. The `delta` and `mean_delta` objects contain differences. JSON null means unknown.

For a personal delivery use `action post_metrics --stdin` with a JSON object of string fields. Include `id`, the delivered `fingerprint` and `measurement_version` equal to the current length of `measurements` in the post record. Supply one or more of `prepared_minutes`, `review_minutes`, `corrections` and `qualified`. Omit a field to preserve the value, or send an empty string to mark it unknown. The command rejects stale edits, non-integer counts and changes to records without a receipt. It never sends a message.

Run these checks with synthetic data only.

```powershell
cargo test --locked -p engine --test pilot
cargo test --locked -p planning marketing::
pnpm --dir apps/desktop exec vitest run --environment jsdom src/Pilot.test.tsx
```
