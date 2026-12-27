package dev.aether.webview;

import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Rect;
import android.os.Handler;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.webkit.WebView;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Set;
import org.json.JSONObject;

/**
 * The place of a page on the screen. The Mac draws the page there and gives it
 * the mouse and the keyboard, so nothing is drawn or typed here.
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
            "onMovedToDisplay", "onWindowFocusChanged", "onFocusChanged", "onScrollChanged",
            "onTouchEvent", "onTrackballEvent", "requestChildRectangleOnScreen", "setLayerType",
            "preDispatchDraw", "onStartTemporaryDetach", "onFinishTemporaryDetach",
            "onActivityResult", "onCheckIsTextEditor", "onApplyWindowInsets",
            "onResolvePointerIcon", "computeScroll", "computeHorizontalScrollRange",
            "computeHorizontalScrollOffset", "computeVerticalScrollRange",
            "computeVerticalScrollOffset", "computeVerticalScrollExtent");

    private final WebView view;
    /** {@code WebView.PrivateAccess}, which the public SDK does not show. */
    private final Object access;
    private final Page page;
    private ViewTreeObserver observed;
    private String last = "";
    private int background = Color.WHITE;
    private int contentHeight;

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

    void height(int pixels) {
        if (pixels == contentHeight) return;
        contentHeight = pixels;
        ViewGroup.LayoutParams wanted = view.getLayoutParams();
        if (wanted != null && wanted.height == ViewGroup.LayoutParams.WRAP_CONTENT) view.requestLayout();
    }

    /** Tells the Mac when the place changed, before the frame that shows it. */
    @Override
    public boolean onPreDraw() {
        place(view.isShown() && view.getWindowVisibility() == View.VISIBLE);
        return true;
    }

    void place(boolean shown) {
        int[] at = new int[2];
        Rect seen = new Rect();
        if (shown) {
            view.getLocationOnScreen(at);
            shown = view.getLocalVisibleRect(seen) && view.getWidth() > 0 && view.getHeight() > 0;
        }
        JSONObject body = shown
                ? Link.body("shown", true, "x", at[0], "y", at[1],
                        "width", view.getWidth(), "height", view.getHeight(),
                        "left", seen.left, "top", seen.top, "right", seen.right, "bottom", seen.bottom)
                : Link.body("shown", false);
        String now = body.toString();
        if (now.equals(last)) return;
        last = now;
        page.send(Kind.PLACE, body);
    }

    public void onAttachedToWindow() {
        observed = view.getViewTreeObserver();
        observed.addOnPreDrawListener(this);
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
        if (Color.alpha(background) != 0) canvas.drawColor(background);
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

    public boolean onGenericMotionEvent(MotionEvent event) {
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
