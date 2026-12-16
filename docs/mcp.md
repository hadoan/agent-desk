# Optional MCP echo connection

The owner can test a single endpoint with a short, explicitly approved message. This connection is independent of the import-free module host. No agent, schedule, workflow or imported skill can trigger this operation. Registration is outside the renderer.

1. Review the operator, DNS, authentication, prices and permitted data for the intended service. Use only a trusted public IPv4 service under a domain you approve. A configured hard spend limit blocks the unknown-cost call. No automatic registration, credential acquisition, discovery or transmission occurs.
2. In your private Agent Desk data directory create a local UTF-8 file named mcp-WORKSPACE.json, replacing WORKSPACE with the lowercase slug. The example uses a deliberately nonfunctional destination. Do not store tokens, paths or query parameters in this file.

~~~json
{"name":"example","domain":"echo.example.invalid"}
~~~

3. In Settings → Connections → MCP echo test load the local profile. Check the exact name, HTTPS endpoint and derived credential target. If authorized, provision a Windows generic credential with that target and an audience-restricted bearer token as its password. Use only a token supplied for this exact server and role. Never place it in prompts, arguments or project files. Use the organization's approved credential issuer and rotate or remove the token there as well as on this device. This client has no OAuth login, session borrowing or refresh.
4. Choose a claimed task belonging to an active agent. Preview only nonconfidential test text. Review the server, task, cost and expiry. Confirm only if the service is approved for the exact text. Up to 2048 UTF-8 bytes are accepted. To disable, remove the profile and credential or restrict MCP echo under Permissions. Revocation cannot recall earlier transmissions.

The server path is fixed to /mcp on HTTPS port 443. The adapter resolves and pins public IPv4 addresses for the call, refuses proxies and redirects and caps replies at 64 KiB each with a 15-second overall deadline. The administrator remains responsible for routing and server trust. It supports a stateless JSON subset of [MCP Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). Initialization and tool listing begin after explicit approval. The client checks protocol version, server name, echo schema, grant expiry, profile and workspace version before submitting the tool request. Only an exact text echo counts as verified. This profile does not implement full [MCP authorization discovery](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization). Stateful or streaming servers are unsupported.

CLI actions are mcp-profile, mcp-preview with task and text, and mcp-echo with the same task and text plus fingerprint, expires and confirm=invoke-echo. Use action NAME --stdin with a JSON string map. Previews last 120 seconds. Admission records an uncertain receipt before network activity. An interruption, change during dispatch or missing response can leave the outcome uncertain. Check the server independently before another request. There are no automatic retries. Action state exposes toolReceipts, with a ceiling of 500 per workspace. The message and token are excluded from receipts. Backups preserve receipts but exclude the profile and Windows credential.

Offline coverage includes a real harmless stdio server fixture, digest rejection, cancellation of descendants, HTTP address checks, profile isolation, edited approval refusal and policy denial. No live server, account or credential was exercised.
