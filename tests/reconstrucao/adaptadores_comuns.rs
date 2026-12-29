#[test]
fn preferences_keep_distinct_grammars() {
    use aether::display::{GraphicsEngine, WindowShape};

    assert_eq!(
        GraphicsEngine::parse(" \tZePhYr\u{2003}"),
        Some(GraphicsEngine::Zephyr)
    );
    assert_eq!(GraphicsEngine::parse("legacy\0"), None);
    for shape in [WindowShape::Wide, WindowShape::Tall] {
        assert_eq!(WindowShape::parse(shape.as_str()), Some(shape));
        assert_eq!(WindowShape::parse(&format!(" {} ", shape.as_str())), None);
    }
}
