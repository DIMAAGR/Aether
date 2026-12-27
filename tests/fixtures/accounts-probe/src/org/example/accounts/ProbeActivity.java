package org.example.accounts;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.accounts.AuthenticatorDescription;
import android.accounts.OnAccountsUpdateListener;
import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.util.Arrays;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * Three phases, chosen by what is there: the owner makes accounts, the viewer
 * looks at them, the owner opened again finds and removes them.
 */
public final class ProbeActivity extends Activity {
    private static final String TYPE = "org.example.accounts.type";
    private static final String FOREIGN = "org.example.nobody";
    private static final String VIEWER = "org.example.accountsviewer";
    private static final long WAIT = 8;
    private AccountManager manager;
    private String phase;

    private interface Step {
        Object run() throws Exception;
    }

    private void step(String name, Step step) {
        String result;
        try {
            result = String.valueOf(step.run());
        } catch (Throwable error) {
            result = error.getClass().getName();
        }
        Log.i("AccountsProbe", phase + "." + name + "=" + result);
    }

    private static Object done(Runnable action) {
        action.run();
        return "done";
    }

    private static String names(Account[] accounts) {
        String[] names = new String[accounts.length];
        for (int i = 0; i < names.length; i++) names[i] = accounts[i].name;
        Arrays.sort(names);
        return Arrays.toString(names);
    }

    private static String text(Bundle bundle) {
        StringBuilder out = new StringBuilder();
        for (String key : new java.util.TreeSet<>(bundle.keySet())) {
            out.append(key).append(':').append(bundle.get(key)).append(' ');
        }
        return out.toString().trim();
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView view = new TextView(this);
        view.setText("Accounts Probe");
        setContentView(view);
        manager = AccountManager.get(this);
        new Thread(() -> {
            if (getPackageName().equals(VIEWER)) {
                look();
            } else if (manager.getAccountsByType(TYPE).length == 0) {
                make();
            } else {
                again();
            }
            Log.i("AccountsProbe", phase + ".end=done");
        }, "accounts").start();
    }

