package org.example.graphicslab;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;

final class CanvasSink implements Sink {
    /** Red and green on top, blue and white below. */
    static final Bitmap IMAGE = Bitmap.createBitmap(new int[] {Scene.RED, Scene.GREEN, Scene.BLUE, Scene.WHITE}, 2, 2, Bitmap.Config.ARGB_8888);
    private final Paint paint = new Paint();
    private final RectF place = new RectF();
    Canvas canvas;

    CanvasSink() { paint.setFilterBitmap(false); }

    private Paint color(int color) { paint.setShader(null); paint.setColor(color); return paint; }
    @Override public void clear(int color) { canvas.drawColor(color); }
    @Override public void rect(float l, float t, float r, float b, int color) { canvas.drawRect(l, t, r, b, color(color)); }
    @Override public void line(float x0, float y0, float x1, float y1, float width, int color) {
        color(color).setStrokeWidth(width);
        canvas.drawLine(x0, y0, x1, y1, paint);
    }
    @Override public void circle(float x, float y, float radius, int color) { canvas.drawCircle(x, y, radius, color(color)); }
    @Override public void gradient(float l, float t, float r, float b, int from, int to) {
        color(0xffffffff).setShader(new LinearGradient(l, t, r, t, from, to, Shader.TileMode.CLAMP));
        canvas.drawRect(l, t, r, b, paint);
    }
    @Override public void image(float l, float t, float r, float b) { place.set(l, t, r, b); canvas.drawBitmap(IMAGE, null, place, color(0xffffffff)); }
    @Override public void rotate(float degrees, float x, float y) { canvas.save(); canvas.rotate(degrees, x, y); }
    @Override public void restore() { canvas.restore(); }
}
