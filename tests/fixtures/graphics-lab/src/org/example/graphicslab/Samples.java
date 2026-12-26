package org.example.graphicslab;

import java.util.Arrays;
import org.json.JSONArray;
import org.json.JSONException;

/** Times in nanoseconds, told as milliseconds: median, p95, p99 and the longest. */
final class Samples {
    private long[] values = new long[256];
    private int count;

    synchronized void add(long value) {
        if (count == values.length) values = Arrays.copyOf(values, count * 2);
        values[count++] = value;
    }
    synchronized int count() { return count; }
    synchronized JSONArray summary() throws JSONException {
        long[] sorted = Arrays.copyOf(values, count);
        Arrays.sort(sorted);
        JSONArray out = new JSONArray();
        if (count == 0) return out;
        for (int percent : new int[] {50, 95, 99, 100})
            out.put(Math.round(sorted[Math.min(count - 1, count * percent / 100)] / 1e3) / 1e3);
        return out;
    }
}
