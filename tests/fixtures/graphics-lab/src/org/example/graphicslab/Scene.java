package org.example.graphicslab;

import android.graphics.Canvas;
import android.graphics.Paint;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Random;

/**
 * One scenario. The picture depends only on the load, the step and the size,
 * so that any run of it, anywhere, has the same expected pixels.
 */
abstract class Scene {
    static final int BACK = 0xff102030, RED = 0xffff0000, GREEN = 0xff00ff00, BLUE = 0xff0000ff, WHITE = 0xffffffff;

    /** Expected color at a place, and how far each channel may be from it. */
    static final class Point {
        final int x, y, color, tolerance;
        Point(float x, float y, int color, int tolerance) { this.x = (int) x; this.y = (int) y; this.color = color; this.tolerance = tolerance; }
    }

    abstract void draw(Sink s, int load, int step, int w, int h);
    abstract Point[] expect(int load, int step, int w, int h);
    /** Only Canvas has it: text and shadows are the work of the toolkit. */
    void canvasOnly(Canvas c, int load, int step, int w, int h) { }
    boolean needsCanvas() { return false; }
    /** Draws once and then asks for nothing. */
    boolean still() { return false; }

    /** Marks two corners. They show a flipped, shifted or cropped picture in any scene. */
    static void corners(Sink s, int w, int h) {
        s.rect(0, 0, 32, 32, RED);
        s.rect(w - 32, h - 32, w, h, BLUE);
    }
    static Point[] with(int w, int h, Point... more) {
        Point[] all = new Point[more.length + 4];
        all[0] = new Point(8, 8, RED, 0);
        all[1] = new Point(w - 8, h - 8, BLUE, 0);
        all[2] = new Point(8, h - 8, BACK, 0);
        all[3] = new Point(w - 8, 8, BACK, 0);
        System.arraycopy(more, 0, all, 4, more.length);
        return all;
    }
    /** Everything random stays in this band, away from the points that are checked. */
    static float inside(Random r, int size) { return size * (0.2f + 0.4f * r.nextFloat()); }

