package dev.aether.documentgrants;

import android.app.Activity;
import android.content.Intent;
import android.content.UriPermission;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.List;

/** One disposable installation per mask. No broad storage permission, URI log or file I/O. */
public final class GrantActivity extends Activity {
    private static final int READ = Intent.FLAG_GRANT_READ_URI_PERMISSION;
    private static final int WRITE = Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
    private static final int BOTH = READ | WRITE;
    private static final int OFFER = BOTH | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION;
    private TextView text;
    private boolean started;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        text = new TextView(this);
        text.setText("Disposable lab only. Choose a synthetic, writable document.");
        panel.addView(text);
        add(panel, "Persist read", READ);
        add(panel, "Persist write", WRITE);
        add(panel, "Persist both", BOTH);
        add(panel, "Check after cold restart", 0);
        setContentView(panel);
    }

    private void add(LinearLayout panel, String label, int mask) {
        Button button = new Button(this);
        button.setText(label);
        button.setOnClickListener(view -> {
            if (started) return;
            started = true;
            if (mask == 0) {
                verify();
            } else if (!getContentResolver().getPersistedUriPermissions().isEmpty()) {
                report("invalid dirty");
            } else {
                Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                pick.addCategory(Intent.CATEGORY_OPENABLE);
                pick.setType("text/plain");
                startActivityForResult(pick, mask);
            }
        });
        panel.addView(button);
    }

    @Override protected void onActivityResult(int mask, int code, Intent data) {
        super.onActivityResult(mask, code, data);
        if (mask < READ || mask > BOTH || code != RESULT_OK || data == null
                || data.getData() == null || (data.getFlags() & OFFER) != OFFER) {
            report("invalid offer");
            return;
        }
        Uri uri = data.getData();
        getContentResolver().takePersistableUriPermission(uri, mask);
        UriPermission saved = only();
        if (saved == null || !saved.getUri().equals(uri) || bits(saved) != mask) {
            report("invalid seed");
            return;
        }
        report("seed " + mask);
    }

    private UriPermission only() {
        List<UriPermission> grants = getContentResolver().getPersistedUriPermissions();
        return grants.size() == 1 ? grants.get(0) : null;
    }

    private static int bits(UriPermission grant) {
        return (grant.isReadPermission() ? READ : 0) | (grant.isWritePermission() ? WRITE : 0);
    }

    private void verify() {
        UriPermission before = only();
        if (before == null || bits(before) == 0) {
            report("invalid restore");
            return;
        }
        boolean denied = false;
        try {
            getContentResolver().takePersistableUriPermission(before.getUri(), BOTH);
        } catch (SecurityException expected) {
            denied = true;
        }
        UriPermission after = only();
        if (after == null || !after.getUri().equals(before.getUri())
                || bits(before) != bits(after)
                || (denied && before.getPersistedTime() != after.getPersistedTime())) {
            report("invalid mutation");
            return;
        }
        report("verify " + bits(before) + (denied ? " denied" : " allowed"));
    }

    private void report(String event) {
        text.setText(event);
        Log.i("GrantProbe", "AETHER_DGR3=" + event);
    }
}
