package org.example.accounts;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Asks the user for an account, one screen after the other. The first time the
 * app opens nobody chooses, and from the second on somebody does. Whoever runs
 * it answers the screens: the wait is named in the log before each one.
 */
public final class ChooserActivity extends Activity {
    private static final String TYPE = "org.example.accounts.type";
    private static final int FIRST = 100;
    private final List<String> names = new ArrayList<>();
    private final List<Intent> screens = new ArrayList<>();
    private AccountManager manager;
    private String phase;

    private void say(String name, Object value) {
        Log.i("AccountsProbe", phase + "." + name + "=" + value);
    }

    private String seen() {
        Account[] accounts = manager.getAccountsByType(TYPE);
        String[] all = new String[accounts.length];
        for (int i = 0; i < all.length; i++) all[i] = accounts[i].name;
        Arrays.sort(all);
        return Arrays.toString(all);
    }

    private void add(String name, Account selected, List<Account> allowed, String[] types) {
        names.add(name);
        screens.add(AccountManager.newChooseAccountIntent(selected, allowed, types, null, null, null, null));
    }

    /** Nothing to choose, and the authenticator opens a screen that ends so. */
    private void login(String how) {
        Bundle options = new Bundle();
        options.putString("how", how);
        names.add(how);
        screens.add(AccountManager.newChooseAccountIntent(
                null, List.of(new Account("absent", TYPE)), new String[] {TYPE}, null, null, null, options));
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView view = new TextView(this);
        view.setText("Accounts Chooser");
        setContentView(view);
        manager = AccountManager.get(this);
        boolean before = getPreferences(MODE_PRIVATE).getBoolean("before", false);
        getPreferences(MODE_PRIVATE).edit().putBoolean("before", true).commit();
        phase = before ? "pick" : "leave";
        Account kept = new Account("kept", TYPE);
        Account shown = new Account("shown", TYPE);
        Account absent = new Account("absent", TYPE);
        String[] type = {TYPE};
        add("any", null, null, type);
        add("one", null, List.of(shown, absent), type);
        add("selected", kept, null, type);
        add("again", null, List.of(kept, shown), type);
        // Nothing to choose: the authenticator is asked for a new one.
        add("new", null, List.of(absent), type);
        if (before) {
            for (String how : new String[] {"told", "quiet", "answered", "leaves"}) login(how);
        }
        say("before", seen());
        next(0);
    }

    private void next(int at) {
        if (at < screens.size()) {
            Log.i("AccountsProbe", "waits " + phase + "." + names.get(at));
            startActivityForResult(screens.get(at), FIRST + at);
            return;
        }
        // The same question, asked by the system itself, and then whether the
        // app may have the token. With features Android 15 r1 never answers:
        // it opens the screen in the name of the authenticator, and refuses.
        Log.i("AccountsProbe", "waits " + phase + ".features");
        manager.getAuthTokenByFeatures(TYPE, "single", null, this, null, null, future -> {
            String result;
            try {
                result = text(future.getResult());
            } catch (Exception error) {
                result = error.getClass().getName();
            }
            say("features", result);
            say("after", seen());
            say("end", "done");
        }, null);
    }

    private static String text(Bundle bundle) {
        StringBuilder out = new StringBuilder();
        for (String key : new java.util.TreeSet<>(bundle.keySet())) {
            out.append(key).append(':').append(bundle.get(key)).append(' ');
        }
        return out.toString().trim();
    }

    @Override
    protected void onActivityResult(int request, int code, Intent data) {
        super.onActivityResult(request, code, data);
        int at = request - FIRST;
        if (at < 0 || at >= screens.size()) return;
        say(names.get(at), code + " " + (data == null || data.getExtras() == null ? null : text(data.getExtras())));
        next(at + 1);
    }
}
