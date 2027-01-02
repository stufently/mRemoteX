// Observe only the root conversation on screen. Opening history is not a turn.
import { spawn } from "node:child_process"
import { createEffect, createRoot } from "solid-js"

function notify(text: string) {
  const child = spawn("/usr/bin/python3", ["-I", process.env.HOME + "/.local/bin/agent-stop-preview", "OpenCode"], {
    cwd: "/", stdio: ["pipe", "ignore", "ignore"], timeout: 1500,
  })
  child.on("error", () => {})
  child.stdin.on("error", () => {})
  child.stdin.end(JSON.stringify({ last_assistant_message: text.slice(0, 65536) }))
  child.unref()
}

export default {
  id: "agent.stop.preview",
  setup(ctx) {
    if (!process.env.HOME || !process.env.TMUX_PANE) return
    return createRoot(dispose => {
      let active = "", before = ""
      createEffect(() => {
        try {
          const route = ctx.ui.router.current(), session = ctx.data.session
          if (route.type !== "session" || session.root(route.sessionID) !== route.sessionID) {
            active = ""
            return
          }
          const id = route.sessionID, messages = session.message.list(id)
          const end = messages.findLast(m => m.type === "idle")
          if (session.status(id) === "running") {
            if (active !== id) before = end?.id
            active = id
            return
          }
          if (active !== id || !end || end.id === before) return
          active = ""
          if (end.outcome === "failed") return notify("")
          if (end.outcome !== "succeeded") return
          const last = messages.slice(0, messages.indexOf(end)).findLast(m =>
            m.type === "assistant" || m.type === "user" || m.type === "idle")
          notify(last?.type === "assistant"
            ? last.content.filter(p => p.type === "text").map(p => p.text).join(" ")
            : "")
        } catch { /* An incompatible UI must stay usable. */ }
      })
      return dispose
    })
  },
}
