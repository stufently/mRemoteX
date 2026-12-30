# mRemoteX, revision 1. An agent runs this as a hook, and its state gets into an option of its
# pane in tmux. Arguments: the agent and a word for the event.
#
# It must not disturb the agent: it always ends with 0, prints only what an agent has to read, and
# waits for tmux no longer than a second. Without the program `timeout` only the limit of the agent
# itself ends that. The event has what a person has typed. Nothing of it is kept: awk only says yes
# or no about a few fields. In the brackets nothing runs if the end of the file is missing.
{
stamp=$(date '+%s %N' 2>/dev/null)
exec 2>/dev/null
true 3<&0 || exec </dev/null
agent=$1 word=$2 flags= named= line='
'
IFS=' '
set -f

# An agent could fail if nobody reads the event.
end() {
  cat >/dev/null
  exit 0
}

# Reads /proc/<process>/stat after the name, which can have spaces, brackets and new lines.
fields() {
  stat=
  while IFS= read -r x || [ -n "$x" ]; do stat=$x; done <"/proc/$1/stat"
  stat=${stat##*') '}
}

# Whether a process is the agent: by the name of its program, or of the script that node runs. A
# script around the agent runs in a shell, and node with --eval is a helper of Qwen.
is_agent() {
  words=$(tr '\0' '\n' <"/proc/$1/cmdline")
  x=${words%%"$line"*}
  case " $names " in *" ${x##*/} "*) return 0 ;; esac
  case ${x##*/} in node | nodejs | bun) ;; *) return 1 ;; esac
  while :; do
    case $words in
    *"$line"*) words=${words#*"$line"} ;;
    *) return 1 ;;
    esac
    x=${words%%"$line"*}
    case $x in
    -e | --eval) return 1 ;;
    -*) ;;
    *)
      case " $names " in *" ${x##*/} "*) return 0 ;; esac
      return 1
      ;;
    esac
  done
}

# The words that are true of the event, "read" if it is whole. Quotes divide it, so awk sees what
# is inside and outside of a string by turns, and a text cannot look like a field.
read_event() {
  LC_ALL=C awk '
function text(t) {
  if (kind[d] == "{" && wants[d]) { key[d] = t; wants[d] = 0; return }
  if (d == 1) {
    if (key[1] == "agent_id" && t != "") sub_agent = 1
    if (key[1] == "conversationId") own = t
    if (key[1] == "rootConversationId") root = t
    if (key[1] == "status" && t == "failed") failed = 1
    if (key[1] == "terminationReason" && t == "ERROR") failed = 1
    if (key[1] == "terminationReason" && t == "USER_CANCELED") canceled = 1
  }
  if (d == 3 && key[1] == "background_tasks" && kind[2] == "[" && key[3] == "status")
    if (t == "running") busy = 1
}
function between(t, i, c) {
  gsub(/[0-9][-+.0-9eE]*/, "", t)
  gsub(/[ \t\r\n]+/, "", t)
  gsub(/,,+/, ",", t)
  for (i = 1; i <= length(t); i++) {
    c = substr(t, i, 1)
    if (c == "{" || c == "[") { d++; kind[d] = c; key[d] = ""; wants[d] = c == "{"; any = 1 }
    else if (c == "}" || c == "]") d--
    else if (c == ",") wants[d] = kind[d] == "{"
    else if (c == "f" && d == 1 && key[1] == "fullyIdle") busy = 1
  }
}
BEGIN { RS = "\""; d = 0 }
!inside { between($0); inside = 1; next }
match($0, /\\+$/) && RLENGTH % 2 { part = 1; next }
{ text(part ? "\\" : $0); part = 0; inside = 0 }
END {
  if (!any || d != 0 || !inside) exit
  if (own != "" && root != "" && own != root) sub_agent = 1
  print "read" (sub_agent ? " sub" : "") (failed ? " failed" : "") (canceled ? " canceled" : "") (busy ? " busy" : "")
}'
}

names=$agent
case $agent in
claude | codex | qwen) ;;
# Its server, which knows no pane, is "opencode.exe".
opencode) names='opencode opencode2' ;;
antigravity)
  names=agy
  # An answer that decides nothing: the agent still asks when it has to.
  case $word in
  question) echo '{"decision":"allow"}' ;;
  *) echo '{}' ;;
  esac
  ;;
