package org.example.callee;

import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.*;
import android.os.Process;
import java.io.*;

/** Every provider of this app does the same. Only the manifest differs. */
public class NotesProvider extends ContentProvider {
    private int notes = 1;

    @Override
    public boolean onCreate() {
        OpenService.say(getClass().getSimpleName() + " create");
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] args, String order) {
        boolean large = "large".equals(uri.getLastPathSegment());
        MatrixCursor cursor = new MatrixCursor(new String[] {"_id", "text"});
        int rows = large ? 600 : notes;
        String text = large ? "x".repeat(200) : "note";
        for (int row = 1; row <= rows; row++) cursor.addRow(new Object[] {row, text + " " + row});
        cursor.setNotificationUri(getContext().getContentResolver(), uri);
        Bundle extras = new Bundle();
        extras.putString("package", getCallingPackage());
        extras.putBoolean("other", Binder.getCallingUid() != Process.myUid());
        cursor.setExtras(extras);
        return cursor;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        notes++;
        getContext().getContentResolver().notifyChange(uri, null);
        return ContentUris.withAppendedId(uri, notes);
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] args) {
        return notes;
    }

    @Override
    public int delete(Uri uri, String where, String[] args) {
        throw new IllegalArgumentException("nothing to delete");
    }

    @Override
    public String getType(Uri uri) {
        return "text/x-note";
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File file = new File(getContext().getFilesDir(), "note.txt");
        if (!file.exists()) {
            try (FileOutputStream out = new FileOutputStream(file)) {
                out.write("through a file".getBytes());
            } catch (IOException e) {
                throw new FileNotFoundException(e.toString());
            }
        }
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.parseMode(mode));
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        Bundle answer = new Bundle();
        if (method.equals("die")) Process.killProcess(Process.myPid());
        Uri uri = Uri.parse(arg);
        if (method.equals("grant")) {
            getContext().grantUriPermission(getCallingPackage(), uri, extras.getInt("modes"));
        } else if (method.equals("revoke")) {
            getContext().revokeUriPermission(uri, extras.getInt("modes"));
        }
        answer.putString("method", method);
        return answer;
    }
}
