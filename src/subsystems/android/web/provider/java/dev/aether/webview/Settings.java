package dev.aether.webview;

import android.util.Log;
import android.webkit.WebSettings;
import java.util.HashMap;
import java.util.Map;
import java.util.function.BiConsumer;

/**
 * What an app sets and reads back. Only the names in {@link #APPLIED} reach
 * the page. The others are kept, and the log says that they change nothing.
 */
final class Settings extends WebSettings {
    private static final java.util.Set<String> APPLIED = java.util.Set.of("BlockNetworkLoads", "JavaScriptCanOpenWindowsAutomatically", "JavaScriptEnabled", "MediaPlaybackRequiresUserGesture", "TextZoom", "UserAgentString");

    private final Map<String, Object> values = new HashMap<>();
    private final BiConsumer<String, Object> apply;

    Settings(BiConsumer<String, Object> apply) {
        this.apply = apply;
    }

    private synchronized void set(String name, Object value) {
        Object before = values.put(name, value);
        if (java.util.Objects.equals(before, value)) return;
        if (APPLIED.contains(name)) apply.accept(name, value);
        else if (before == null) Log.d(Factory.TAG, "setting kept without effect: " + name);
    }

    @SuppressWarnings("unchecked")
    private synchronized <T> T get(String name, T unset) {
        Object value = values.get(name);
        return value == null ? unset : (T) value;
    }

    @Override
    public void setSupportZoom(boolean value) {
        set("SupportZoom", value);
    }

    @Override
    public boolean supportZoom() {
        return get("SupportZoom", true);
    }

    @Override
    public void setMediaPlaybackRequiresUserGesture(boolean value) {
        set("MediaPlaybackRequiresUserGesture", value);
    }

    @Override
    public boolean getMediaPlaybackRequiresUserGesture() {
        return get("MediaPlaybackRequiresUserGesture", true);
    }

    @Override
    public void setBuiltInZoomControls(boolean value) {
        set("BuiltInZoomControls", value);
    }

    @Override
    public boolean getBuiltInZoomControls() {
        return get("BuiltInZoomControls", false);
    }

    @Override
    public void setDisplayZoomControls(boolean value) {
        set("DisplayZoomControls", value);
    }

    @Override
    public boolean getDisplayZoomControls() {
        return get("DisplayZoomControls", true);
    }

    @Override
    public void setAllowFileAccess(boolean value) {
        set("AllowFileAccess", value);
    }

    @Override
    public boolean getAllowFileAccess() {
        return get("AllowFileAccess", false);
    }

    @Override
    public void setAllowContentAccess(boolean value) {
        set("AllowContentAccess", value);
    }

    @Override
    public boolean getAllowContentAccess() {
        return get("AllowContentAccess", true);
    }

    @Override
    public void setLoadWithOverviewMode(boolean value) {
        set("LoadWithOverviewMode", value);
    }

    @Override
    public boolean getLoadWithOverviewMode() {
        return get("LoadWithOverviewMode", false);
    }

    @Override
    public void setEnableSmoothTransition(boolean value) {
        set("SmoothTransition", value);
    }

    @Override
    public boolean enableSmoothTransition() {
        return get("SmoothTransition", false);
    }

    @Override
    public void setSaveFormData(boolean value) {
        set("SaveFormData", value);
    }

    @Override
    public boolean getSaveFormData() {
        return get("SaveFormData", false);
    }

    @Override
    public void setSavePassword(boolean value) {
        set("SavePassword", value);
    }

    @Override
    public boolean getSavePassword() {
        return get("SavePassword", false);
    }

    @Override
    public void setTextZoom(int value) {
        set("TextZoom", value);
    }

    @Override
    public int getTextZoom() {
        return get("TextZoom", 100);
    }

    @Override
    public void setDefaultZoom(ZoomDensity value) {
        set("DefaultZoom", value);
    }

    @Override
    public ZoomDensity getDefaultZoom() {
        return get("DefaultZoom", ZoomDensity.MEDIUM);
    }

