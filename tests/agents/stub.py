"""Answers the agents as a model would. The last word like T:text of a person says what it does."""

import json
import re
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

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


def texts(content):
    if isinstance(content, str):
        return content
    return "\n".join(part.get("text") or "" for part in content or [] if isinstance(part, dict))


def wanted(messages, is_result):
    """The kind of the last request, and whether a tool has already answered it."""
    answered = False
    for message in reversed(messages):
        # A message can have both, if a person has refused the tool.
        found = re.findall(r"T:(\w+)", texts(message.get("content") or message.get("parts")))
        if found:
            return found[-1], answered
        answered = answered or is_result(message)
    return "text", answered


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def reply(self, code, body):
        body = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def stream(self, events, kind, named=True):
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("connection", "close")
        self.end_headers()
        self.close_connection = True
        for number, event in enumerate(events):
            if number == 1:
                time.sleep({"slow": 30, "later": 4}.get(kind, 0.3))
            name = "event: %s\n" % event["type"] if named else ""
            self.wfile.write(("%sdata: %s\n\n" % (name, json.dumps(event))).encode())
            self.wfile.flush()

    def do_GET(self):
        self.reply(200, {"data": [], "object": "list"})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("content-length") or 0)) or b"{}")
        try:
            if "enerateContent" in self.path:
                self.for_google(body)
            elif self.path.endswith("/responses"):
                self.for_responses(body)
            elif "chat/completions" in self.path:
                self.for_chat(body)
            elif "count_tokens" in self.path:
                self.reply(200, {"input_tokens": 100})
            else:
                self.for_messages(body)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def for_messages(self, body):
        kind, answered = wanted(body.get("messages", []), lambda m: any(
            isinstance(part, dict) and part.get("type") == "tool_result" for part in m.get("content") or []))
        if kind == "err":
            return self.reply(400, {"type": "error", "error": {"type": "invalid_request_error", "message": "stub"}})
        calls = [] if answered or not body.get("tools") else CLAUDE.get(kind, [])
        blocks = [{"type": "tool_use", "id": "toolu_%d_%d" % (time.time_ns(), number), "name": name, "input": value}
                  for number, (name, value) in enumerate(calls)] or [{"type": "text", "text": "ok"}]
        reason = "tool_use" if calls else "end_turn"
        message = {"id": "msg_%d" % time.time_ns(), "type": "message", "role": "assistant", "model": body.get("model"),
                   "stop_sequence": None, "usage": {"input_tokens": 9, "output_tokens": 1}}
        if not body.get("stream"):
            return self.reply(200, {**message, "content": blocks, "stop_reason": reason})
        events = [{"type": "message_start", "message": {**message, "content": [], "stop_reason": None}}]
        for index, block in enumerate(blocks):
            is_call = block["type"] == "tool_use"
            empty = {**block, "input": {}} if is_call else {"type": "text", "text": ""}
            delta = ({"type": "input_json_delta", "partial_json": json.dumps(block["input"])} if is_call
                     else {"type": "text_delta", "text": block["text"]})
            events += [{"type": "content_block_start", "index": index, "content_block": empty},
                       {"type": "content_block_delta", "index": index, "delta": delta},
                       {"type": "content_block_stop", "index": index}]
        events += [{"type": "message_delta", "delta": {"stop_reason": reason, "stop_sequence": None},
                    "usage": {"output_tokens": 1}}, {"type": "message_stop"}]
        self.stream(events, kind)

    def for_chat(self, body):
        kind, answered = wanted(body.get("messages", []), lambda m: m.get("role") == "tool")
        if kind == "err":
            return self.reply(400, {"error": {"message": "stub", "type": "invalid_request_error"}})
        calls = [] if answered or not body.get("tools") else QWEN.get(kind, [])
        calls = [{"index": number, "id": "call_%d_%d" % (time.time_ns(), number), "type": "function",
                  "function": {"name": name, "arguments": json.dumps(value)}} for number, (name, value) in enumerate(calls)]
        reason = "tool_calls" if calls else "stop"
        answer = {"role": "assistant", "content": "" if calls else "ok", **({"tool_calls": calls} if calls else {})}
        usage = {"prompt_tokens": 9, "completion_tokens": 1, "total_tokens": 10}
        head = {"id": "c%d" % time.time_ns(), "created": int(time.time()), "model": body.get("model")}
        if not body.get("stream"):
            choice = {"index": 0, "message": answer, "finish_reason": reason}
            return self.reply(200, {**head, "object": "chat.completion", "choices": [choice], "usage": usage})
        def chunk(delta, end=None):
            return {**head, "object": "chat.completion.chunk", "choices": [{"index": 0, "delta": delta, "finish_reason": end}]}
        self.stream([chunk({"role": "assistant", "content": ""}), chunk(answer),
                     {**chunk({}, reason), "usage": usage}], kind, named=False)

    def for_responses(self, body):
        kind, answered = wanted(body.get("input", []), lambda m: (m.get("type") or "").endswith("_output"))
        if kind == "err":
            return self.reply(400, {"error": {"message": "stub", "type": "invalid_request_error"}})
        kind = kind if "T:" in json.dumps(body.get("input")) else "later"  # A sub-agent.
        text = {"type": "message", "role": "assistant", "id": "m1", "content": [{"type": "output_text", "text": "ok"}]}
        items = ([] if answered else codex(kind)) or [text]
        usage = {"input_tokens": 1, "input_tokens_details": None, "output_tokens": 1, "output_tokens_details": None, "total_tokens": 2}
        self.stream([{"type": "response.created", "response": {"id": "r1"}}]
                    + [{"type": "response.output_item.done", "item": item} for item in items]
                    + [{"type": "response.completed", "response": {"id": "r1", "usage": usage}}], kind)

    def for_google(self, body):
        contents = body.get("contents") or body.get("request", {}).get("contents", [])
        kind, answered = wanted(contents, lambda m: any("functionResponse" in part for part in m.get("parts", [])))
        if kind == "err":
            return self.reply(400, {"error": {"code": 400, "message": "stub", "status": "INVALID_ARGUMENT"}})
        calls = [] if answered or not body.get("tools") else AGY.get(kind, [])
        parts = [{"functionCall": {"name": name, "args": value}} for name, value in calls] or [{"text": "ok"}]
        answer = {"candidates": [{"content": {"role": "model", "parts": parts}, "finishReason": "STOP", "index": 0}],
                  "usageMetadata": {"promptTokenCount": 1, "candidatesTokenCount": 1, "totalTokenCount": 2}}
        if "stream" in self.path:
            return self.stream([answer], kind, named=False)
        self.reply(200, answer)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 8099), Handler).serve_forever()
