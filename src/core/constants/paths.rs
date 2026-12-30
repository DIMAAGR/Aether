//! Caminhos relativos à pasta pessoal. O consumidor resolve a origem e abre os diretórios.

pub(crate) const APPLICATION_SUPPORT: &str = "Library/Application Support/Aether";

#[cfg(test)]
mod reconstrucao {
    #[test]
    fn application_support_matches_managed_components() {
        let path = super::APPLICATION_SUPPORT;
        assert_eq!(path.as_bytes(), b"Library/Application Support/Aether");
        assert_eq!(
            path.split('/').collect::<Vec<_>>(),
            ["Library", "Application Support", "Aether"]
        );
    }
}
