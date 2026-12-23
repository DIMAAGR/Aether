package org.example.processes;

import android.content.*;
import android.database.Cursor;
import android.net.Uri;

/** Belongs to the other process and must not be created in the first one. */
public final class RemoteProvider extends ContentProvider {
    @Override
    public boolean onCreate() {
        ProcessesApplication.say("provider");
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] a, String b, String[] c, String d) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String a, String[] b) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String a, String[] b) {
        return 0;
    }
}
