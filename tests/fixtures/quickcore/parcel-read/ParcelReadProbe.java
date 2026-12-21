package dev.aether.probes.parcelread;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.SearchManager;
import android.app.UiModeManager;
import android.content.ComponentName;
import android.content.Context;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.Process;
import android.os.UserManager;
import java.lang.reflect.Method;

public final class ParcelReadProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.parcelread";
    private static final String UI = "android.app.IUiModeManager";
    private static final String SEARCH = "android.app.ISearchManager";
    public static final class PlainActivity extends Activity {}

    @Override public void onCreate(Bundle arguments) { start(); }

    private static void require(boolean condition, String reason) {
        if (!condition) throw new IllegalStateException(reason);
    }

    private static String hex(byte[] bytes) {
        StringBuilder out = new StringBuilder(bytes.length * 2);
        for (byte value : bytes) {
            out.append(Character.forDigit((value >>> 4) & 15, 16));
            out.append(Character.forDigit(value & 15, 16));
        }
        return out.toString();
    }

    private static IBinder binder(String name, String descriptor) throws Exception {
        // Exercise normal ART access checks. Do not change hidden API policy.
        Method getService = Class.forName("android.os.ServiceManager").getMethod("getService", String.class);
        IBinder service = (IBinder) getService.invoke(null, name);
        require(service != null && descriptor.equals(service.getInterfaceDescriptor()), "unexpected service");
        return service;
    }

    private static String callUi(IBinder service, int code, int expected) throws Exception {
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(UI);
            String request = hex(data.marshall());
            require(service.transact(code, data, reply, 0), "UiMode read unhandled");
            String response = hex(reply.marshall());
            reply.readException();
            int value = code == 27 ? Float.floatToRawIntBits(reply.readFloat()) : reply.readInt();
            require(value == expected && reply.dataAvail() == 0, "UiMode read diverged");
            return request + "," + response;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    private static String callSearch(IBinder service, ComponentName component) throws Exception {
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            data.writeInterfaceToken(SEARCH);
            data.writeTypedObject(component, 0);
            String request = hex(data.marshall());
            require(service.transact(1, data, reply, 0), "Search read unhandled");
            String response = hex(reply.marshall());
            reply.readException();
            require(reply.readInt() == 0 && reply.dataAvail() == 0, "unexpected searchable value");
            return request + "," + response;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context context = getTargetContext();
            int uid = Process.myUid();
            int pid = Process.myPid();
            require(PACKAGE.equals(context.getPackageName()) && uid == context.getApplicationInfo().uid
                    && uid >= 10000 && uid < 20000 && pid > 0
                    && context.getSystemService(UserManager.class).isUserUnlocked(), "identity");
            UiModeManager ui = context.getSystemService(UiModeManager.class);
            SearchManager search = context.getSystemService(SearchManager.class);
            require(ui != null && search != null, "SDK managers absent");
            int mode = ui.getCurrentModeType(), night = ui.getNightMode();
            int contrast = Float.floatToRawIntBits(ui.getContrast());
            ComponentName own = new ComponentName(context, PlainActivity.class);
            require(!context.getPackageManager().getActivityInfo(own, 0).exported
                    && search.getSearchableInfo(own) == null && search.getSearchableInfo(null) == null,
                    "own absent searchable");
            IBinder uiBinder = binder("uimode", UI);
            IBinder searchBinder = binder("search", SEARCH);
            result.putString("parcelread", "package=" + PACKAGE + "|pid=" + pid + "|uid=" + uid
                    + "|mode=" + mode + "|night=" + night + "|contrast=" + Integer.toUnsignedString(contrast)
                    + "|ui5=" + callUi(uiBinder, 5, mode)
                    + "|ui7=" + callUi(uiBinder, 7, night)
                    + "|ui27=" + callUi(uiBinder, 27, contrast)
                    + "|searchOwn=" + callSearch(searchBinder, own)
                    + "|searchNull=" + callSearch(searchBinder, null));
            finish(Activity.RESULT_OK, result);
        } catch (Exception error) {
            result.putString("parcelread", "failed=" + error);
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
