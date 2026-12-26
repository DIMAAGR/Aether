package org.example.graphicslab;

import static android.opengl.GLES20.*;

import android.opengl.GLUtils;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The same calls over OpenGL ES 2. Without batching each one is a draw call,
 * which is the cost to compare. With it they join until the picture changes.
 */
final class GlesSink implements Sink {
    private static final int FLOATS = 8, ROOM = 6 * 1024;
    private final FloatBuffer vertices = ByteBuffer.allocateDirect(ROOM * FLOATS * 4).order(ByteOrder.nativeOrder()).asFloatBuffer();
    private final boolean batch;
    private final int program, scale;
    private int count, w, h;
    private float cos = 1, sin, cx, cy;
    int calls;

    GlesSink(boolean batch) {
        this.batch = batch;
        program = glCreateProgram();
        attach(GL_VERTEX_SHADER, "attribute vec2 place; attribute vec4 tint; attribute vec2 at; uniform vec2 scale; varying vec4 color; varying vec2 uv;"
                + "void main() { color = tint; uv = at; gl_Position = vec4(place * scale * vec2(2., -2.) + vec2(-1., 1.), 0., 1.); }");
        // Colors come premultiplied. A place outside the picture means no picture.
        attach(GL_FRAGMENT_SHADER, "precision highp float; varying vec4 color; varying vec2 uv; uniform sampler2D image;"
                + "void main() { gl_FragColor = uv.x < 0. ? color : texture2D(image, uv) * color; }");
        glBindAttribLocation(program, 0, "place");
        glBindAttribLocation(program, 1, "tint");
        glBindAttribLocation(program, 2, "at");
        glLinkProgram(program);
        int[] ok = new int[1];
        glGetProgramiv(program, GL_LINK_STATUS, ok, 0);
        if (ok[0] == 0) throw new IllegalStateException("program: " + glGetProgramInfoLog(program));
        scale = glGetUniformLocation(program, "scale");
        int[] texture = new int[1];
        glGenTextures(1, texture, 0);
        glBindTexture(GL_TEXTURE_2D, texture[0]);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        GLUtils.texImage2D(GL_TEXTURE_2D, 0, CanvasSink.IMAGE, 0);
    }
    private void attach(int kind, String source) {
        int shader = glCreateShader(kind);
        glShaderSource(shader, source);
        glCompileShader(shader);
        glAttachShader(program, shader);
    }
    void begin(int width, int height) {
        w = width;
        h = height;
        calls = 0;
        glViewport(0, 0, w, h);
        glUseProgram(program);
        glUniform2f(scale, 1f / w, 1f / h);
        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        for (int i = 0; i < 3; ++i) glEnableVertexAttribArray(i);
    }
    void end() {
        if (count == 0) return;
        for (int i = 0, at = 0; i < 3; at += i == 1 ? 4 : 2, ++i) {
            vertices.position(at);
            glVertexAttribPointer(i, i == 1 ? 4 : 2, GL_FLOAT, false, FLOATS * 4, vertices);
        }
        glDrawArrays(GL_TRIANGLES, 0, count);
        vertices.clear();
        count = 0;
        ++calls;
    }
    private void vertex(float x, float y, int color, float u, float v) {
        float dx = x - cx, dy = y - cy, a = (color >>> 24) / 255f, k = a / 255f;
        vertices.put(cx + dx * cos - dy * sin).put(cy + dx * sin + dy * cos)
                .put((color >> 16 & 255) * k).put((color >> 8 & 255) * k).put((color & 255) * k).put(a).put(u).put(v);
        ++count;
    }
    private void room(int more) { if (count + more > ROOM) end(); }
    private void done() { if (!batch) end(); }
    private void quad(float l, float t, float r, float b, int left, int right, float u0, float u1) {
        room(6);
        float v0 = u0 < 0 ? u0 : 0, v1 = u0 < 0 ? u0 : 1;
        vertex(l, t, left, u0, v0); vertex(r, t, right, u1, v0); vertex(l, b, left, u0, v1);
        vertex(r, t, right, u1, v0); vertex(r, b, right, u1, v1); vertex(l, b, left, u0, v1);
        done();
    }
    @Override public void clear(int color) {
        end();
        glClearColor((color >> 16 & 255) / 255f, (color >> 8 & 255) / 255f, (color & 255) / 255f, (color >>> 24) / 255f);
        glClear(GL_COLOR_BUFFER_BIT);
    }
    @Override public void rect(float l, float t, float r, float b, int color) { quad(l, t, r, b, color, color, -1, -1); }
    @Override public void line(float x0, float y0, float x1, float y1, float width, int color) {
        float length = (float) Math.hypot(x1 - x0, y1 - y0);
        if (length == 0) return;
        float nx = -(y1 - y0) / length * width / 2, ny = (x1 - x0) / length * width / 2;
        room(6);
        vertex(x0 + nx, y0 + ny, color, -1, -1); vertex(x1 + nx, y1 + ny, color, -1, -1); vertex(x0 - nx, y0 - ny, color, -1, -1);
        vertex(x1 + nx, y1 + ny, color, -1, -1); vertex(x1 - nx, y1 - ny, color, -1, -1); vertex(x0 - nx, y0 - ny, color, -1, -1);
        done();
    }
    @Override public void circle(float x, float y, float radius, int color) {
        final int sides = 32;
        room(sides * 3);
        for (int i = 0; i < sides; ++i) {
            double a = 2 * Math.PI * i / sides, b = 2 * Math.PI * (i + 1) / sides;
            vertex(x, y, color, -1, -1);
            vertex(x + radius * (float) Math.cos(a), y + radius * (float) Math.sin(a), color, -1, -1);
            vertex(x + radius * (float) Math.cos(b), y + radius * (float) Math.sin(b), color, -1, -1);
        }
        done();
    }
    @Override public void gradient(float l, float t, float r, float b, int from, int to) { quad(l, t, r, b, from, to, -1, -1); }
    @Override public void image(float l, float t, float r, float b) { quad(l, t, r, b, 0xffffffff, 0xffffffff, 0, 1); }
    @Override public void rotate(float degrees, float x, float y) {
        cos = (float) Math.cos(Math.toRadians(degrees));
        sin = (float) Math.sin(Math.toRadians(degrees));
        cx = x;
        cy = y;
    }
    @Override public void restore() { cos = 1; sin = cx = cy = 0; }
}
