package org.example.graphicslab;

/** What a scene can ask for. Every backend draws the same calls, in window pixels. */
interface Sink {
    void clear(int color);
    void rect(float left, float top, float right, float bottom, int color);
    /** A line that starts and ends flat, as Canvas draws it with a butt cap. */
    void line(float x0, float y0, float x1, float y1, float width, int color);
    void circle(float x, float y, float radius, int color);
    /** From left to right. */
    void gradient(float left, float top, float right, float bottom, int from, int to);
    /** The test picture, scaled without filtering. */
    void image(float left, float top, float right, float bottom);
    /** Turns what follows around a point, until {@link #restore}. */
    void rotate(float degrees, float x, float y);
    void restore();
}
