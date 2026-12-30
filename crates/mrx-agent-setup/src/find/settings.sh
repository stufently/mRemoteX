# What is in a folder with settings.
# Where a link itself leads, before other links on the way.
next_hop() { # link
  hop=$(readlink "$1")
  case $hop in /*) ;; *) hop=${1%/*}/$hop ;; esac
  hop=$(readlink -f "${hop%/*}")/${hop##*/}
}

# Another folder of the same agent whose things are in this one, too: a link here leads into it. If
# the links of both lead to a third place, the usual folder of the agent is the first one. A file of
# its own would not be what the person has meant here, and can keep the agent from starting.
shared() { # agent, folder
  own=$(readlink -f "$2") usual=$(readlink -f "$HOME/.$1")
  IFS=$nl
  for entry in $places; do
    other=${entry#*:}
    [ "${entry%%:*}" = "$1" ] && [ -d "$other" ] || continue
    other=$(readlink -f "$other")
    [ "$other" != "$own" ] || continue
    set +f
    for link in "$own"/* "$own"/.[!.]*; do
      [ -L "$link" ] && target=$(readlink -f "$link") || continue
      next_hop "$link"
      case $hop in
      "$other"/*) ;;
      *) [ "$other" = "$usual" ] && [ "$target" = "$(readlink -f "$other/${link##*/}")" ] || continue ;;
      esac
      say "s${entry#*:}"
      break 2
    done
    set -f
  done
  set -f
  IFS=' '
}

content() { # path
  size=$(($(wc -c <"$1")))
  if [ "$size" -gt $max ] || [ "$size" -gt $left ]; then
    say klarge
  else
    left=$((left - size))
    say kfile
    say c
    head -c $((max + 1)) "$1"
  fi
}

# Whether a switch is on in one of the files. They can have keys, so only the answer is told.
is_on() { # name, files
  switch="\"$1\"[[:space:]]*:[[:space:]]*true"
  shift
  cat "$@" 2>/dev/null | tr '\n' ' ' | grep -q "$switch"
}

notes() { # agent, folder
  case $1 in
  claude)
    set +f
    set -- /etc/claude-code/managed-settings.json /etc/claude-code/managed-settings.d/*.json
    set -f
    ! is_on disableAllHooks "$@" || say woff
    ! is_on allowManagedHooksOnly "$@" || say wmanaged
    ;;
  qwen) ! is_on disableAllHooks /etc/qwen-code/settings.json || say woff ;;
  codex)
    set -- $(awk '
      /^[ \t]*\[/ {
        table = $0
        sub(/#.*/, "", table)
        gsub(/[][ \t\r"]/, "", table)
        if (table ~ /^hooks/ && table !~ /^hooks\.state/) inline = 1
        next
      }
      table == "features" && /^[ \t]*"?hooks"?[ \t]*=[ \t]*false/ { off = 1 }
      table == "" && /^[ \t]*features[ \t]*(\.|=.*[{, \t])[ \t]*hooks[ \t]*=[ \t]*false/ { off = 1 }
      table == "" && /^[ \t]*hooks[ \t]*[.=]/ { inline = 1 }
      END { print (off ? "woff " : "") (inline ? "winline" : "") }' "$2/config.toml" 2>/dev/null)
    for note in "$@"; do say "$note"; done
    ;;
  esac
}

show() { # agent, folder
  case $1 in
  claude | qwen) path=$2/settings.json ;;
  codex | antigravity) path=$2/hooks.json ;;
  opencode) path=$2/plugins/mremotex/tui.ts ;;
  esac
  say "P$1${n}f$2${n}n$path"
  if ! resolve "$path"; then
    say kbroken
    return
  fi
  say "r$real"
  [ ! -L "$path" ] || say l
  if [ ! -e "$real" ]; then
    say kmissing
    case $1 in claude | codex | qwen) [ ! -d "$2" ] || shared "$1" "$2" ;; esac
  elif is_plain "$real"; then
    content "$real"
  else
    say kother
  fi
  notes "$1" "$2"
}

find_all() {
  missing=$(unfit)
  if [ -n "$missing" ]; then
    say "U$missing"
    return
  fi
  me=$(id -u)
  IFS=:
  for folder in $PATH; do
    IFS=' '
    case $folder in /*) programs_in "$folder" ;; esac
  done
  IFS=' '
  for folder in .local/bin bin .npm-global/bin .bun/bin .volta/bin .local/share/pnpm .opencode/bin .claude/local; do
    programs_in "$HOME/$folder"
  done
  in_nvm claude claude
  in_nvm codex codex
  in_nvm qwen qwen
  in_nvm opencode opencode

  place claude "$CLAUDE_CONFIG_DIR"
  place codex "$CODEX_HOME"
  place qwen "$QWEN_HOME"
  config=${XDG_CONFIG_HOME:-$HOME/.config}
  place opencode "$OPENCODE_CONFIG_DIR"
  set +f
  for process in /proc/[0-9]*; do of_process "$process" 2>/dev/null; done
  set -f
  typed
  usual claude "$HOME/.claude"
  usual codex "$HOME/.codex"
  usual antigravity "$HOME/.gemini/config"
  usual qwen "$HOME/.qwen"
  usual opencode "$config/opencode"

  # Nobody else may print into the middle of a file.
  wait
  say "H$HOME"
  say S
  path=$base/agent-status.sh
  if [ -L "$base" ] || [ -L "$path" ]; then
    say kother
  elif [ ! -e "$path" ]; then
    say kmissing
  elif is_plain "$path"; then
    content "$path"
  else
    say kother
  fi
  IFS=$nl
  for entry in $places; do
    IFS=' '
    show "${entry%%:*}" "${entry#*:}"
  done
  IFS=' '
}
