# Review tracked source before sharing

Run from the repository root with Git and PowerShell 7.2 or newer. Stage only the intended changes before reviewing. No additional tools or network access are needed.

```powershell
pwsh -NoProfile -File scripts/source-review.ps1
```

The script runs synthetic in-memory fixtures, then reads the Git index and checks each staged blob directly. This includes unchanged tracked files and the staged portion of partially staged files. It does not open symlink targets, run checkout filters or inspect untracked files. Missing local objects, unresolved conflicts, symlinks, submodules, unreadable blobs and blobs larger than 8 MiB fail the check. A nonzero exit blocks a clean result. Rerun after every index change.

Run only the synthetic checks with `pwsh -NoProfile -File scripts/source-review.ps1 -FixturesOnly`. The fixtures build dummy credential patterns in memory. They cover clean Unicode text, private paths, credential markers, local identifiers, telemetry, test controls and binary assets.

## Private identifiers

The default check includes the checkout and home paths, common machine paths, local database and credential filenames, recognizable token shapes and selected analytics or test switches. The project credit, product name and project addresses in the [README](../README.md) are intentional public metadata. Continue to exclude private paths, credentials and customer records. For an owner-specific review supply additional literal names, project paths, customer identifiers or domains via `AGENTDESK_REVIEW_TERMS`. Each nonblank line is one case-insensitive literal. Do this locally in a separate PowerShell session with an existing private UTF-8 file outside the repository. Keep credentials out of the list and private values out of commands, CI and source control.

```powershell
$localFile = Read-Host 'Private review list path'
try {
    $env:AGENTDESK_REVIEW_TERMS = Get-Content -Raw -Encoding utf8 -LiteralPath $localFile -ErrorAction Stop
    pwsh -NoProfile -File scripts/source-review.ps1
} finally {
    Remove-Item Env:AGENTDESK_REVIEW_TERMS -ErrorAction SilentlyContinue
}
```

Confirm the reported term count. A default run with zero optional terms cannot recognize private organization names automatically. Neither the list nor matched source lines appear in the report. The Git subprocess does not inherit the review list.

## Investigate a finding

The report gives one-based index entry numbers and categories. To identify entry 17 locally, with the index unchanged, run the following in a private terminal. The path itself may be sensitive.

```powershell
git ls-files --stage --full-name | Select-Object -Index 16
```

Remove private material from the staged version, verify the corrected diff and rerun. Treat exposed credentials as compromised and follow the incident process. A changed screenshot or icon needs visual inspection and metadata review before updating its SHA-256 pin in the script. Executable formats and unknown binary files require separate review.

## Limits

This is a pattern check on the current index. It cannot certify absence of secrets, proprietary material, obfuscated identifiers, telemetry or unsafe test controls. It does not inspect earlier commits, unstaged changes, ignored files or generated installers. Pinned images are checked by digest without text recognition. Review the diff, licensing and release settings manually. Run the separate artifact checks described in [release testing](release-test.md) before distribution.
