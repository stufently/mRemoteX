# The real agents, in versions that are given. Only for scripts/check-agents.sh: nothing of this
# image is ever published, some of the agents are not free.
FROM node:26.15.1-trixie-slim AS agents

ARG CLAUDE QWEN CODEX OPENCODE
RUN npm install --global --no-audit --no-fund \
        "@anthropic-ai/claude-code@$CLAUDE" "@qwen-code/qwen-code@$QWEN" "@openai/codex@$CODEX" \
        "@opencode/cli@$OPENCODE"

FROM node:26.15.1-trixie-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git procps python3 tmux \
    && rm -rf /var/lib/apt/lists/*
COPY --from=agents /usr/local/lib/node_modules /usr/local/lib/node_modules
COPY --from=agents /usr/local/bin /usr/local/bin
ARG AGY AGY_SHA256
RUN curl -fsSL -o /tmp/agy.tar.gz \
        "https://github.com/google-antigravity/antigravity-cli/releases/download/$AGY/agy_cli_linux_x64.tar.gz" \
    && echo "$AGY_SHA256  /tmp/agy.tar.gz" | sha256sum --check \
    && tar -xzf /tmp/agy.tar.gz -C /tmp antigravity \
    && install -m 755 /tmp/antigravity /usr/local/bin/agy \
    && rm /tmp/agy.tar.gz /tmp/antigravity
