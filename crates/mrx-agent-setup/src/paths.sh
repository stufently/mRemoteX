# For the search and for the writing. Text of others is only in variables and on pipes: the arguments
# of a program are for all users of the server to see.
umask 077
set -f
LC_ALL=C
export LC_ALL
IFS=' '
nl='
'
base=$HOME/.mremotex

# What is missing here, or nothing.
unfit() {
  [ "$(uname -s 2>/dev/null)" = Linux ] && [ -r /proc/self/stat ] || {
    echo system
    return
  }
  case $HOME in *"$nl"* | [!/]* | / | '')
    echo home
    return
    ;;
  esac
  [ -d "$HOME" ] || echo home
  # In a shell where this is a program, its arguments would show the settings.
  [ "$(command -v printf)" = printf ] || echo printf
  for tool in awk cat chmod cmp cp date grep head id ls mkdir mv readlink rm rmdir sed setsid sleep tr wc; do
    command -v "$tool" >/dev/null 2>&1 || echo "$tool"
  done
}

# Where the file is after all links, into $real, also if it is not there yet. Not 0: a link leads to
# nothing.
resolve() {
  real= rest= near=$1
  while [ ! -e "$near" ]; do
    [ ! -L "$near" ] || return 1
    rest=/${near##*/}$rest near=${near%/*}
    [ -n "$near" ] || near=/
  done
  real=$(readlink -f "$near" && echo x) || return 1
  real=${real%"${nl}x"}
  real=${real%/}$rest
}

# The rights, the number of names, the owner and the group of a file.
facts() {
  set -- $(ls -ldn "$1" 2>/dev/null)
  rights=$1 names=$2 owner=$3:$4 user=$3
}

# Whether it is an ordinary file of this user, with one name, that can be read and replaced.
is_plain() {
  [ -f "$1" ] && [ ! -L "$1" ] && [ -r "$1" ] && [ -w "$1" ] && [ -w "${1%/*}" ] || return 1
  facts "$1"
  [ "$names" = 1 ] && [ "$user" = "$(id -u)" ]
}