    @Override
    public void setLightTouchEnabled(boolean value) {
        set("LightTouchEnabled", value);
    }

    @Override
    public boolean getLightTouchEnabled() {
        return get("LightTouchEnabled", false);
    }

    @Override
    public void setUseWideViewPort(boolean value) {
        set("UseWideViewPort", value);
    }

    @Override
    public boolean getUseWideViewPort() {
        return get("UseWideViewPort", false);
    }

    @Override
    public void setSupportMultipleWindows(boolean value) {
        set("SupportMultipleWindows", value);
    }

    @Override
    public boolean supportMultipleWindows() {
        return get("SupportMultipleWindows", false);
    }

    @Override
    public void setLayoutAlgorithm(LayoutAlgorithm value) {
        set("LayoutAlgorithm", value);
    }

    @Override
    public LayoutAlgorithm getLayoutAlgorithm() {
        return get("LayoutAlgorithm", LayoutAlgorithm.NARROW_COLUMNS);
    }

    @Override
    public void setStandardFontFamily(String value) {
        set("StandardFontFamily", value);
    }

    @Override
    public String getStandardFontFamily() {
        return get("StandardFontFamily", "sans-serif");
    }

    @Override
    public void setFixedFontFamily(String value) {
        set("FixedFontFamily", value);
    }

    @Override
    public String getFixedFontFamily() {
        return get("FixedFontFamily", "monospace");
    }

    @Override
    public void setSansSerifFontFamily(String value) {
        set("SansSerifFontFamily", value);
    }

    @Override
    public String getSansSerifFontFamily() {
        return get("SansSerifFontFamily", "sans-serif");
    }

    @Override
    public void setSerifFontFamily(String value) {
        set("SerifFontFamily", value);
    }

    @Override
    public String getSerifFontFamily() {
        return get("SerifFontFamily", "serif");
    }

    @Override
    public void setCursiveFontFamily(String value) {
        set("CursiveFontFamily", value);
    }

    @Override
    public String getCursiveFontFamily() {
        return get("CursiveFontFamily", "cursive");
    }

    @Override
    public void setFantasyFontFamily(String value) {
        set("FantasyFontFamily", value);
    }

    @Override
    public String getFantasyFontFamily() {
        return get("FantasyFontFamily", "fantasy");
    }

    @Override
    public void setMinimumFontSize(int value) {
        set("MinimumFontSize", value);
    }

    @Override
    public int getMinimumFontSize() {
        return get("MinimumFontSize", 8);
    }

    @Override
    public void setMinimumLogicalFontSize(int value) {
        set("MinimumLogicalFontSize", value);
    }

    @Override
    public int getMinimumLogicalFontSize() {
        return get("MinimumLogicalFontSize", 8);
    }

    @Override
    public void setDefaultFontSize(int value) {
        set("DefaultFontSize", value);
    }

    @Override
    public int getDefaultFontSize() {
        return get("DefaultFontSize", 16);
    }

    @Override
    public void setDefaultFixedFontSize(int value) {
        set("DefaultFixedFontSize", value);
    }

    @Override
    public int getDefaultFixedFontSize() {
        return get("DefaultFixedFontSize", 13);
    }

    @Override
    public void setLoadsImagesAutomatically(boolean value) {
        set("LoadsImagesAutomatically", value);
    }

    @Override
    public boolean getLoadsImagesAutomatically() {
        return get("LoadsImagesAutomatically", true);
    }

    @Override
    public void setBlockNetworkImage(boolean value) {
        set("BlockNetworkImage", value);
    }

    @Override
    public boolean getBlockNetworkImage() {
        return get("BlockNetworkImage", false);
    }

    @Override
    public void setBlockNetworkLoads(boolean value) {
        set("BlockNetworkLoads", value);
    }

    @Override
    public boolean getBlockNetworkLoads() {
        return get("BlockNetworkLoads", false);
    }

    @Override
    public void setJavaScriptEnabled(boolean value) {
        set("JavaScriptEnabled", value);
    }

