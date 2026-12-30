"""The tools that each agent has for what a person asks for."""

import json
import time

QUESTIONS = [{"question": "Which?", "header": "Pick", "multiSelect": False,
              "options": [{"label": "A", "description": "a"}, {"label": "B", "description": "b"}]}]


def shell(command, **more):
    return ("Bash", {"command": command, "description": "test", **more})


CLAUDE = {
    "bash": [shell("touch /tmp/made")],
    "bg": [shell("touch /tmp/made; sleep 6", run_in_background=True)],
    # The first one needs no permission and ends while the other one still waits for it.
    "two": [("Glob", {"pattern": "*"}), shell("touch /tmp/made")],
    "both": [shell("touch /tmp/one"), shell("touch /tmp/other")],
    "ask": [("AskUserQuestion", {"questions": QUESTIONS})],
    "agent": [("Agent", {"description": "sub", "prompt": "T:later", "subagent_type": "general-purpose"})],
}


def qwen(command):
    return ("run_shell_command", {"command": command, "description": "test", "is_background": False})


QWEN = {
    "bash": [qwen("touch /tmp/made")],
    "two": [("list_directory", {"path": "/home/agent/work"}), qwen("touch /tmp/made")],
    "both": [qwen("touch /tmp/one"), qwen("touch /tmp/other")],
    "ask": [("ask_user_question", {"questions": QUESTIONS})],
    "agent": [("agent", {"description": "sub", "prompt": "T:later", "subagent_type": "general-purpose"})],
}
SUB_AGENT = {"agent": "general", "description": "sub"}
OPENCODE = {
    "bash": [("shell", {"command": "touch /tmp/made", "description": "test"})],
    "bg": [("shell", {"command": "sleep 6", "description": "test", "background": True})],
    "both": [("shell", {"command": "touch /tmp/one", "description": "test"}),
             ("shell", {"command": "touch /tmp/other", "description": "test"})],
    "ask": [("question", {"questions": [{key: value for key, value in QUESTIONS[0].items() if key != "multiSelect"}]})],
    "agent": [("subagent", {**SUB_AGENT, "prompt": "T:later"})],
    "asking": [("subagent", {**SUB_AGENT, "prompt": "T:bash"})],
}
AGY = {
    "bash": [("run_command", {"CommandLine": "echo hi", "WaitMsBeforeAsync": 3000, "toolSummary": "x"})],
    "bg": [("run_command", {"CommandLine": "sleep 4", "WaitMsBeforeAsync": 500, "toolSummary": "x"})],
    "ask": [("ask_question", {"questions": [{"question": "Which?", "options": ["A", "B"], "is_multi_select": False}]})],
    "agent": [("invoke_subagent", {"Prompt": "do it", "Role": "r", "TypeName": "self"})],
}


def codex(kind):
    """The items of an answer."""
    call = {"call_id": "c%d" % time.time_ns()}
    if kind == "bash":
        code = 'text(await tools.exec_command({cmd:"touch /tmp/made", sandbox_permissions:"require_escalated", justification:"need"}))'
        return [{"type": "custom_tool_call", "name": "exec", "input": code, **call}]
    question = {"id": "q1", "header": "Pick", "question": "Which?", "options": QUESTIONS[0]["options"]}
    functions = {
        "ask": ("functions", "request_user_input", {"questions": [question]}),
        "async": ("functions", "request_user_input_async", {"questions": [{"title": "Which?", "options": ["A", "B"]}]}),
        "agent": ("collaboration", "spawn_agent", {"task_name": call["call_id"], "message": "work", "fork_turns": "none"}),
    }
    if kind in functions:
        space, name, arguments = functions[kind]
        return [{"type": "function_call", "namespace": space, "name": name, "arguments": json.dumps(arguments), **call}]
    return []
