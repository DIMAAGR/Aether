package dev.aether.webview;

import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Rect;
import android.graphics.drawable.ColorDrawable;
import android.os.Handler;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewParent;
import android.view.ViewTreeObserver;
import android.webkit.WebView;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Set;
import org.json.JSONObject;

/**
 * The place of a page on the screen. The Mac draws the page behind the picture
 * of the app, which is clear there, as a {@code SurfaceView} does. So what the
 * app draws over the page is seen over it. The app decides whether a touch is
 * of the page, and the Mac then gives the page its own event.
 */
public final class Surface implements ViewTreeObserver.OnPreDrawListener {
    static final Set<String> NOTHING = Set.of(
            "onProvideVirtualStructure", "onProvideAutofillVirtualStructure", "autofill",
            "onProvideContentCaptureStructure", "onCreateVirtualViewTranslationRequests",
            "onVirtualViewTranslationResponses", "dispatchCreateViewTranslationRequest",
            "getAccessibilityNodeProvider", "onInitializeAccessibilityNodeInfo",
            "onInitializeAccessibilityEvent", "setOverScrollMode", "setScrollBarStyle",
            "onDrawVerticalScrollBar", "onOverScrolled", "onConfigurationChanged",
            "onCreateInputConnection", "onDragEvent", "onKeyMultiple", "onKeyDown", "onKeyUp",
            "onMovedToDisplay", "onTrackballEvent", "requestChildRectangleOnScreen", "setLayerType",
            "preDispatchDraw", "onStartTemporaryDetach", "onFinishTemporaryDetach",
            "onActivityResult", "onCheckIsTextEditor", "onApplyWindowInsets",
            "onResolvePointerIcon", "computeScroll");
    /** Clears the window, through the layers of the views above. See FrameworkProbe. */
    private static final Method HOLE;

