# One program at a time writes on this server.
lock=$base/lock held=

say() {
  printf '%s\n' "$n$1"
}

age() { # file; in seconds
  made=$(date -r "$1" +%s 2>/dev/null) && echo $(($(date +%s) - made))
}

# A lock of a program that was killed counts for a minute. Also one from the future does not count
# for ever: somebody has put the clock back.
is_old() {
  seconds=$(age "$1") || return 1
  [ "$seconds" -gt 60 ] || [ "$seconds" -lt -60 ]
}

# Behind a link are files of somebody else.
is_folder() {
  [ -d "$1" ] && [ ! -L "$1" ]
}

take_lock() {
  if ! mkdir "$lock" 2>/dev/null; then
    is_folder "$lock" || return 1
    is_old "$lock" || return 1
    # Of two that see the old lock one moves it away. The other one could move the new lock then.
    mv "$lock" "$lock-$n" 2>/dev/null || return 1
    if ! is_folder "$lock-$n" || ! is_old "$lock-$n"; then
      [ -e "$lock" ] || [ -L "$lock" ] || mv "$lock-$n" "$lock"
      return 1
    fi
    rm -f "$lock-$n/owner"
    rmdir "$lock-$n"
    mkdir "$lock" 2>/dev/null || return 1
  fi
  echo "$n" >"$lock/owner" || return 1
  held=1
}

# Also says that the lock is still in use.
is_mine() {
  [ -n "$held" ] && is_folder "$lock" && [ "$(cat "$lock/owner" 2>/dev/null)" = "$n" ] && touch "$lock"
}

leave() {
  [ -z "$held" ] || ! is_mine || {
    rm -f "$lock/owner"
    rmdir "$lock"
  }
  held=
}

begin() {
  limit='timeout -s KILL 5'
  command -v timeout >/dev/null 2>&1 || limit=
  ready= ready_to_remove=1
  [ -z "$(unfit)" ] || return 1
  [ -d "$base" ] || mkdir "$base" 2>/dev/null
  [ -d "$base" ] && [ ! -L "$base" ] || return 1
  facts "$base"
  [ "$user" = "$(id -u)" ] && chmod 700 "$base" || return 1
  if ! take_lock 2>/dev/null; then
    say BUSY
    return 1
  fi
  trap leave EXIT
  trap 'exit 1' HUP INT TERM PIPE
  ready=1
}

finish() {
  leave
  trap - EXIT
  rmdir "$base" 2>/dev/null
}
