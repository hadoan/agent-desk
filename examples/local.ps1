# Use an absolute, private location. Applies only to this PowerShell process.
$env:AGENTDESK_DATA_DIR = Join-Path $env:LOCALAPPDATA 'AgentDesk'
cargo run --locked -p agentdesk-cli -- doctor --json
