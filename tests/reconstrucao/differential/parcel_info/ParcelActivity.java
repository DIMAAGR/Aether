package dev.aether.parcelinfo;

import android.app.Activity;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.PermissionInfo;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;

public final class ParcelActivity extends Activity {
    private static final String OWNER = "dev.aether.parcelinfo";
    private static final String FIRST = OWNER + ".permission.FIRST";
    private static final String SECOND = OWNER + ".permission.SECOND";

    private static void check(boolean condition, String field) {
        if (!condition) throw new IllegalStateException(field);
    }

    private static void verify(PackageManager pm, PermissionInfo info, boolean first) {
        check(OWNER.equals(info.packageName), "owner");
        check((first ? FIRST : SECOND).equals(info.name), "name or declaration order");
        check((first ? "android.permission-group.CAMERA" : "android.permission-group.LOCATION")
                .equals(info.group), "permission group");
        check((first ? "First fixture" : "Second fixture").contentEquals(info.loadLabel(pm)), "label");
        check(info.descriptionRes != 0, "description resource");
        check((first ? "First description" : "Second description")
                .contentEquals(info.loadDescription(pm)), "description");
        check(info.getProtection() == (first ? PermissionInfo.PROTECTION_NORMAL
                : PermissionInfo.PROTECTION_SIGNATURE), "protection");
        check(info.getProtectionFlags() == 0, "protection flags");
    }

    private static PackageInfo listed(PackageManager pm, int flags) {
        PackageInfo found = null;
        for (PackageInfo p : pm.getInstalledPackages(flags)) {
            if (OWNER.equals(p.packageName)) {
                check(found == null, "duplicate own package");
                found = p;
            }
        }
        check(found != null, "missing own package");
        return found;
    }

    private static void absent(PackageInfo p) {
        check(OWNER.equals(p.packageName) && p.permissions == null
                && p.requestedPermissions == null && p.requestedPermissionsFlags == null,
                "projection without GET_PERMISSIONS");
    }

    private static void present(PackageManager pm, PackageInfo p, PermissionInfo a, PermissionInfo b) {
        check(OWNER.equals(p.packageName) && p.permissions != null && p.permissions.length == 2,
                "declaration count");
        verify(pm, p.permissions[0], true);
        verify(pm, p.permissions[1], false);
        check(p.permissions[0].descriptionRes == a.descriptionRes
                && p.permissions[1].descriptionRes == b.descriptionRes, "resource ids");
        check(p.requestedPermissions != null && p.requestedPermissions.length == 1
                && FIRST.equals(p.requestedPermissions[0]), "requested name after declarations");
        check(p.requestedPermissionsFlags != null && p.requestedPermissionsFlags.length == 1,
                "requested flags after declarations");
    }

    private static String query(PackageManager pm) throws PackageManager.NameNotFoundException {
        PermissionInfo a = pm.getPermissionInfo(FIRST, 0);
        PermissionInfo b = pm.getPermissionInfo(SECOND, 0);
        verify(pm, a, true);
        verify(pm, b, false);
        check(a.descriptionRes != b.descriptionRes, "distinct resources");
        absent(pm.getPackageInfo(OWNER, 0));
        absent(listed(pm, 0));
        int flags = PackageManager.GET_PERMISSIONS;
        PackageInfo own = pm.getPackageInfo(OWNER, flags);
        PackageInfo list = listed(pm, flags);
        present(pm, own, a, b);
        present(pm, list, a, b);
        check(own.permissions[0].flags == list.permissions[0].flags
                && own.permissions[1].flags == list.permissions[1].flags
                && own.requestedPermissionsFlags[0] == list.requestedPermissionsFlags[0],
                "package and listing flags");
        try {
            pm.getPackageInfo(OWNER + ".missing", flags);
            throw new IllegalStateException("missing package present");
        } catch (PackageManager.NameNotFoundException expected) {
            // Only this exception demonstrates the public absence contract.
        }
        try {
            pm.getPermissionInfo(OWNER + ".permission.MISSING", 0);
            throw new IllegalStateException("missing declaration present");
        } catch (PackageManager.NameNotFoundException expected) {
            // A refused operation or a malformed parcel must fail the probe.
        }
        return "ok " + a.descriptionRes + " " + b.descriptionRes + " " + a.flags + " " + b.flags
                + " " + own.permissions[0].flags + " " + own.permissions[1].flags
                + " " + own.requestedPermissionsFlags[0];
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        String result;
        try {
            result = query(getPackageManager());
        } catch (PackageManager.NameNotFoundException | RuntimeException failure) {
            result = "failed " + failure.getClass().getSimpleName();
            Log.e("PIF5", result, failure);
        }
        TextView view = new TextView(this);
        view.setText("PermissionInfo " + result);
        setContentView(view);
        Log.i("PIF5", "AETHER_PIF5=" + result);
    }
}
