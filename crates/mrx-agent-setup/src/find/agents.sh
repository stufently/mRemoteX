# Looks for agents and reads their settings. Changes nothing. Every value stands behind the mark $n
# and a letter; "typed" adds the folders that a person has given.
say() {
  printf '%s' "$n$1"
}
max=1048576 left=4194304
programs=$nl places=$nl

# What a program says to --version in so many seconds. Then it ends with all that it has started: one of
# those would keep our pipe open. `timeout` does not end them everywhere.
version() { # path, seconds
  {
    setsid "$1" --version </dev/null &
    asked=$!
    {
      sleep "$2"
      kill -9 "-$asked"
    } >/dev/null &
    wait $asked
    kill $!
    kill -9 "-$asked"
  } 2>/dev/null | head -c 300
}

# All are asked at the same time.
program() { # agent, path
  [ -f "$2" ] && [ -x "$2" ] || return 1
  case $2 in *"$nl"*) return 1 ;; esac
  target=$(readlink -f "$2")
  case $programs in *"$nl$1:$target$nl"*) return 0 ;; esac
  programs=$programs$1:$target$nl
  # Antigravity needs more than five for its first start on a server.
  seconds=5
  [ "$1" != antigravity ] || seconds=15
  (
    answer=$(version "$2" $seconds)
    say "V$1${n}p$2${n}v$answer"
  ) &
}

programs_in() { # folder
  program claude "$1/claude"
  program codex "$1/codex"
  program antigravity "$1/agy"
  program qwen "$1/qwen"
  program opencode "$1/opencode"
  program opencode "$1/opencode2"
}

# Of the many versions of node only the newest one that has the agent: old ones stay for years.
in_nvm() { # agent, name
  for version in $(ls -1t "$HOME/.nvm/versions/node" 2>/dev/null | tr '\n' ' '); do
    ! program "$1" "$HOME/.nvm/versions/node/$version/bin/$2" || return
  done
}

place() { # agent, folder
  folder=$2
  case $folder in '~/'*) folder=$HOME/${folder#??} ;; esac
  case $folder in *"$nl"* | [!/]* | '') return ;; esac
  while [ "$folder" != "${folder%/}" ]; do folder=${folder%/}; done
  case $places in *"$nl$1:$folder$nl"*) return ;; esac
  [ -z "$folder" ] || places=$places$1:$folder$nl
}

# The folder that everybody has, if it is there or nothing else is known of the agent.
usual() { # agent, folder
  if [ ! -d "$2" ]; then
    case $programs in *"$nl$1:"*) ;; *) return ;; esac
    case $places in *"$nl$1:"*) return ;; esac
  fi
  place "$1" "$2"
}

# The settings of agents that run now: a script that starts one can give it another folder. Of their
# environment only these names are read.
of_process() { # folder in /proc
  read -r name <"$1/comm" || return
  case $name in
  claude) agent=claude variables=CLAUDE_CONFIG_DIR ;;
  codex) agent=codex variables=CODEX_HOME ;;
  opencode | opencode2) agent=opencode variables='OPENCODE_CONFIG_DIR XDG_CONFIG_HOME' ;;
  node* | MainThread | bun | qwen)
    tr '\0' '\n' <"$1/cmdline" | grep -q '/qwen$' || return
    agent=qwen variables=QWEN_HOME
    ;;
  *) return ;;
  esac
  facts "$1"
  [ "$user" = "$me" ] || return
  # One that is in none of the folders above. An old one can still run when there is a new one. A
  # program with another name is node, for example, and would say the version of node.
  exe=$(readlink "$1/exe")
  case $programs in
  *"$nl$agent:"*) ;;
  *) [ $agent = qwen ] || [ "${exe##*/}" != "$name" ] || program $agent "$exe" ;;
  esac
  for name in $variables; do
    folder=$(tr '\0' '\n' <"$1/environ" | sed -n "s/^$name=//p" | head -n 1)
    [ -n "$folder" ] || continue
    [ "$name" != XDG_CONFIG_HOME ] || folder=$folder/opencode
    [ ! -d "$folder" ] || place "$agent" "$folder"
    return
  done
}
