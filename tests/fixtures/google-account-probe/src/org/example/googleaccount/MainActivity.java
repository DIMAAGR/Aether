package org.example.googleaccount;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.util.TreeSet;

/** Asks for a Google account as another app would. Never says a name or a token, only whether they came. */
public final class MainActivity extends Activity {
    private static final String TYPE = "com.google";
    private AccountManager manager;
    private TextView view;

    private void say(String line) {
        Log.i("GoogleAccountProbe", line);
        view.append(line + "\n");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        view = new TextView(this);
        view.setTextSize(20);
        setContentView(view);
        manager = AccountManager.get(this);
        say("seen before=" + manager.getAccountsByType(TYPE).length);
        startActivityForResult(AccountManager.newChooseAccountIntent(null, null, new String[] {TYPE}, null, null, null, null), 1);
    }

    @Override
    protected void onActivityResult(int request, int code, Intent data) {
        super.onActivityResult(request, code, data);
        String name = data == null ? null : data.getStringExtra(AccountManager.KEY_ACCOUNT_NAME);
        String type = data == null ? null : data.getStringExtra(AccountManager.KEY_ACCOUNT_TYPE);
        say("chosen code=" + code + " name=" + (name != null) + " type=" + type);
        say("seen after=" + manager.getAccountsByType(TYPE).length);
        if (name == null) return;
        Account account = new Account(name, TYPE);
        ask("features", manager.hasFeatures(account, new String[] {"service_mail"}, null, null));
        // No screen may open: a consent of the account is for the user to give.
        manager.getAuthToken(account, "oauth2:https://www.googleapis.com/auth/userinfo.profile", null, false,
                future -> {
                    try {
                        Bundle got = future.getResult();
                        say("token=" + (got.getString(AccountManager.KEY_AUTHTOKEN) != null)
                                + " screen=" + (got.getParcelable(AccountManager.KEY_INTENT) != null)
                                + " error=" + got.getInt(AccountManager.KEY_ERROR_CODE, 0)
                                + " keys=" + new TreeSet<>(got.keySet()));
                    } catch (Exception error) {
                        say("token failed=" + error.getClass().getName() + " " + hide(error.getMessage()));
                    }
                    say("end");
                }, null);
    }

    private void ask(String what, android.accounts.AccountManagerFuture<Boolean> future) {
        new Thread(() -> {
            String result;
            try {
                result = String.valueOf(future.getResult());
            } catch (Exception error) {
                result = error.getClass().getName() + " " + hide(error.getMessage());
            }
            String line = what + "=" + result;
            runOnUiThread(() -> say(line));
        }).start();
    }

    private static String hide(String text) {
        return text == null ? "" : text.replaceAll("\\S+@\\S+", "<email>");
    }
}
