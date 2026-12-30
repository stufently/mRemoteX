// mRemoteX, revision 1. OpenCode loads this into the process of its window, and it runs the script
// that the hooks of other agents run. An error, a wait or a lost process here would spoil the
// window, so everything is caught, nothing waits, and there is one process at a time. The script
// gets a word: no text of a person, no command and no error.
import { spawn } from "node:child_process"
import { createEffect, createRoot } from "solid-js"

const COMMAND = '(. "$0") 2>/dev/null; exit 0'
// Shorter states are not told: with --auto OpenCode answers its own question after 20 ms.
const PAUSE = 200
// The script never takes so long.
const LIMIT = 5000

export default {
  id: "mremotex.status",
  setup(ctx) {
    if (!process.env.TMUX_PANE || !process.env.HOME) return
    const script = process.env.HOME + "/.mremotex/agent-status.sh"
    let said = "", next = "", running = false, timer
    // The session that has worked while it was open here, and its last end before that.
    let worked = "", isWorking = false, before

    const tell = () => {
      if (running || next === said) return
      said = next
      try {
        // A group of its own, so that all of it can be ended.
        const child = spawn("/bin/sh", ["-c", COMMAND, script, "opencode", said], { stdio: "ignore", cwd: "/", detached: true })
        running = true
        const limit = setTimeout(() => {
          try { process.kill(-child.pid, "SIGKILL") } catch {}
        }, LIMIT)
        const ended = () => {
          if (!running) return
          running = false
          clearTimeout(limit)
          tell()
        }
        child.once("error", ended)
        child.once("exit", ended)
        limit.unref()
        child.unref()
      } catch {}
    }

    // The end of a turn is a message of the session. `outcome` of the session itself comes later from
    // the server: after Esc it can still be that of the turn before.
    const ending = (id) => ctx.data.session.message.list(id).findLast((message) => message.type === "idle")

    // The session on the screen together with its sub-agents. The window hears of all the others.
    const read = () => {
      const route = ctx.ui.router.current(), session = ctx.data.session
      if (route.type !== "session") {
        worked = ""
        isWorking = false
        return "start"
      }
      const root = session.root(route.sessionID), family = session.family(root)
      const has = (list) => family.some((id) => list(id)?.length)
      let word = ""
      if (has(session.permission.list)) word = "permission"
      else if (has(session.form.list)) word = "question"
      else if (family.some((id) => session.status(id) === "running") || ctx.data.job.list(root).length) word = "prompt"
      if (word) {
        if (!isWorking || worked !== root) before = ending(root)?.id
        worked = root
        isWorking = true
        return word
      }
      isWorking = false
      // An old session that was only opened has not ended now.
      if (worked !== root) return "start"
      const end = ending(root)
      // Without its own end the turn was broken off.
      const outcome = end?.id === before ? "" : end?.outcome
      return outcome === "succeeded" ? "stop" : outcome === "failed" ? "fail" : "interrupt"
    }

    const update = () => {
      let word
      // Another OpenCode than this one was written for: no state is better than an old one.
      try { word = read() } catch { word = "end" }
      if (word === next) return
      next = word
      clearTimeout(timer)
      timer = setTimeout(tell, PAUSE)
      timer.unref()
    }

    try {
      const dispose = createRoot((dispose) => {
        createEffect(update)
        return dispose
      })
      return () => {
        try { dispose() } catch {}
        clearTimeout(timer)
        next = "end"
        tell()
      }
    } catch {}
  },
}
