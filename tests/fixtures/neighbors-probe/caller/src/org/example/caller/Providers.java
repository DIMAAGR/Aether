package org.example.caller;

import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.*;
import java.io.InputStream;
import java.util.concurrent.*;

/** Uses the providers of the callee and says what came of it. */
final class Providers {
    private static final Uri NOTES = Uri.parse("content://org.example.callee.notes/notes");
    private static final Uri SIGNED = Uri.parse("content://org.example.callee.signed/notes");
    private static final Uri PRIVATE = Uri.parse("content://org.example.callee.private/notes");
    private static final int READ = Intent.FLAG_GRANT_READ_URI_PERMISSION;

    private interface Step {
        Object run() throws Exception;
    }

    private final ContentResolver resolver;

    Providers(Context context) {
        resolver = context.getContentResolver();
    }

    private static void step(String name, Step step) {
        String answer;
        try {
            answer = String.valueOf(step.run());
        } catch (Exception e) {
            answer = e.getClass().getSimpleName();
        }
        CallerActivity.say("provider " + name + ": " + answer);
    }

    private String query(Uri uri) {
        try (Cursor cursor = resolver.query(uri, null, null, null, null)) {
            if (cursor == null) return "null";
            Bundle extras = cursor.getExtras();
            cursor.moveToLast();
            String text = cursor.getString(1);
            return cursor.getCount() + " rows, last '" + text.substring(Math.max(0, text.length() - 8))
                    + "', package " + extras.getString("package") + " other " + extras.getBoolean("other");
        }
    }

    private String read(Uri uri) throws Exception {
        try (InputStream in = resolver.openInputStream(uri)) {
            byte[] bytes = new byte[64];
            return new String(bytes, 0, in.read(bytes));
        }
    }

    private Object ask(String method, Uri uri, int modes) {
        Bundle extras = new Bundle();
        extras.putInt("modes", modes);
        Bundle answer = resolver.call(NOTES, method, uri.toString(), extras);
        return answer == null ? null : answer.getString("method");
    }

    private String observed() throws Exception {
        CountDownLatch seen = new CountDownLatch(1);
        ContentObserver observer = new ContentObserver(new Handler(Looper.getMainLooper())) {
            @Override
            public void onChange(boolean self, Uri uri) {
                CallerActivity.say("provider changed " + uri);
                seen.countDown();
            }
        };
        resolver.registerContentObserver(NOTES, true, observer);
        try {
            Uri added = resolver.insert(NOTES, new ContentValues());
            return added + " seen " + seen.await(2, TimeUnit.SECONDS);
        } finally {
            resolver.unregisterContentObserver(observer);
        }
    }

    void run() {
        step("query", () -> query(NOTES));
        step("large", () -> query(Uri.withAppendedPath(NOTES, "large")));
        step("type", () -> resolver.getType(NOTES));
        step("insert", this::observed);
        step("update", () -> resolver.update(NOTES, new ContentValues(), null, null));
        step("delete", () -> resolver.delete(NOTES, null, null));
        step("read", () -> read(NOTES));
        step("signed query", () -> query(SIGNED));
        step("signed insert", () -> resolver.insert(SIGNED, new ContentValues()));
        Uri one = ContentUris.withAppendedId(PRIVATE, 1);
        step("private query", () -> query(one));
        step("grant", () -> ask("grant", one, READ));
        step("private query", () -> query(one));
        step("private read", () -> read(one));
        step("private insert", () -> resolver.insert(one, new ContentValues()));
        step("private other", () -> query(ContentUris.withAppendedId(PRIVATE, 2)));
        step("revoke", () -> ask("revoke", one, READ));
        step("private query", () -> query(one));
        step("nobody", () -> query(Uri.parse("content://org.example.nobody/notes")));
        step("die", () -> ask("die", NOTES, 0));
        step("query", () -> query(NOTES));
    }
}
