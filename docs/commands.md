# Version 1 command contract

The [command declarations](../crates/contracts/src/commands.rs) are the source for 102 flat commands plus the nested team call. The first bracket lists required fields and the second lists optional fields. The [team contract](../crates/contracts/src/team.rs) enumerates 14 operations. All wire values inside args are strings. Existing hyphenated and underscored action spellings remain stable.

```json
{"workspace":"sample","action":"claim","args":{"agent":"cpo","task":"DEMO-1"}}
```

The unique action tag selects a closed payload. The CLI accepts the same fields through the documented subcommands or `action NAME FIELD=VALUE`. For JSON, `action NAME --stdin` reads one fields object. Use one source per field. Unknown and repeated fields, missing required keys, nulls and non-string values fail. Raw CLI input is capped at 128 KiB. Command fields are limited to 40 entries and 128 KiB of combined keys and values. The team HTTP body has a separate 8 KiB limit.

The Tauri bridge accepts a typed action and fields from the main window. React receives generated discriminated unions. The broker reads a typed CommandRequest inside the versioned frame. The raw Rust Request remains available to string-map clients and is validated before routing. The engine converts validated payloads into a routing enum and legacy field maps for existing domain validation and stable replay fingerprints. Historical event names and saved JSON remain strings. Replies still include JSON projections.

Authorization is separate. Only the desktop handles Quit and desktop preferences. An authenticated worker must register through the worker path. The broker explicitly allows supported actions. Team identity and workspace come from enrollment. A recognized action grants no permission, and valid field names do not establish that a value, transition, budget, revision or consent is valid.

## Changing a command

Update the Rust contract, explicit routing and domain rules together. Run `cargo run --locked -p contracts` and review the generated TypeScript. Use `cargo test --locked -p contracts`, `cargo test --locked -p agentdesk-cli --test commands`, `pnpm typecheck` and `pnpm test`. The workspace verification script checks binding drift. Keep alternate spellings out of the protocol and version incompatible changes.
