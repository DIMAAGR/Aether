#[test]
fn trailing_slash_cannot_hide_container_link() {
    use aether::environment::{Rule, validate};
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, symlink},
        path::Path,
    };

    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("aet-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let direct = validate(&root).err().map(|e| e.rule);
    let link = root.join("alias.aet");
    symlink(".", &link).unwrap();
    let indirect = validate(&link.join("")).err().map(|e| e.rule);
    fs::remove_file(link).unwrap();
    fs::remove_dir(root).unwrap();
    assert_eq!(direct, Some(Rule::ManifestMissing));
    assert_eq!(indirect, Some(Rule::Link));
}
