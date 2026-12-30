# Our own script, $script, and what it has left behind. $new is its text.

is_our_script() { # file
  is_plain "$1" && head -n 1 "$1" | grep -q '^# mRemoteX, revision [0-9]*\.'
}

# As in take_away: the script gets another name first, and only then the last look. If it is not the
# text $new to the last byte, something in it can be of a person, and it stays under that name: $kept.
# Without the script a hook does nothing and says nothing.
spare_script() {
  real=$script kept=
  is_mine && put_aside "$script" || return 1
  if is_our_script "$kept" && { ! same "$new" "$kept" || rm -f "$kept"; }; then
    return
  fi
  take_name "$kept" "$script"
  return 1
}

put_script() {
  ! is_there "$script" || is_our_script "$script" || return 1
  rm -f "$script$new_end"
  printf '%s' "$new" >"$script$new_end" && chmod 700 "$script$new_end" &&
    same "$new" "$script$new_end" || return 1
  to_disk "$script$new_end"
  kept=
  if is_there "$script"; then
    spare_script
  else
    is_mine
  fi && take_name "$script$new_end" "$script" && return
  # A new one of somebody else keeps its name, and the old one the other name.
  is_there "$kept" && take_name "$kept" "$script"
  rm -f "$script$new_end"
  return 1
}

# After the entries: an agent that still has one of them finds nothing and goes on.
remove_script() {
  [ -z "$failed" ] && is_our_script "$script" && spare_script
}

# The states that hooks have left on the panes. An agent that has kept an entry still has its hooks,
# and its panes keep their states.
forget() { # agents
  command -v tmux >/dev/null 2>&1 || return
  $limit tmux list-panes -a -F '#{pane_id} #{@mremotex_status}' </dev/null |
    while IFS=' ' read -r pane value; do
      case $value in 1:*:*) ;; *) continue ;; esac
      value=${value#1:*:}
      case " $failed " in *" ${value%%:*} "*) continue ;; esac
      case " $1 " in
      *" ${value%%:*} "*) $limit tmux set-option -p -u -t "$pane" @mremotex_status </dev/null ;;
      esac
    done
}
