package org.example.accounts;

import android.accounts.AbstractAccountAuthenticator;
import android.accounts.Account;
import android.accounts.AccountAuthenticatorResponse;
import android.accounts.AccountManager;
import android.app.Service;
import android.content.Intent;
import android.os.Bundle;
import android.os.IBinder;

/** Answers with synthetic data, and asks for a screen only when the options say so. */
public final class AuthenticatorService extends Service {
    private Authenticator authenticator;

    @Override
    public void onCreate() {
        authenticator = new Authenticator(this);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return authenticator.getIBinder();
    }

    private static final class Authenticator extends AbstractAccountAuthenticator {
        private final Service context;

        Authenticator(Service context) {
            super(context);
            this.context = context;
        }

        private static Bundle named(String name, String type) {
            Bundle result = new Bundle();
            result.putString(AccountManager.KEY_ACCOUNT_NAME, name);
            result.putString(AccountManager.KEY_ACCOUNT_TYPE, type);
            return result;
        }

        @Override
        public Bundle editProperties(AccountAuthenticatorResponse response, String type) {
            throw new UnsupportedOperationException();
        }

        @Override
        public Bundle addAccount(AccountAuthenticatorResponse response, String type, String token,
                String[] features, Bundle options) {
            String how = options == null ? null : options.getString("how");
            if (how != null) {
                Bundle screen = new Bundle();
                screen.putParcelable(AccountManager.KEY_INTENT, new Intent(context, LoginActivity.class)
                        .putExtra("how", how)
                        .putExtra(AccountManager.KEY_ACCOUNT_TYPE, type)
                        .putExtra(AccountManager.KEY_ACCOUNT_AUTHENTICATOR_RESPONSE, response));
                return screen;
            }
            AccountManager.get(context).addAccountExplicitly(new Account("asked", type), "p", null);
            return named("asked", type);
        }

        @Override
        public Bundle confirmCredentials(AccountAuthenticatorResponse response, Account account, Bundle options) {
            Bundle result = new Bundle();
            result.putBoolean(AccountManager.KEY_BOOLEAN_RESULT, true);
            return result;
        }

        @Override
        public Bundle getAuthToken(AccountAuthenticatorResponse response, Account account, String kind,
                Bundle options) {
            if (kind.equals("refused")) {
                Bundle error = new Bundle();
                error.putInt(AccountManager.KEY_ERROR_CODE, AccountManager.ERROR_CODE_BAD_ARGUMENTS);
                error.putString(AccountManager.KEY_ERROR_MESSAGE, "refused");
                return error;
            }
            Bundle result = named(account.name, account.type);
            result.putString(AccountManager.KEY_AUTHTOKEN, "made-" + kind);
            return result;
        }

        @Override
        public String getAuthTokenLabel(String kind) {
            return "label-" + kind;
        }

        @Override
        public Bundle updateCredentials(AccountAuthenticatorResponse response, Account account, String kind,
                Bundle options) {
            return named(account.name, account.type);
        }

        @Override
        public Bundle hasFeatures(AccountAuthenticatorResponse response, Account account, String[] features) {
            Bundle result = new Bundle();
            result.putBoolean(AccountManager.KEY_BOOLEAN_RESULT, features.length == 1 && features[0].equals("one"));
            return result;
        }
    }
}