    static {
        Class<?> f = float.class;
        try {
            HOLE = Class.forName("FrameworkProbe", false, ClassLoader.getSystemClassLoader())
                    .getMethod("punchHole", Canvas.class, f, f, f, f);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private final WebView view;
    /** {@code WebView.PrivateAccess}, which the public SDK does not show. */
    private final Object access;
    private final Page page;
    private ViewTreeObserver observed;
    private String last = "";
    private int background = Color.WHITE;
    private int behind;
    private int contentWidth;
    private int contentHeight;
    /** The page scrolled, so it is not told to. */
    private boolean telling;

    Surface(WebView view, Object access, Page page) {
        this.view = view;
        this.access = access;
        this.page = page;
    }

    private Object original(String name, Class<?>[] types, Object... arguments) {
        try {
            Method method = access.getClass().getMethod(name, types);
            return method.invoke(access, arguments);
        } catch (InvocationTargetException e) {
            if (e.getCause() instanceof RuntimeException) throw (RuntimeException) e.getCause();
            throw new IllegalStateException(e.getCause());
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    void content(int width, int height) {
        contentWidth = width;
        if (height == contentHeight) return;
        contentHeight = height;
        // Android draws the view again, and apps look at the height then.
        view.invalidate();
        ViewGroup.LayoutParams wanted = view.getLayoutParams();
        if (wanted != null && wanted.height == ViewGroup.LayoutParams.WRAP_CONTENT) view.requestLayout();
    }

    /** Tells the Mac when the place changed, before the frame that shows it. */
    @Override
    public boolean onPreDraw() {
        place(view.isShown() && view.getWindowVisibility() == View.VISIBLE);
        color();
        return true;
    }

    /** A dialog takes the focus of this window when it opens, and gives it back. */
    public void onWindowFocusChanged(boolean focused) {
        view.post(() -> {
            if (observed != null) onPreDraw();
        });
    }

    void place(boolean shown) {
        int[] at = new int[2];
        Rect seen = new Rect();
        if (shown) {
            view.getLocationOnScreen(at);
            shown = view.getLocalVisibleRect(seen) && view.getWidth() > 0 && view.getHeight() > 0;
            // Android counts it from the top of the page and not of the view.
            seen.offset(-view.getScrollX(), -view.getScrollY());
        }
        JSONObject body = shown
                ? Link.body("shown", true, "x", at[0], "y", at[1],
                        "width", view.getWidth(), "height", view.getHeight(),
                        "left", seen.left, "top", seen.top, "right", seen.right, "bottom", seen.bottom,
                        "focused", view.hasFocus() && view.hasWindowFocus())
                : Link.body("shown", false);
        String now = body.toString();
        if (now.equals(last)) return;
        last = now;
        page.send(Kind.PLACE, body);
    }

    public void onAttachedToWindow() {
        observed = view.getViewTreeObserver();
        observed.addOnPreDrawListener(this);
        // The window needs an alpha to be clear anywhere.
        ViewParent parent = view.getParent();
        if (parent != null) parent.requestTransparentRegion(view);
    }

    private static int over(int above, int below) {
        Color top = Color.valueOf(above);
        Color under = Color.valueOf(below);
        float all = top.alpha() + under.alpha() * (1 - top.alpha());
        if (all == 0) return 0;
        float[] mixed = new float[3];
        for (int i = 0; i < 3; i++) {
            mixed[i] = (top.getComponent(i) * top.alpha()
                    + under.getComponent(i) * under.alpha() * (1 - top.alpha())) / all;
        }
        return Color.argb(all, mixed[0], mixed[1], mixed[2]);
    }

    /** What a page without a background shows: that of the view, or the one behind it. */
    private void color() {
        int seen = background;
        for (ViewParent at = view.getParent(); Color.alpha(seen) < 255 && at instanceof View; at = at.getParent()) {
            if (((View) at).getBackground() instanceof ColorDrawable) {
                seen = over(seen, ((ColorDrawable) ((View) at).getBackground()).getColor());
            }
        }
        seen |= 0xff000000;
        if (seen == behind) return;
        behind = seen;
        page.send(Kind.SETTING, Link.body("name", "Background", "value", seen & 0xffffff));
    }

    public void onDetachedFromWindow() {
        if (observed != null && observed.isAlive()) observed.removeOnPreDrawListener(this);
        observed = null;
        place(false);
    }

    public void onVisibilityChanged(View changed, int visibility) {
        // A view that leaves the screen may not cause another frame.
        if (observed != null && !view.isShown()) place(false);
    }

    public void onWindowVisibilityChanged(int visibility) {
        if (observed != null && visibility != View.VISIBLE) place(false);
    }

    public void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {}

    public void onDraw(Canvas canvas) {
        if (view.isHardwareAccelerated() && !canvas.isHardwareAccelerated()) {
            // A copy in a bitmap has no page behind it.
            if (Color.alpha(background) != 0) canvas.drawColor(background);
            return;
        }
        float x = view.getScrollX();
        float y = view.getScrollY();
        try {
            HOLE.invoke(null, canvas, x, y, x + view.getWidth(), y + view.getHeight());
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    public void setBackgroundColor(int color) {
        background = color;
        view.invalidate();
    }

    public void onMeasure(int widthSpec, int heightSpec) {
        int width = View.MeasureSpec.getSize(widthSpec);
        int height = View.MeasureSpec.getSize(heightSpec);
        int mode = View.MeasureSpec.getMode(heightSpec);
        if (mode == View.MeasureSpec.UNSPECIFIED) height = contentHeight;
        else if (mode == View.MeasureSpec.AT_MOST) height = Math.min(height, contentHeight);
        original("setMeasuredDimension", new Class<?>[] {int.class, int.class}, width, height);
    }

    public boolean setFrame(int left, int top, int right, int bottom) {
        Class<?> i = int.class;
        return (Boolean) original("super_setFrame", new Class<?>[] {i, i, i, i}, left, top, right, bottom);
    }

    public void setLayoutParams(ViewGroup.LayoutParams params) {
        original("super_setLayoutParams", new Class<?>[] {ViewGroup.LayoutParams.class}, params);
    }

    public boolean dispatchKeyEvent(KeyEvent event) {
        return (Boolean) original("super_dispatchKeyEvent", new Class<?>[] {KeyEvent.class}, event);
    }

    public boolean onHoverEvent(MotionEvent event) {
        return (Boolean) original("super_onHoverEvent", new Class<?>[] {MotionEvent.class}, event);
    }

    /** The Mac has the event that made this one, and gives it to the page. */
    private void point(String what, MotionEvent event) {
        page.send(Kind.POINTER, Link.body("what", what, "x", (double) event.getRawX(), "y", (double) event.getRawY()));
    }

    public boolean onTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            if (!view.hasFocus()) view.requestFocus();
            onPreDraw();
            point("down", event);
        } else if (event.getActionMasked() == MotionEvent.ACTION_CANCEL) {
            point("cancel", event);
        }
        return true;
    }

    public void onFocusChanged(boolean focused, int direction, Rect previous) {
        onWindowFocusChanged(focused);
    }

    void scrolled(int x, int y) {
        telling = true;
        try {
            original("super_scrollTo", new Class<?>[] {int.class, int.class}, x, y);
        } finally {
            telling = false;
        }
    }

    public void onScrollChanged(int left, int top, int oldLeft, int oldTop) {
        if (telling) return;
        page.send(Kind.SCROLL, Link.body("x", (double) left / page.getScale(), "y", (double) top / page.getScale()));
    }

    public int computeHorizontalScrollRange() {
        return Math.max(contentWidth, view.getWidth());
    }

    public int computeHorizontalScrollOffset() {
        return Math.max(view.getScrollX(), 0);
    }

    public int computeVerticalScrollRange() {
        return Math.max(contentHeight, view.getHeight());
    }

    public int computeVerticalScrollOffset() {
        return Math.max(view.getScrollY(), 0);
    }

    public int computeVerticalScrollExtent() {
        return view.getHeight();
    }

    public boolean onGenericMotionEvent(MotionEvent event) {
        ViewGroup.LayoutParams wanted = view.getLayoutParams();
        // As tall as its page: whoever holds it scrolls.
        boolean whole = wanted != null && wanted.height == ViewGroup.LayoutParams.WRAP_CONTENT;
        if (event.getActionMasked() == MotionEvent.ACTION_SCROLL && !whole
                && event.isFromSource(InputDevice.SOURCE_CLASS_POINTER)) {
            point("wheel", event);
            return true;
        }
        return (Boolean) original("super_onGenericMotionEvent", new Class<?>[] {MotionEvent.class}, event);
    }

    public boolean requestFocus(int direction, Rect previous) {
        return (Boolean) original("super_requestFocus", new Class<?>[] {int.class, Rect.class}, direction, previous);
    }

    public boolean performLongClick() {
        return (Boolean) original("super_performLongClick", new Class<?>[0]);
    }

    public boolean performAccessibilityAction(int action, android.os.Bundle arguments) {
        return (Boolean) original("super_performAccessibilityAction",
                new Class<?>[] {int.class, android.os.Bundle.class}, action, arguments);
    }

    public boolean shouldDelayChildPressedState() {
        return true;
    }

    public boolean isVisibleToUserForAutofill(int id) {
        return true;
    }

    public Handler getHandler(Handler original) {
        return original;
    }

    public View findFocus(View original) {
        return original;
    }
}
