package org.example.render;

import android.app.Activity;
import android.content.Context;
import android.graphics.*;
import android.hardware.HardwareBuffer;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;

/**
 * Prints one line per case, with values that do not depend on the size of the
 * screen, so the same APK can be compared between two systems.
 */
public final class RenderActivity extends Activity {
    interface Case { Object run() throws Throwable; }

    private final Handler main = new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private Bitmap hardware;
    private TextureView texture;
    private SurfaceView surface;
    private Picture picture;

    private static void say(String name, Case test) {
        Object value;
        try {
            value = test.run();
        } catch (Throwable failure) {
            value = failure.getClass().getSimpleName() + ": " + failure.getMessage();
        }
        Log.i("RenderProbe", name + "=" + value);
    }

    private static String hex(int color) { return Integer.toHexString(color); }

    private static Bitmap flat(int color) {
        Bitmap bitmap = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888);
        bitmap.eraseColor(color);
        return bitmap;
    }

    private static byte[] png(int color) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        flat(color).compress(Bitmap.CompressFormat.PNG, 100, out);
        return out.toByteArray();
    }

    private static String describe(Bitmap bitmap) {
        if (bitmap == null) return "null";
        Bitmap plain = bitmap.copy(Bitmap.Config.ARGB_8888, false);
        return bitmap.getConfig() + " mutable=" + bitmap.isMutable()
                + " " + (plain == null ? "unreadable" : hex(plain.getPixel(20, 20)));
    }

    private View add(View view, int row) {
        FrameLayout.LayoutParams at = new FrameLayout.LayoutParams(200, 100);
        at.leftMargin = 100;
        at.topMargin = 200 + row * 160;
        root.addView(view, at);
        return view;
    }

    private View plain(int color) {
        View view = new View(this);
        view.setBackgroundColor(color);
        return view;
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        root = new FrameLayout(this);
        root.setBackgroundColor(Color.WHITE);
        setContentView(root);
        say("copy", () -> describe(hardware = flat(0xff2040c0).copy(Bitmap.Config.HARDWARE, false)));
        say("buffer", () -> {
            HardwareBuffer buffer = hardware.getHardwareBuffer();
            return buffer.getWidth() + "x" + buffer.getHeight() + " format=" + buffer.getFormat();
        });
        say("decoder", () -> describe(ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(png(0xff10a020))))));
        say("factory", () -> {
            BitmapFactory.Options options = new BitmapFactory.Options();
            options.inPreferredConfig = Bitmap.Config.HARDWARE;
            byte[] data = png(0xffa01020);
            return describe(BitmapFactory.decodeByteArray(data, 0, data.length, options));
        });
        say("picture", () -> {
            picture = new Picture();
            picture.beginRecording(40, 40).drawColor(0xff306090);
            picture.endRecording();
            return describe(Bitmap.createBitmap(picture));
        });
        say("software", () -> {
            new Canvas(flat(0)).drawBitmap(hardware, 0, 0, null);
            return "drawn";
        });

        add(new View(this) {
            private boolean told;
            @Override protected void onDraw(Canvas canvas) {
                if (!told) say("canvas", () -> "accelerated=" + canvas.isHardwareAccelerated() + " " + isHardwareAccelerated());
                told = true;
                if (hardware != null) canvas.drawBitmap(hardware, null, new Rect(0, 0, getWidth(), getHeight()), null);
            }
        }, 0);
        texture = new TextureView(this);
        add(texture, 1);
        surface = new SurfaceView(this);
        add(surface, 2);
        View blurred = plain(0xff000000);
        blurred.setRenderEffect(RenderEffect.createBlurEffect(12, 12, Shader.TileMode.DECAL));
        add(blurred, 3);
        View raised = plain(0xffffffff);
        raised.setElevation(24);
        add(raised, 4);
        View layer = plain(0xffff0000);
        layer.setLayerType(View.LAYER_TYPE_HARDWARE, null);
        layer.setAlpha(.5f);
        add(layer, 5);
        add(new View(this) {
            private final Paint paint = new Paint();
            @Override protected void onDraw(Canvas canvas) {
                RuntimeShader shader = new RuntimeShader("uniform float2 size; half4 main(float2 at) {"
                        + " return at.x < size.x / 2 ? half4(0, 1, 0, 1) : half4(0, 0, 1, 1); }");
                shader.setFloatUniform("size", getWidth(), getHeight());
                paint.setShader(shader);
                canvas.drawRect(0, 0, getWidth(), getHeight(), paint);
            }
        }, 6);
        main.postDelayed(this::draw, 1500);
    }

    private void draw() {
        say("texture", () -> {
            Canvas canvas = texture.lockCanvas();
            canvas.drawColor(0xffc08010);
            texture.unlockCanvasAndPost(canvas);
            return "accelerated=" + canvas.isHardwareAccelerated();
        });
        say("surface", () -> {
            Canvas canvas = surface.getHolder().lockCanvas();
            canvas.drawColor(0xff108080);
            surface.getHolder().unlockCanvasAndPost(canvas);
            return "drawn";
        });
        main.postDelayed(this::look, 700);
    }

    private void look() {
        say("texture-bitmap", () -> describe(texture.getBitmap(40, 40)));
        Bitmap window = Bitmap.createBitmap(root.getWidth(), root.getHeight(), Bitmap.Config.ARGB_8888);
        Bitmap child = flat(0);
        say("copy-window", () -> {
            int[] at = new int[2];
            root.getLocationInWindow(at);
            Rect area = new Rect(at[0], at[1], at[0] + root.getWidth(), at[1] + root.getHeight());
            PixelCopy.request(getWindow(), area, window, result -> { report(window, result); second(child); }, main);
            return "asked";
        });
    }

    private void second(Bitmap child) {
        say("copy-surface", () -> {
            PixelCopy.request(surface, child, result -> {
                say("surface-pixels", () -> result + " " + hex(child.getPixel(20, 20)));
                Log.i("RenderProbe", "end=true");
            }, main);
            return "asked";
        });
    }

    private void report(Bitmap window, int result) {
        say("window-pixels", () -> result + " bitmap=" + at(window, 0) + " texture=" + at(window, 1)
                + " blur-inside=" + at(window, 3) + " layer=" + at(window, 5));
        say("shader", () -> hex(window.getPixel(150, 200 + 6 * 160 + 50)) + " " + hex(window.getPixel(250, 200 + 6 * 160 + 50)));
        say("blur-edge", () -> {
            int edge = Color.red(window.getPixel(200, 200 + 3 * 160));
            return edge > 40 && edge < 215;
        });
        say("shadow", () -> Color.red(window.getPixel(200, 200 + 4 * 160 + 104)) < 255);
    }

    private static String at(Bitmap window, int row) { return hex(window.getPixel(200, 200 + row * 160 + 50)); }
}
