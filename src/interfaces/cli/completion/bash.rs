//! Bash completion script wired to `aether __complete`.

pub(crate) const SCRIPT: &str = r#"_aether_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}"
  local -a args=()
  local i
  for ((i = 1; i <= COMP_CWORD; i++)); do
    args+=("${COMP_WORDS[i]}")
  done
  local IFS=$'\n'
  local lines
  lines="$("${COMP_WORDS[0]}" __complete "${args[@]}" 2>/dev/null | cut -f1)"
  COMPREPLY=()
  local line
  while IFS= read -r line; do
    [[ -n "$line" ]] && COMPREPLY+=("$line")
  done <<< "$lines"
}
complete -F _aether_complete aether
"#;
