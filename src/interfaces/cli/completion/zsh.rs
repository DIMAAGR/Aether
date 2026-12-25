//! Zsh completion script wired to `aether __complete`.

pub(crate) const SCRIPT: &str = r#"#compdef aether
_aether() {
  local -a words_after
  local -a items
  words_after=("${words[@]:1}")
  while IFS=$'\t' read -r val desc; do
    [[ -z "$val" ]] && continue
    local escaped_val="${val//:/\\:}"
    if [[ -n "$desc" ]]; then
      items+=("${escaped_val}:${desc}")
    else
      items+=("${escaped_val}")
    fi
  done < <("${words[1]}" __complete "${words_after[@]}" 2>/dev/null)
  if (( ${#items} > 0 )); then
    _describe 'aether' items
  fi
}
compdef _aether aether
"#;
