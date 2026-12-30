# Changes the files that a person has agreed to. A file is only ever the old one or the whole new one:
# the new text gets a name of its own next to it and then takes its place.
script=$base/agent-status.sh record=$base/folders
new_end=.mremotex-new

same() { # text, file
  printf '%s' "$1" | cmp -s - "$2"
}

# The bytes have to be on the disk before the name, or a loss of power leaves an empty file.
to_disk() {
  $limit sync "$1" 2>/dev/null || :
}

make_folder() {
  [ ! -d "$1" ] || return 0
  [ -n "$1" ] && make_folder "${1%/*}" && mkdir "$1" || return 1
  # Only a folder that we have made can go away with our file.
  {
    cat "$record" 2>/dev/null
    printf '%s\n' "$1"
  } >"$record$new_end" && mv -f "$record$new_end" "$record"
}

drop_folders() { # from this one up
  folder=$1
  while grep -Fxq -e "$folder" "$record" && rmdir "$folder"; do
    grep -Fxv -e "$folder" "$record" >"$record$new_end"
    mv -f "$record$new_end" "$record"
    folder=${folder%/*}
  done
  [ -s "$record" ] || rm -f "$record"
}

# What is there now. Everything is looked at twice, the second time just before the change.
is_as_shown() {
  if [ -n "$had" ]; then
    is_plain "$real" && same "$old" "$real"
  else
    [ ! -e "$real" ] && [ ! -L "$real" ]
  fi
}

# A copy of the file with its rights and its owner, under the name $1.
copy() {
  rm -f "$1"
  facts "$real"
  was="$rights $owner"
  cp -p "$real" "$1" || return 1
  facts "$1"
  [ "$was" = "$rights $owner" ] && same "$old" "$1"
}

# Gives the new file this name, if nothing has it.
take_name() {
  [ ! -e "$1" ] && [ ! -L "$1" ] && mv -n "$real$new_end" "$1" && [ ! -e "$real$new_end" ]
}

# Keeps the old file under a name that nothing has yet.
keep() {
  name=$real.mremotex-$(date +%Y%m%d-%H%M%S) kept= number=1
  copy "$real$new_end" || return 1
  to_disk "$real$new_end"
  while ! take_name "$name"; do
    [ $number -lt 100 ] || return 1
    number=$((number + 1)) name=${name%"-$((number - 1))"}-$number
  done
  kept=$name
}

put() {
  if [ -n "$had" ]; then
    keep || return 1
    is_as_shown || return 2
    copy "$real$new_end" || return 1
  else
    make_folder "${real%/*}" || return 1
    rm -f "$real$new_end"
  fi
  printf '%s' "$new" >"$real$new_end" && same "$new" "$real$new_end" || return 1
  to_disk "$real$new_end"
  is_mine || return 1
  is_as_shown || return 2
  if [ -n "$had" ]; then
    mv -f "$real$new_end" "$real"
  else
    take_name "$real" || return 2
  fi
}

# One file. $had: there was one, with the text $old. $gone: there has to be none, otherwise $new.
# The answer: DONE, CHANGED since a person has seen it, or FAILED.
change() { # number of the step
  answer=FAILED kept=
  if [ -z "$ready" ]; then
    :
  elif ! resolve "$path" || [ "$real" != "$shown" ] || ! is_as_shown; then
    answer=CHANGED
    # The same text at the same place: the rights are others now.
    [ "$real" != "$shown" ] || [ -z "$had" ] || [ ! -f "$real" ] || ! same "$old" "$real" || answer=FAILED
  elif [ -n "$gone" ]; then
    if is_mine && rm -f "$real"; then
      answer=DONE
      drop_folders "${real%/*}"
    fi
  else
    put
    case $? in
    0) answer=DONE ;;
    2) answer=CHANGED ;;
    esac
    if [ $answer != DONE ]; then
      rm -f "$real$new_end"
      [ -z "$kept" ] || rm -f "$kept"
    fi
  fi 2>/dev/null
  [ $answer = DONE ] || ready_to_remove=
  say "W$1:$answer"
}

is_our_script() {
  is_plain "$script" && head -n 1 "$script" | grep -q '^# mRemoteX, revision [0-9]*\.'
}

put_script() {
  if [ -e "$script" ] || [ -L "$script" ]; then
    is_our_script || return 1
  fi
  rm -f "$script$new_end"
  printf '%s' "$new" >"$script$new_end" && chmod 700 "$script$new_end" &&
    same "$new" "$script$new_end" || return 1
  to_disk "$script$new_end"
  is_mine && mv -f "$script$new_end" "$script"
}

# After the entries: an agent that still has one of them finds nothing and goes on.
remove_script() {
  [ -n "$ready_to_remove" ] && is_our_script && is_mine && rm -f "$script"
}

# The states that hooks have left on the panes.
forget() { # agents
  command -v tmux >/dev/null 2>&1 || return
  $limit tmux list-panes -a -F '#{pane_id} #{@mremotex_status}' </dev/null |
    while IFS=' ' read -r pane value; do
      case $value in 1:*:*) ;; *) continue ;; esac
      value=${value#1:*:}
      case " $1 " in
      *" ${value%%:*} "*) $limit tmux set-option -p -u -t "$pane" @mremotex_status </dev/null ;;
      esac
    done
}