*) end ;;
esac
exec >/dev/null

# What the event means. "again": it counts also if nothing has changed.
again=
case $word in
start | interrupt | compact | waiting) state=idle:none ;;
prompt | model | tool) state=working:none ;;
permission) state=blocked:permission ;;
asks) state=blocked:permission again=1 ;;
question) state=blocked:question again=1 ;;
maybe) state=blocked:maybe ;;
stop) state=done:none again=1 ;;
fail | response) state=error:none ;;
end) state=gone:none ;;
*) end ;;
esac

[ -n "$TMUX" ] || end
pane=${TMUX_PANE#%}
case $pane in "$TMUX_PANE" | '' | *[!0123456789]*) end ;; esac

seconds=${stamp%% *} nanos=${stamp#* }
case $seconds in *[!0123456789]*) end ;; ??????????) ;; *) end ;; esac
case $nanos in *[!0123456789]*) nanos=000000000 ;; ?????????) ;; *) nanos=000000000 ;; esac
stamp=$seconds$nanos

# The agent is the nearest ancestor that looks like it. Claude names its own process.
[ "$agent" != claude ] || named=$CLAUDE_PID
next=$PPID found= depth=0
while [ $depth -lt 16 ]; do
  case $next in '' | 0 | 1 | *[!0123456789]*) break ;; esac
  fields "$next"
  set -- $stat
  if [ "$next" = "$named" ]; then
    found="$next $5 ${20}"
    break
  fi
  if [ -z "$found" ] && is_agent "$next"; then
    found="$next $5 ${20}"
    [ -n "$named" ] || break
  fi
  next=$2 depth=$((depth + 1))
done
set -- $found
pid=$1 terminal=$2 start=$3
case $terminal:$start in :* | *: | *[!0123456789:]*) end ;; esac
# Codex can run its hooks in a process for all its windows. That one has no terminal, and the pane
# in its environment is that of any of them.
[ $((terminal >> 8 & 4095)) = 136 ] || end
terminal=/dev/pts/$((terminal & 255 | terminal >> 12 & 1048320))

case $agent:$word in
codex:end | opencode:*) ;;
codex:* | antigravity:* | *:stop)
  flags=" $(read_event) "
  case $flags in *' read '*) ;; *) end ;; esac
  # The states are those of the main agent.
  case $flags in *' sub '*) exit 0 ;; esac
  ;;
esac
case $word:$flags in
stop:*' failed '*) state=error:none again= ;;
stop:*' canceled '*) state=idle:none again= ;;
stop:*' busy '*) state=working:background again= ;;
response:*' failed '*) ;;
response:*) end ;;
esac

# tmux itself compares, so nothing can come between that and the change. Every change of an option
# makes it draw the screen of each client anew. A late event does not replace a newer one, unless
# that is of another process, or of a clock that was put back since then.
old='#{@mremotex_status}' first='#{=21:@mremotex_status}'
any='1:???????????????????'
mine=$pid:$start
new="#{||:#{<=:$first,1:$stamp},#{>=:$first,1:$((seconds + 60))$nanos}}"
new="#{||:$new,#{?#{m:*:$mine,$old},,1}}"
if [ -z "$again" ]; then
  new="#{&&:$new,#{?#{m:$any:$agent:$state:$mine,$old},,1}}"
fi
if [ "$word" = waiting ]; then
  # Qwen says this after every turn, and after one that was stopped it says nothing else. A job
  # in the background still works then.
  busy="#{m:$any:$agent:working:none:$mine,$old}"
  new="#{&&:$new,#{||:$busy,#{m:$any:$agent:blocked:*:$mine,$old}}}"
fi
limit='timeout -s KILL 1'
command -v timeout >/dev/null || limit=
$limit tmux if-shell -F -t "%$pane" "#{&&:#{==:#{pane_tty},$terminal},$new}" \
  "set-option -p -t '%$pane' @mremotex_status '1:$stamp:$agent:$state:$mine'" </dev/null
[ -n "$flags" ] || end
}
