package org.example.accounts;

import android.accounts.Account;
import android.accounts.AccountAuthenticatorResponse;
import android.accounts.AccountManager;
import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;

/**
 * The screen where the user would make an account, which is not exported. It
 * waits for nobody: once it is on screen it ends as the app asked in its
 * options, and says what it was given.
 */
public final class LoginActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView view = new TextView(this);
        view.setText("Accounts Login");
        setContentView(view);
        view.postDelayed(this::end, 500);
    }

    private void end() {
        Intent from = getIntent();
        String how = from.getStringExtra("how");
        String type = from.getStringExtra(AccountManager.KEY_ACCOUNT_TYPE);
        AccountAuthenticatorResponse response = from.getParcelableExtra(
                AccountManager.KEY_ACCOUNT_AUTHENTICATOR_RESPONSE, AccountAuthenticatorResponse.class);
        Log.i("AccountsProbe", "login " + how + " response=" + (response != null) + " caller=" + getCallingPackage());
        if (!how.equals("leaves")) {
            AccountManager.get(this).addAccountExplicitly(new Account(how, type), "p", null);
        }
        Bundle result = new Bundle();
        result.putString(AccountManager.KEY_ACCOUNT_NAME, how);
        result.putString(AccountManager.KEY_ACCOUNT_TYPE, type);
        switch (how) {
            case "told":
                setResult(RESULT_OK, new Intent().putExtras(result));
                break;
            case "quiet":
                setResult(RESULT_OK);
                break;
            case "answered":
                // Only the response knows.
                response.onResult(result);
                break;
            default:
                response.onError(AccountManager.ERROR_CODE_CANCELED, "canceled");
        }
        finish();
    }
}
