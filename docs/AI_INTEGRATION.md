# Provider-neutral AI integration

Status: v0.3 candidate, live clients not yet verified.

Two modes:
1. Codex CLI / Claude Code connect to the running MBOS local Workspace using
   the stdio MCP bridge. All exposed tools are read/preview only; the server independently rejects writes using the dedicated agent token. No commit,
   shell execution, arbitrary URL, database credentials or actor override.
2. Any provider can generate the same proposal JSON from a local request
   envelope; the operator explicitly shares the request and returns JSON.
   Ollama remains an optional automated local planner. No external API keys
   or subscription-token reuse, no direct API billing integration.

## MCP configuration (host)

Start MBOS and copy the dedicated MBOS AGENT TOKEN (not the Workspace write token) into the client environment, e.g.
```sh
read -rs MBOS_AGENT_TOKEN
export MBOS_AGENT_TOKEN
codex mcp add mbos -- python3 /ABSOLUTE/PATH/MBOS/tools/mbos_mcp.py --allow-context
claude mcp add --transport stdio mbos -- python3 /ABSOLUTE/PATH/MBOS/tools/mbos_mcp.py --allow-context
```
Run each client from an environment that passes MBOS_AGENT_TOKEN to its server
process. Do not put credentials in committed configuration or command arguments.
Restart/reconfigure the client after MBOS rotates the token. Use --url with
the configured localhost port if necessary. Check codex mcp list / claude mcp list.
The flag explicitly permits forwarding model data to the client; the client
may send it to its provider under its own data policy. Do not enable for
restricted workspaces without authorization. The bridge does not isolate a
general-purpose coding agent's separate filesystem/shell capabilities.
MCP is local stdio, not a LAN service; no external endpoint is exposed.

## External provider proposal exchange

```sh
python3 tools/semantic_planner.py "$DB" proposal.docx request.json --provider codex --prepare
# Explicitly share request.json with Codex or Claude Code and ask it to output
# ONLY the proposal object described by system into response.json.
python3 tools/semantic_planner.py "$DB" proposal.docx plan.json --provider codex --request request.json --response response.json
target/debug/mbos "$DB" reconcile plan.json
target/debug/mbos "$DB" import-preview plan.json
# Human reviews source, ontology, conflicts and plan; copy exact approval hash.
target/debug/mbos "$DB" import-commit plan.json APPROVED_PLAN_HASH
```
Use --provider claude or external consistently for the other clients. The
request is a sensitive local file; share only approved data. It binds original
hash, canonical source hash and model snapshot. Changed sources/snapshots
require a new request. Planner identity is user-declared, not attested.
This path targets a host database; for a guest use MCP read/preview plus the
Workspace plan upload, never open a mounted live guest SQLite database from host.

MCP protocol and planner contract tests are deterministic; live agent
compatibility and extraction quality require separate explicit acceptance.
