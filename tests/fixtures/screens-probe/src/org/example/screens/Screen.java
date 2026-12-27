package org.example.screens;

import android.accounts.AccountAuthenticatorResponse;
import android.accounts.AccountManager;
import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ResultReceiver;
import android.view.View;

/** Says who opened it, answers as asked and leaves by itself. */
public class Screen extends Activity {
    static final String TYPE = "org.example.screens.type";
    /** What the process saw, to tell a new process from the same one. */
    static int opened;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        // A window without content may fail in its first drawing.
        setContentView(new View(this));
        opened++;
        Intent asked = getIntent();
        String how = String.valueOf(asked.getStringExtra("how"));
        Bundle said = new Bundle();
        said.putString("caller", String.valueOf(getCallingPackage()));
        said.putString("referrer", String.valueOf(getReferrer()));
        said.putString("root", String.valueOf(isTaskRoot()));
        said.putString("text", String.valueOf(asked.getStringExtra("text")));
        said.putString("data", String.valueOf(asked.getData()));
        said.putString("class", getClass().getSimpleName());
        ResultReceiver receiver = asked.getParcelableExtra("receiver", ResultReceiver.class);
        if (receiver != null) receiver.send(opened, said);
        new Handler(Looper.getMainLooper()).postDelayed(() -> leave(how, asked, said), 700);
    }

    private void leave(String how, Intent asked, Bundle said) {
        switch (how) {
            case "answer":
                setResult(42, new Intent("answered", Uri.parse("example:answer")).putExtras(said));
                break;
            case "account":
                AccountAuthenticatorResponse response = asked.getParcelableExtra(
                        AccountManager.KEY_ACCOUNT_AUTHENTICATOR_RESPONSE, AccountAuthenticatorResponse.class);
                Bundle result = new Bundle();
                result.putString(AccountManager.KEY_ACCOUNT_NAME, "from screen");
                result.putString(AccountManager.KEY_ACCOUNT_TYPE, TYPE);
                if (response == null) said.putString("text", "no response");
                else response.onResult(result);
                break;
            case "refuse":
                AccountAuthenticatorResponse refused = asked.getParcelableExtra(
                        AccountManager.KEY_ACCOUNT_AUTHENTICATOR_RESPONSE, AccountAuthenticatorResponse.class);
                if (refused != null) refused.onError(AccountManager.ERROR_CODE_CANCELED, "refused");
                break;
            case "crash":
                android.os.Process.killProcess(android.os.Process.myPid());
                break;
            default:
                break;
        }
        finish();
    }
}
