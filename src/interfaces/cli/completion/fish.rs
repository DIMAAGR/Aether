//! Fish completion script wired to `aether __complete`.

pub(crate) const SCRIPT: &str = r#"function __aether_complete
    set -l tokens (commandline -opc)
    set -e tokens[1]
    set -l cur (commandline -ct)
    aether __complete $tokens $cur 2>/dev/null
end

complete -c aether -f -a '(__aether_complete)'
"#;