    static final Map<String, Scene> ALL = new LinkedHashMap<>();
    static {
        ALL.put("clear", new Scene() {
            int color(int step) { return 0xff000000 | (step * 40 % 256) << 16 | 0x40 << 8 | (255 - step * 40 % 256); }
            @Override void draw(Sink s, int load, int step, int w, int h) { for (int i = 0; i < load; ++i) s.clear(color(step)); }
            @Override Point[] expect(int load, int step, int w, int h) {
                return new Point[] {new Point(8, 8, color(step), 0), new Point(w / 2, h / 2, color(step), 0), new Point(w - 8, h - 8, color(step), 0)};
            }
        });
        ALL.put("lines", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                Random r = new Random(1);
                for (int i = 1; i < load; ++i)
                    s.line(inside(r, w), inside(r, h), inside(r, w) + step % 8, inside(r, h), 2, 0xff000000 | r.nextInt(1 << 24));
                s.line(w * 0.7f, h / 2 * 1f, w * 0.9f, h / 2 * 1f, 8, GREEN);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                return with(w, h, new Point(w * 0.8f, h / 2, GREEN, 0), new Point(w * 0.8f, h / 2 - 12, BACK, 0), new Point(w * 0.8f, h / 2 + 12, BACK, 0));
            }
        });
        ALL.put("rects", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                Random r = new Random(2);
                for (int i = 1; i < load; ++i) {
                    float x = inside(r, w), y = inside(r, h);
                    s.rect(x + step % 8, y, x + 24, y + 24, 0xff000000 | r.nextInt(1 << 24));
                }
                s.rect(w * 3 / 4, h / 4, w * 3 / 4 + 40, h / 4 + 40, GREEN);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                int x = w * 3 / 4, y = h / 4;
                return with(w, h, new Point(x, y, GREEN, 0), new Point(x + 39, y + 39, GREEN, 0), new Point(x - 1, y, BACK, 0),
                        new Point(x + 40, y + 39, BACK, 0), new Point(x, y - 1, BACK, 0), new Point(x + 39, y + 40, BACK, 0));
            }
        });
        ALL.put("circles", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                Random r = new Random(3);
                for (int i = 1; i < load; ++i) s.circle(inside(r, w), inside(r, h), 8 + step % 8, 0xff000000 | r.nextInt(1 << 24));
                s.circle(w * 0.8f, h / 2, 40, GREEN);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                return with(w, h, new Point(w * 0.8f, h / 2, GREEN, 0), new Point(w * 0.8f + 34, h / 2, GREEN, 0),
                        new Point(w * 0.8f + 46, h / 2, BACK, 0), new Point(w * 0.8f + 34, h / 2 + 34, BACK, 0));
            }
        });
        // Layers of half red, then half green, over black: each result follows from the one before.
        ALL.put("alpha", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(0xff000000);
                for (int i = 0; i < load; ++i) s.rect(0, 0, w, h, (i & 1) == 0 ? 0x80ff0000 : 0x8000ff00);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                float red = 0, green = 0, a = 128 / 255f;
                for (int i = 0; i < load; ++i) { red = red * (1 - a) + ((i & 1) == 0 ? 255 * a : 0); green = green * (1 - a) + ((i & 1) == 0 ? 0 : 255 * a); }
                int color = 0xff000000 | Math.round(red) << 16 | Math.round(green) << 8;
                return new Point[] {new Point(8, 8, color, 3), new Point(w / 2, h / 2, color, 3), new Point(w - 8, h - 8, color, 3)};
            }
        });
        ALL.put("gradient", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                for (int i = 0; i < load; ++i) s.gradient(0, h * i / load, w, h * (i + 1) / load, 0xff000000, WHITE);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                Point[] all = new Point[5];
                for (int i = 0; i < 5; ++i) {
                    int x = (w - 1) * i / 4, v = Math.round(255 * (x + 0.5f) / w);
                    all[i] = new Point(x, h / 2, 0xff000000 | v << 16 | v << 8 | v, 3);
                }
                return all;
            }
        });
        ALL.put("images", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                Random r = new Random(4);
                for (int i = 1; i < load; ++i) { float x = inside(r, w) + step % 8, y = inside(r, h); s.image(x, y, x + 32, y + 32); }
                s.image(w * 3 / 4, h / 4, w * 3 / 4 + 64, h / 4 + 64);
            }
            // Red and green on top, blue and white below.
            @Override Point[] expect(int load, int step, int w, int h) {
                int x = w * 3 / 4, y = h / 4;
                return with(w, h, new Point(x + 16, y + 16, RED, 0), new Point(x + 48, y + 16, GREEN, 0),
                        new Point(x + 16, y + 48, BLUE, 0), new Point(x + 48, y + 48, WHITE, 0), new Point(x + 66, y + 16, BACK, 0));
            }
        });
        ALL.put("transform", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                for (int i = 0; i < load; ++i) {
                    s.rotate(step * 3 + i * 7, w * 0.4f, h * 0.4f);
                    s.rect(w * 0.4f - 60, h * 0.4f - 4, w * 0.4f + 60, h * 0.4f + 4, 0xff808080);
                    s.restore();
                }
                // A quarter turn takes the wide bar to a tall one.
                s.rotate(90, w * 3 / 4, h * 3 / 4);
                s.rect(w * 3 / 4 - 60, h * 3 / 4 - 10, w * 3 / 4 + 60, h * 3 / 4 + 10, GREEN);
                s.restore();
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                int x = w * 3 / 4, y = h * 3 / 4;
                return with(w, h, new Point(x, y - 50, GREEN, 0), new Point(x, y + 50, GREEN, 0), new Point(x - 50, y, BACK, 0), new Point(x + 50, y, BACK, 0));
            }
        });
        // Only a small square moves. A path that knows the damage draws little.
        ALL.put("damage", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) {
                s.clear(BACK);
                corners(s, w, h);
                s.rect(w / 2 + step % 32, h / 2, w / 2 + step % 32 + load, h / 2 + load, GREEN);
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                int x = w / 2 + step % 32;
                return with(w, h, new Point(x, h / 2, GREEN, 0), new Point(x - 1, h / 2, BACK, 0), new Point(x + load, h / 2, BACK, 0));
            }
        });
        ALL.put("still", new Scene() {
            @Override boolean still() { return true; }
            @Override void draw(Sink s, int load, int step, int w, int h) { s.clear(BACK); corners(s, w, h); }
            @Override Point[] expect(int load, int step, int w, int h) { return with(w, h); }
        });
        // Wrong on purpose. A run where one of these passes has no working check.
        ALL.put("badcolor", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) { s.clear(BACK); corners(s, w, h); s.rect(w / 2, h / 2, w / 2 + 40, h / 2 + 40, 0xfffa0000); }
            @Override Point[] expect(int load, int step, int w, int h) { return with(w, h, new Point(w / 2 + 20, h / 2 + 20, RED, 0)); }
        });
        ALL.put("badflip", new Scene() {
            @Override void draw(Sink s, int load, int step, int w, int h) { s.clear(BACK); s.rect(0, h - 32, 32, h, RED); s.rect(w - 32, 0, w, 32, BLUE); }
            @Override Point[] expect(int load, int step, int w, int h) { return with(w, h); }
        });
        // Glyphs differ between fonts, so only the block and the empty area are exact.
        ALL.put("text", new Scene() {
            final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
            @Override boolean needsCanvas() { return true; }
            @Override void draw(Sink s, int load, int step, int w, int h) { s.clear(BACK); corners(s, w, h); }
            @Override void canvasOnly(Canvas c, int load, int step, int w, int h) {
                paint.setColor(WHITE);
                paint.setTextSize(24);
                for (int i = 0; i < load; ++i) c.drawText("Aether " + (i + step), w * 0.2f + i % 3 * 90, h * 0.2f + i * 26 % (h * 0.5f), paint);
                paint.setTextSize(80);
                c.drawText("\u2588", w * 0.75f, h * 0.9f, paint);
            }
            @Override Point[] expect(int load, int step, int w, int h) { return with(w, h, new Point(w * 0.75f + 12, h * 0.9f - 20, WHITE, 0)); }
        });
        ALL.put("clip", new Scene() {
            @Override boolean needsCanvas() { return true; }
            @Override void draw(Sink s, int load, int step, int w, int h) { s.clear(BACK); corners(s, w, h); }
            @Override void canvasOnly(Canvas c, int load, int step, int w, int h) {
                Paint p = new Paint();
                p.setColor(GREEN);
                android.graphics.Path round = new android.graphics.Path();
                round.addCircle(w / 2, h / 2, 100, android.graphics.Path.Direction.CW);
                for (int i = 0; i < load; ++i) {
                    c.save();
                    c.clipPath(round);
                    c.drawRect(w / 2 - 100, h / 2 - 100, w / 2 + 100, h / 2 + 100, p);
                    c.restore();
                }
            }
            @Override Point[] expect(int load, int step, int w, int h) {
                return with(w, h, new Point(w / 2, h / 2, GREEN, 0), new Point(w / 2 + 90, h / 2, GREEN, 0), new Point(w / 2 + 90, h / 2 + 90, BACK, 0));
            }
        });
    }
}
