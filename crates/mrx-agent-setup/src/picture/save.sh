# Saves the standard input as a picture. Before this stand n (the mark), random, kind and size.
LC_ALL=C; export LC_ALL
umask 077

save() {
  new=
  trap '[ -z "$new" ] || rm -f "$new"' EXIT
  trap 'exit 1' HUP INT TERM PIPE
  case $HOME in /*) ;; *) return 1 ;; esac
  base=$HOME/.cache/mremotex folder=$HOME/.cache/mremotex/images
  mkdir -p "$HOME/.cache" </dev/null || return 1
  for each in "$base" "$folder"; do
    # A link could lead to a folder that others read.
    [ ! -L "$each" ] || return 1
    [ -d "$each" ] || mkdir "$each" </dev/null || [ -d "$each" ] || return 1
  done
  chmod 700 "$folder" </dev/null || return 1

  # Pictures of more than seven days. Only files with exactly our names, and only in this folder.
  d='[0-9]' h='[0-9a-f]'
  d=$d$d h=$h$h$h$h
  name=paste-$d$d$d$d-$d$d$d-$h$h$h$h
  find "$folder/." ! -name . -prune -type f \( -name "$name.png" -o -name "$name.jpg" \
    -o -name "$name.gif" -o -name "$name.webp" -o -name ".$name.part" \) -mtime +6 \
    -exec rm -f {} \; </dev/null 2>/dev/null

  name=paste-$(date +%Y%m%d-%H%M%S </dev/null)-$random
  file=$folder/$name.$kind part=$folder/.$name.part
  # Only a file that was not there.
  (set -C; : >"$part") || return 1
  new=$part
  cat >>"$new" || return 1
  # The end of the connection looks like the end of the picture.
  [ "$(($(wc -c <"$new")))" = "$size" ] || return 1
  [ ! -e "$file" ] && [ ! -L "$file" ] || return 1
  # A link to the same file never takes the place of another one. Not every disk has them.
  ln "$new" "$file" </dev/null 2>/dev/null || mv "$new" "$file" </dev/null || return 1
  printf '%s\n' "${n}SAVED$file"
}

{ errors=$(save 2>&1 >&3) || case $errors in
  *'No space left'* | *'uota exceeded'*) echo "${n}FULL" ;;
  *) echo "${n}FAILED" ;;
esac; } 3>&1
