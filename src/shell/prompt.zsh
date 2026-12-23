# Folder, git branch and status, time taken by commands of 2 s or more.
#   + staged   ! changed   ? untracked   = conflict   ⇡ ahead   ⇣ behind
zmodload zsh/datetime
autoload -Uz add-zsh-hook

_jsh_preexec() { typeset -g _jsh_start=$EPOCHREALTIME }

_jsh_precmd() {
  emulate -L zsh
  local out line branch oid marks ahead behind
  local -i secs staged changed untracked conflict
  # Shown through psvar, so a branch name is never run as prompt code.
  psvar=('' '' '')

  if [[ -n ${_jsh_start-} ]]; then
    (( secs = EPOCHREALTIME - _jsh_start ))
    unset _jsh_start
    if (( secs >= 2 )); then
      (( secs >= 3600 )) && psvar[3]+="$(( secs / 3600 ))h"
      (( secs >= 60 )) && psvar[3]+="$(( secs / 60 % 60 ))m"
      psvar[3]+="$(( secs % 60 ))s"
    fi
  fi

  out=$(GIT_OPTIONAL_LOCKS=0 command git status --porcelain=v2 --branch 2>/dev/null) || return 0
  for line in ${(f)out}; do
    case $line in
      '# branch.oid '*) oid=${line#\# branch.oid } ;;
      '# branch.head '*) branch=${line#\# branch.head } ;;
      '# branch.ab '*) ahead=${${line#*+}%% *} behind=${line##*-} ;;
      [12]' '*)
        [[ $line[3] != . ]] && staged=1
        [[ $line[4] != . ]] && changed=1 ;;
      'u '*) conflict=1 ;;
      '? '*) untracked=1 ;;
    esac
  done
  [[ $branch == '(detached)' ]] && branch=$oid[1,7]
  (( conflict )) && marks+='='
  (( staged )) && marks+='+'
  (( changed )) && marks+='!'
  (( untracked )) && marks+='?'
  (( ${ahead:-0} )) && marks+="⇡$ahead"
  (( ${behind:-0} )) && marks+="⇣$behind"
  psvar[1]=$branch
  psvar[2]=$marks
}

add-zsh-hook preexec _jsh_preexec
add-zsh-hook precmd _jsh_precmd

PROMPT=$'\n%B%F{@dir@}%3~%f%(1V. %F{@branch@}%1v%f.)%(2V. %F{@git@}%2v%f.)%b%(3V. took %B%F{@duration@}%3v%f%b.)\n%B%(?.%F{@ok@}.%F{@err@})❯%f%b '
