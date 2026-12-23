package org.example.storage;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Context;
import android.database.ContentObserver;
import android.database.Cursor;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.HandlerThread;
import android.provider.MediaStore;
import android.util.Base64;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.util.Collection;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.Predicate;

/** What {@code MediaStore} says about files that the app makes by path. */
final class MediaSteps {
    private static final Uri IMAGES = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
    private static final Uri FILES = MediaStore.Files.getContentUri("external");
    private static final String OURS = "relative_path LIKE ?";
    private static final String[] FOLDER = {"%/aether-probe/"};
    private static final byte[] PIXEL = Base64.decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
            Base64.DEFAULT);

    private final Context context;
    private final ContentResolver resolver;
    private final File folder = new File(
            Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), "aether-probe");
    /** Each change as its flag and the URI without the number of the row. */
    private final List<String> heard = new CopyOnWriteArrayList<>();

    MediaSteps(Context context) {
        this.context = context;
        resolver = context.getContentResolver();
    }

    private static String rows(Cursor cursor) {
        if (cursor == null) return "null";
        try (cursor) {
            StringBuilder text = new StringBuilder().append(cursor.getCount());
            while (cursor.moveToNext()) {
                text.append(" |");
                for (int i = 0; i < cursor.getColumnCount(); i++) text.append(' ').append(cursor.getString(i));
            }
            return text.toString();
        }
    }

    private void photo(String name) throws Exception {
        folder.mkdirs();
        try (FileOutputStream out = new FileOutputStream(new File(folder, name))) {
            out.write(PIXEL);
        }
    }

    private String scan(File file) throws Exception {
        CountDownLatch done = new CountDownLatch(1);
        String[] found = {"no answer"};
        MediaScannerConnection.scanFile(context, new String[] {file.getPath()}, null, (path, uri) -> {
            found[0] = uri == null ? "null" : path.equals(file.getPath()) + " " + withoutRow(uri);
            done.countDown();
        });
        done.await(5, TimeUnit.SECONDS);
        return found[0];
    }

    private static String withoutRow(Uri uri) {
        return uri.toString().replaceAll("/[0-9]+$", "/#");
    }

    private Uri row(String name) {
        try (Cursor cursor = resolver.query(IMAGES, new String[] {"_id"}, OURS + " AND _display_name = ?",
                new String[] {FOLDER[0], name}, null)) {
            return cursor.moveToFirst() ? ContentUris.withAppendedId(IMAGES, cursor.getLong(0)) : null;
        }
    }

    private boolean hears(Predicate<String> wanted) throws Exception {
        for (int i = 0; i < 250 && heard.stream().noneMatch(wanted); i++) Thread.sleep(20);
        boolean found = heard.stream().anyMatch(wanted);
        // Whatever the change still has to say must not count for the next one.
        Thread.sleep(700);
        heard.clear();
        return found;
    }

    private void observe(Runnable steps) {
        HandlerThread thread = new HandlerThread("observer");
        thread.start();
        ContentObserver observer = new ContentObserver(new Handler(thread.getLooper())) {
            @Override
            public void onChange(boolean self, Collection<Uri> uris, int flags) {
                for (Uri uri : uris) heard.add(self + " " + flags + " " + withoutRow(uri));
            }
        };
        resolver.registerContentObserver(IMAGES, true, observer);
        steps.run();
        resolver.unregisterContentObserver(observer);
        thread.quit();
    }

    void run() {
        String images = "content://media/external/images/media/#";
        StorageProbe.step("media before", () -> rows(resolver.query(IMAGES, null, OURS, FOLDER, null)));
        StorageProbe.step("media scan", () -> {
            photo("b.png");
            photo("a.png");
            return scan(new File(folder, "a.png")) + " " + scan(new File(folder, "b.png"));
        });
        StorageProbe.step("media row", () -> rows(resolver.query(IMAGES, new String[] {"_display_name", "title",
                "mime_type", "_size", "relative_path", "bucket_display_name", "volume_name", "_data", "is_pending",
                "is_trashed", "is_favorite"}, OURS, FOLDER, "_display_name ASC")));
        StorageProbe.step("media size in pixels", () -> rows(resolver.query(IMAGES, new String[] {"width", "height"},
                OURS + " AND _display_name = 'a.png'", FOLDER, null)));
        StorageProbe.step("media bundle", () -> {
            Bundle query = new Bundle();
            query.putString(ContentResolver.QUERY_ARG_SQL_SELECTION, OURS);
            query.putStringArray(ContentResolver.QUERY_ARG_SQL_SELECTION_ARGS, FOLDER);
            query.putStringArray(ContentResolver.QUERY_ARG_SORT_COLUMNS, new String[] {"_display_name"});
            query.putInt(ContentResolver.QUERY_ARG_SORT_DIRECTION, ContentResolver.QUERY_SORT_DIRECTION_DESCENDING);
            query.putInt(ContentResolver.QUERY_ARG_LIMIT, 1);
            return rows(resolver.query(FILES, new String[] {"_display_name", "media_type"}, query, null));
        });
        StorageProbe.step("media type and bytes", () -> {
            Uri photo = row("a.png");
            try (InputStream in = resolver.openInputStream(photo)) {
                return resolver.getType(photo) + " " + in.readAllBytes().length;
            }
        });
        StorageProbe.step("media unknown column",
                () -> rows(resolver.query(IMAGES, new String[] {"nothing"}, null, null, null)));
        StorageProbe.step("media unknown row",
                () -> rows(resolver.query(ContentUris.withAppendedId(IMAGES, Long.MAX_VALUE), null, null, null, null)));
        observe(() -> {
            StorageProbe.step("media heard new", () -> {
                photo("c.png");
                return hears(("false 5 " + images)::equals);
            });
            StorageProbe.step("media heard change", () -> {
                photo("c.png");
                try (FileOutputStream out = new FileOutputStream(new File(folder, "c.png"), true)) {
                    out.write(0);
                }
                scan(new File(folder, "c.png"));
                return hears(("false 9 " + images)::equals);
            });
            StorageProbe.step("media heard delete",
                    () -> new File(folder, "c.png").delete() + " " + hears(("false 17 " + images)::equals));
        });
        StorageProbe.step("media delete", () -> {
            int deleted = resolver.delete(row("a.png"), null, null);
            return deleted + " " + new File(folder, "a.png").exists();
        });
        StorageProbe.step("media deleted by path", () -> new File(folder, "b.png").delete() + " " + row("b.png"));
        folder.delete();
    }
}
