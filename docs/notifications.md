# Notifications from your servers

mRemoteX shows a notification of Windows when something on a server wants you, and a click on it opens
the tab. There are two ways to get them. You can turn both off in `Settings…`.

| | The state of an agent | A message of a program |
|---|---|---|
| From | Claude, Codex, Antigravity, Qwen, OpenCode | any program or script |
| Set up | `Agent status…` in the menu of the server | the program prints `OSC 9` or `OSC 777` |
| Says | who waits or has finished, and the question or the answer | the text that the program has sent |
| The tree and the tabs show it, too | yes | no |

If mRemoteX knows the state of the agent in a tab, only the state calls, so that nobody is called twice.
A message from that tab is then not shown.

## The state of an agent

Right-click the server, `Agent status…`. The window shows what will be added to the settings of the
agents before anything changes, and `Remove` takes it out again. With tmux 3.9 and later most agents
need nothing.

A notification shows what Claude Code, Codex or Qwen Code asks, and what Claude Code or Codex has said last.
mRemoteX reads it once from the screen of the agent, unless the agent sends it itself (`OSC 7501`, in tmux
since 3.9). "Show what the agent says" in `Settings…` turns it off. Builds up to test.22 cannot do this.

## A message of your own

```sh
make; printf '\033]9;The build is over\007'
printf '\033]777;notify;%s;%s\007' 'Backup' 'The disk is full'
```

It appears if you do not see that tab, as "Message from" and the name of the tab. mRemoteX shows one line
of at most 200 characters. `OSC 9;` and a number is a progress bar and no message, so do not begin
the text with a number and a semicolon.

Do not send secrets: Windows keeps notifications in its notification center.

## Inside tmux

tmux keeps such messages to itself until you allow them. In `~/.tmux.conf`, for tmux 3.3 and later:

```
set -g allow-passthrough on
```

`on` is for the panes that tmux shows. `all` (tmux 3.4 and later) is also for the other windows of the
session. Every program in those panes can then send sequences to your terminal, so leave it off where you
run programs that you do not trust. For sessions that already run: `tmux set -g allow-passthrough on`.

Claude Code passes its messages through tmux by itself. A script has to wrap them:

```sh
printf '\033Ptmux;\033\033]9;The build is over\007\033\\'
```

## The answer of Claude Code in the notification

Claude Code gives its last answer to a `Stop` hook, and the hook can send the beginning of it. You need
`jq` on the server.

1. Save this as `~/.claude/notify.jq`. It takes out control characters, makes one line of the text and cuts
   it to 200 characters:

   ```jq
   (.last_assistant_message // "" | tostring | gsub("[\\p{C}\\s]+"; " ") | ltrimstr(" ") | rtrimstr(" ")) as $text
   | (if $text == "" then "finished" elif ($text | length) > 200 then $text[:200] + "…" else $text end) as $short
   | {terminalSequence: ([27] + ("]9;Claude: " + $short | explode) + [7] | implode)}
   ```

2. Add the hook to `~/.claude/settings.json`. If the file has `hooks` already, add to them and keep the
   others:

   ```json
   {
     "hooks": {
       "Stop": [
         {
           "hooks": [
             { "type": "command", "command": "jq -c -f ~/.claude/notify.jq" }
           ]
         }
       ]
     }
   }
   ```

3. Try it without Claude. It must print one line with `terminalSequence`:

   ```sh
   echo '{"last_assistant_message":"All tests pass"}' | jq -c -f ~/.claude/notify.jq
   ```

4. Start Claude in a tab, ask it something and go to another tab before it answers.

Claude Code sends the sequence only from its interactive window, not with `-p`. See
[its documentation](https://code.claude.com/docs/en/hooks#emit-terminal-notifications).

## Nothing comes

- The tab is on the screen: then there is no notification.
- `Settings…` has the check boxes, and says so if Windows itself shows no notifications of mRemoteX.
  "Do not disturb" of Windows hides them, too, and mRemoteX cannot see that.
- Only in tmux: `tmux show -gv allow-passthrough` must say `on` or `all`.
- The state of the agent in that tab is known: then only the state calls.
- One tab shows at most one message in five seconds, the last one.
