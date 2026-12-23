# Folder, git branch and status, time taken by commands of 2 s or more (the
# time needs bash 4.4). Works with the bash 3.2 that macOS ships.
#   + staged   ! changed   ? untracked   = conflict   ⇡ ahead   ⇣ behind
_jsh_precmd() {
  local status=$? out line branch= oid= marks= ahead=0 behind=0
  local staged= changed= untracked= conflict= secs
  _jsh_branch= _jsh_marks= _jsh_took=
  if [ "$status" = 0 ]; then _jsh_color=$'\033[1;38;5;@ok@m'; else _jsh_color=$'\033[1;38;5;@err@m'; fi

  if [ -n "${_jsh_start-}" ]; then
    secs=$(( SECONDS - _jsh_start ))
    _jsh_start=
    if (( secs >= 2 )); then
      if (( secs >= 3600 )); then _jsh_took="$(( secs / 3600 ))h"; fi
      if (( secs >= 60 )); then _jsh_took="$_jsh_took$(( secs / 60 % 60 ))m"; fi
      _jsh_took="$_jsh_took$(( secs % 60 ))s"
    fi
  fi

  if out=$(GIT_OPTIONAL_LOCKS=0 command git status --porcelain=v2 --branch 2>/dev/null); then
    while IFS= read -r line; do
      case $line in
        '# branch.oid '*) oid=${line#\# branch.oid } ;;
        '# branch.head '*) branch=${line#\# branch.head } ;;
        '# branch.ab '*) ahead=${line#*+} ahead=${ahead%% *} behind=${line##*-} ;;
        [12]' '*)
          [ "${line:2:1}" = . ] || staged=+
          [ "${line:3:1}" = . ] || changed='!' ;;
        'u '*) conflict== ;;
        '? '*) untracked='?' ;;
      esac
    done <<< "$out"
    [ "$branch" = '(detached)' ] && branch=${oid:0:7}
    marks=$conflict$staged$changed$untracked
    [ "$ahead" = 0 ] || marks="${marks}⇡$ahead"
    [ "$behind" = 0 ] || marks="${marks}⇣$behind"
    _jsh_branch=$branch _jsh_marks=$marks
  fi
  return "$status"   # so other prompt commands still see it
}

# Runs first, while $? is still the last command's.
case "${PROMPT_COMMAND-}" in
  *_jsh_precmd*) ;;
  *) PROMPT_COMMAND="_jsh_precmd${PROMPT_COMMAND:+; $PROMPT_COMMAND}" ;;
esac
PROMPT_DIRTRIM=3
# Expands to nothing; notes when a command starts.
PS0='${_jsh_color:$((_jsh_start=SECONDS,0)):0}'
# Bash doesn't expand these variables' values again, so a branch name is never
# run as code.
PS1='\n\[\033[1;38;5;@dir@m\]\w\[\033[38;5;@branch@m\]${_jsh_branch:+ $_jsh_branch}\[\033[38;5;@git@m\]${_jsh_marks:+ $_jsh_marks}\[\033[0m\]${_jsh_took:+ took }\[\033[1;38;5;@duration@m\]$_jsh_took\[\033[0m\]\n\[$_jsh_color\]❯\[\033[0m\] '
