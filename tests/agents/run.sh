#!/usr/bin/env bash
# In the container: a home with our hooks and one of somebody else, the server that answers the
# agents, and the agents themselves. Everything here is made up, the keys too.
set -euo pipefail

mkdir -p ~/work ~/.mremotex ~/.claude ~/.qwen ~/.codex ~/.gemini/config ~/.gemini/antigravity-cli
cp /lab/agent-status.sh ~/.mremotex/
python3 - <<'END'
import json, pathlib
home = pathlib.Path.home()
for name, settings in json.load(open("/lab/hooks.json")).items():
    (home / name).parent.mkdir(parents=True, exist_ok=True)
    (home / name).write_text(settings if isinstance(settings, str) else json.dumps(settings))
# What a person has answered at the first start of Claude.
(home / ".claude.json").write_text(json.dumps({
    "hasCompletedOnboarding": True, "projects": {str(home / "work"): {"hasTrustDialogAccepted": True}}}))
(home / ".gemini/antigravity-cli/settings.json").write_text(json.dumps({
    "modelProvider": "gemini", "permissions": {"allow": ["command(*)"]}}))
(home / ".config/opencode/opencode.json").write_text(json.dumps({
    "model": "stub/m1", "autoupdate": False, "share": "disabled",
    "permissions": [{"action": "shell", "resource": "*", "effect": "ask"}],
    "providers": {"stub": {
        "name": "Stub", "package": "@opencode/ai/providers/openai-compatible",
        "settings": {"baseURL": "http://127.0.0.1:8099/v1", "apiKey": "not-a-key"}, "models": {"m1": {"name": "M1"}}}}}))
END
cat >~/.codex/config.toml <<'END'
model_provider = "stub"
approval_policy = "on-request"
sandbox_mode = "workspace-write"
[model_providers.stub]
name = "stub"
base_url = "http://127.0.0.1:8099/v1"
env_key = "STUB_KEY"
wire_api = "responses"
request_max_retries = 1
stream_max_retries = 1
END
git init -q ~/work

export STUB_KEY=not-a-key
export ANTHROPIC_BASE_URL=http://127.0.0.1:8099 ANTHROPIC_AUTH_TOKEN=not-a-key
export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 CLAUDE_CODE_MAX_RETRIES=1
export OPENAI_BASE_URL=http://127.0.0.1:8099/v1 OPENAI_API_KEY=not-a-key OPENAI_MODEL=stub
export GEMINI_API_KEY=not-a-key GOOGLE_GEMINI_BASE_URL=http://127.0.0.1:8099
export OPENCODE_DISABLE_AUTOUPDATE=1 OPENCODE_DISABLE_MODELS_FETCH=1 OPENCODE_DISABLE_FREE_MODELS=1
export LANG=C.UTF-8 SHELL=/bin/bash TERM=xterm-256color
python3 -B /lab/stub.py &
sleep 1
claude --version
echo "qwen $(qwen --version)"
codex --version
echo "agy $(agy --version)"
opencode --version
exec python3 -B /lab/agents.py "$@"
