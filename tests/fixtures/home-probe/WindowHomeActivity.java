package dev.aether.home;

// Android draws its ordinary decor. No application layout, animation or wallpaper.
public final class WindowHomeActivity extends HomeActivity {
    @Override protected boolean transientHome() { return false; }
}