    private void make() {
        phase = "make";
        Account kept = new Account("kept", TYPE);
        Account shown = new Account("shown", TYPE);
        Account gone = new Account("gone", TYPE);
        Account foreign = new Account("someone", FOREIGN);
        step("types", () -> {
            for (AuthenticatorDescription d : manager.getAuthenticatorTypes()) {
                if (d.type.equals(TYPE)) return d.packageName;
            }
            return "absent";
        });
        Bundle data = new Bundle();
        data.putString("field", "value");
        step("add", () -> manager.addAccountExplicitly(kept, "secret", data));
        step("add_again", () -> manager.addAccountExplicitly(kept, "other", null));
        step("add_foreign", () -> manager.addAccountExplicitly(foreign, "x", null));
        step("add_null", () -> manager.addAccountExplicitly(null, "x", null));
        step("single_token", () -> text(manager.getAuthTokenByFeatures(TYPE, "single", new String[] {"one"},
                null, null, null, null, null).getResult(WAIT, TimeUnit.SECONDS)));
        step("single_token_not", () -> text(manager.getAuthTokenByFeatures(TYPE, "single", new String[] {"two"},
                null, null, null, null, null).getResult(WAIT, TimeUnit.SECONDS)));
        step("add_shown", () -> manager.addAccountExplicitly(shown, null, null));
        step("list", () -> names(manager.getAccountsByType(TYPE)));
        step("list_all", () -> names(manager.getAccounts()));
        step("list_foreign", () -> names(manager.getAccountsByType(FOREIGN)));
        step("password", () -> manager.getPassword(kept));
        step("password_none", () -> manager.getPassword(shown));
        step("password_absent", () -> manager.getPassword(gone));
        step("password_foreign", () -> manager.getPassword(foreign));
        step("password_set", () -> done(() -> manager.setPassword(kept, "changed")));
        step("password_changed", () -> manager.getPassword(kept));
        step("data", () -> manager.getUserData(kept, "field"));
        step("data_absent", () -> manager.getUserData(kept, "nothing"));
        step("data_set", () -> done(() -> manager.setUserData(kept, "more", "text")));
        step("data_more", () -> manager.getUserData(kept, "more"));
        step("data_no_account", () -> manager.getUserData(gone, "field"));
        step("token_absent", () -> manager.peekAuthToken(kept, "kind"));
        step("token_set", () -> done(() -> manager.setAuthToken(kept, "kind", "token")));
        step("token", () -> manager.peekAuthToken(kept, "kind"));
        step("token_invalidate", () -> done(() -> manager.invalidateAuthToken(TYPE, "token")));
        step("token_gone", () -> manager.peekAuthToken(kept, "kind"));
        step("visibility_default", () -> manager.getAccountVisibility(kept, VIEWER));
        step("visibility_own", () -> manager.getAccountVisibility(kept, getPackageName()));
        step("visibility_set", () ->
                manager.setAccountVisibility(shown, VIEWER, AccountManager.VISIBILITY_VISIBLE));
        step("visibility_shown", () -> manager.getAccountVisibility(shown, VIEWER));
        step("remove_absent", () -> manager.removeAccountExplicitly(gone));
        step("ask_token", () -> text(manager.getAuthToken(kept, "ask", null, false, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_token_kept", () -> manager.peekAuthToken(kept, "ask"));
        step("ask_token_refused", () -> text(manager.getAuthToken(kept, "refused", null, false, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_features", () -> manager.hasFeatures(kept, new String[] {"one"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS));
        step("ask_features_not", () -> manager.hasFeatures(kept, new String[] {"two"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS));
        step("ask_confirm", () -> text(manager.confirmCredentials(kept, null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_add", () -> text(manager.addAccount(TYPE, null, null, null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_add_foreign", () -> text(manager.addAccount(FOREIGN, null, null, null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        more(kept, gone, foreign);
        step("list_end", () -> names(manager.getAccountsByType(TYPE)));
    }

    /** What it adds here it also removes, so the other phases see the same. */
    private void more(Account kept, Account gone, Account foreign) {
        Account placed = new Account("placed", TYPE);
        Account moved = new Account("moved", TYPE);
        Bundle data = new Bundle();
        data.putString("field", "value");
        step("place", () -> manager.addAccountExplicitly(placed, "own", data,
                Map.of(VIEWER, AccountManager.VISIBILITY_USER_MANAGED_VISIBLE)));
        step("place_foreign", () -> manager.addAccountExplicitly(foreign, null, null, Map.of()));
        step("place_packages", () -> new TreeMap<>(manager.getPackagesAndVisibilityForAccount(placed)));
        step("place_packages_absent", () -> manager.getPackagesAndVisibilityForAccount(gone));
        step("place_packages_foreign", () -> manager.getPackagesAndVisibilityForAccount(foreign));
        step("package_accounts", () -> values(manager.getAccountsAndVisibilityForPackage(VIEWER, TYPE)));
        step("package_accounts_foreign", () -> values(manager.getAccountsAndVisibilityForPackage(VIEWER, FOREIGN)));
        step("features", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, new String[] {"one"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("features_not", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, new String[] {"two"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("features_null", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("features_foreign", () -> names(manager.getAccountsByTypeAndFeatures(FOREIGN, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("rename", () -> manager.renameAccount(placed, "moved", null, null)
                .getResult(WAIT, TimeUnit.SECONDS).name);
        step("rename_password", () -> manager.getPassword(moved));
        step("rename_data", () -> manager.getUserData(moved, "field"));
        step("rename_visibility", () -> manager.getAccountVisibility(moved, VIEWER));
        step("rename_before", () -> manager.getPreviousName(moved));
        step("rename_old", () -> manager.getPassword(placed));
        step("rename_absent", () -> manager.renameAccount(gone, "other", null, null)
                .getResult(WAIT, TimeUnit.SECONDS).name);
        step("rename_taken", () -> manager.renameAccount(moved, "kept", null, null)
                .getResult(WAIT, TimeUnit.SECONDS).name);
        step("rename_foreign", () -> manager.renameAccount(foreign, "other", null, null)
                .getResult(WAIT, TimeUnit.SECONDS).name);
        step("edit", () -> text(manager.editProperties(TYPE, null, null, null).getResult(WAIT, TimeUnit.SECONDS)));
        step("edit_foreign", () -> text(manager.editProperties(FOREIGN, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("update", () -> text(manager.updateCredentials(kept, "ask", null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        BlockingQueue<String> heard = new LinkedBlockingQueue<>();
        OnAccountsUpdateListener listener = accounts -> heard.add(names(accounts));
        step("listen", () -> {
            manager.addOnAccountsUpdatedListener(listener, null, true, new String[] {TYPE});
            return heard.poll(WAIT, TimeUnit.SECONDS);
        });
        step("listen_removed", () -> {
            manager.removeAccountExplicitly(moved);
            return heard.poll(WAIT, TimeUnit.SECONDS);
        });
        step("listen_same", () -> {
            manager.setPassword(kept, "changed");
            return heard.poll(2, TimeUnit.SECONDS);
        });
        step("listen_stopped", () -> {
            manager.removeOnAccountsUpdatedListener(listener);
            manager.addAccountExplicitly(placed, null, null);
            manager.removeAccountExplicitly(placed);
            return heard.poll(2, TimeUnit.SECONDS);
        });
    }

    private static String values(Map<Account, Integer> accounts) {
        TreeMap<String, Integer> sorted = new TreeMap<>();
        accounts.forEach((account, visibility) -> sorted.put(account.name, visibility));
        return sorted.toString();
    }

    private void look() {
        phase = "look";
        Account kept = new Account("kept", TYPE);
        Account shown = new Account("shown", TYPE);
        step("types", () -> {
            for (AuthenticatorDescription d : manager.getAuthenticatorTypes()) {
                if (d.type.equals(TYPE)) return d.packageName;
            }
            return "absent";
        });
        step("list", () -> names(manager.getAccountsByType(TYPE)));
        step("list_all", () -> names(manager.getAccounts()));
        step("password", () -> manager.getPassword(shown));
        step("password_hidden", () -> manager.getPassword(kept));
        step("data", () -> manager.getUserData(shown, "field"));
        step("token_peek", () -> manager.peekAuthToken(shown, "kind"));
        step("add", () -> manager.addAccountExplicitly(new Account("mine", TYPE), "x", null));
        step("remove", () -> manager.removeAccountExplicitly(shown));
        step("visibility_set", () ->
                manager.setAccountVisibility(kept, VIEWER, AccountManager.VISIBILITY_VISIBLE));
        step("rename", () -> manager.renameAccount(shown, "stolen", null, null)
                .getResult(WAIT, TimeUnit.SECONDS).name);
        step("packages", () -> manager.getPackagesAndVisibilityForAccount(shown));
        step("package_accounts", () -> values(manager.getAccountsAndVisibilityForPackage(VIEWER, TYPE)));
        step("edit", () -> text(manager.editProperties(TYPE, null, null, null).getResult(WAIT, TimeUnit.SECONDS)));
        // From here on the authenticator of the other app answers.
        step("ask_features", () -> manager.hasFeatures(shown, new String[] {"one"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS));
        step("ask_features_hidden", () -> manager.hasFeatures(kept, new String[] {"one"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS));
        step("features", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, new String[] {"one"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("features_not", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, new String[] {"two"}, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("features_null", () -> names(manager.getAccountsByTypeAndFeatures(TYPE, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_confirm", () -> text(manager.confirmCredentials(shown, null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_add", () -> text(manager.addAccount(TYPE, null, null, null, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        step("ask_remove", () -> text(manager.removeAccount(shown, null, null, null)
                .getResult(WAIT, TimeUnit.SECONDS)));
        // The user has to allow it in a screen of the system.
        step("ask_token", () -> {
            Bundle result = manager.getAuthToken(shown, "ask", null, false, null, null)
                    .getResult(WAIT, TimeUnit.SECONDS);
            return result.containsKey(AccountManager.KEY_INTENT) ? "screen" : text(result);
        });
        step("list_end", () -> names(manager.getAccountsByType(TYPE)));
    }

    private void again() {
        phase = "again";
        Account kept = new Account("kept", TYPE);
        step("list", () -> names(manager.getAccountsByType(TYPE)));
        step("password", () -> manager.getPassword(kept));
        step("data", () -> manager.getUserData(kept, "more"));
        step("visibility", () -> manager.getAccountVisibility(new Account("shown", TYPE), VIEWER));
        step("remove", () -> manager.removeAccountExplicitly(kept));
        step("remove_again", () -> manager.removeAccountExplicitly(kept));
        step("password_removed", () -> manager.getPassword(kept));
        for (Account account : manager.getAccountsByType(TYPE)) {
            step("remove_" + account.name, () -> manager.removeAccountExplicitly(account));
        }
        step("list_end", () -> names(manager.getAccountsByType(TYPE)));
    }
}