    @Override
    public void setAllowUniversalAccessFromFileURLs(boolean value) {
        set("AllowUniversalAccessFromFileURLs", value);
    }

    @Override
    public void setAllowFileAccessFromFileURLs(boolean value) {
        set("AllowFileAccessFromFileURLs", value);
    }

    @Override
    public void setPluginState(PluginState value) {
        set("PluginState", value);
    }

    @Override
    public void setDatabasePath(String value) {
        set("DatabasePath", value);
    }

    @Override
    public void setGeolocationDatabasePath(String value) {
        set("GeolocationDatabasePath", value);
    }

    @Override
    public void setDatabaseEnabled(boolean value) {
        set("DatabaseEnabled", value);
    }

    @Override
    public void setDomStorageEnabled(boolean value) {
        set("DomStorageEnabled", value);
    }

    @Override
    public boolean getDomStorageEnabled() {
        return get("DomStorageEnabled", false);
    }

    @Override
    public String getDatabasePath() {
        return get("DatabasePath", "");
    }

    @Override
    public boolean getDatabaseEnabled() {
        return get("DatabaseEnabled", false);
    }

    @Override
    public void setGeolocationEnabled(boolean value) {
        set("GeolocationEnabled", value);
    }

    @Override
    public boolean getJavaScriptEnabled() {
        return get("JavaScriptEnabled", false);
    }

    @Override
    public boolean getAllowUniversalAccessFromFileURLs() {
        return get("AllowUniversalAccessFromFileURLs", false);
    }

    @Override
    public boolean getAllowFileAccessFromFileURLs() {
        return get("AllowFileAccessFromFileURLs", false);
    }

    @Override
    public PluginState getPluginState() {
        return get("PluginState", PluginState.OFF);
    }

    @Override
    public void setJavaScriptCanOpenWindowsAutomatically(boolean value) {
        set("JavaScriptCanOpenWindowsAutomatically", value);
    }

    @Override
    public boolean getJavaScriptCanOpenWindowsAutomatically() {
        return get("JavaScriptCanOpenWindowsAutomatically", false);
    }

    @Override
    public void setDefaultTextEncodingName(String value) {
        set("DefaultTextEncodingName", value);
    }

    @Override
    public String getDefaultTextEncodingName() {
        return get("DefaultTextEncodingName", "UTF-8");
    }

    @Override
    public void setUserAgentString(String value) {
        // Empty and null bring the default back.
        set("UserAgentString", value == null || value.isEmpty() ? Factory.userAgent() : value);
    }

    @Override
    public String getUserAgentString() {
        return get("UserAgentString", Factory.userAgent());
    }

    @Override
    public void setNeedInitialFocus(boolean value) {
        set("NeedInitialFocus", value);
    }

    @Override
    public void setRenderPriority(RenderPriority value) {
        set("RenderPriority", value);
    }

    @Override
    public void setCacheMode(int value) {
        set("CacheMode", value);
    }

    @Override
    public int getCacheMode() {
        return get("CacheMode", LOAD_DEFAULT);
    }

    @Override
    public void setMixedContentMode(int value) {
        set("MixedContentMode", value);
    }

    @Override
    public int getMixedContentMode() {
        return get("MixedContentMode", MIXED_CONTENT_NEVER_ALLOW);
    }

    @Override
    public void setOffscreenPreRaster(boolean value) {
        set("OffscreenPreRaster", value);
    }

    @Override
    public boolean getOffscreenPreRaster() {
        return get("OffscreenPreRaster", false);
    }

    @Override
    public void setSafeBrowsingEnabled(boolean value) {
        set("SafeBrowsingEnabled", value);
    }

    @Override
    public boolean getSafeBrowsingEnabled() {
        return get("SafeBrowsingEnabled", false);
    }

    @Override
    public void setDisabledActionModeMenuItems(int value) {
        set("DisabledActionModeMenuItems", value);
    }

    @Override
    public int getDisabledActionModeMenuItems() {
        return get("DisabledActionModeMenuItems", null);
    }
}
