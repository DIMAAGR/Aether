package org.example.caller;

import android.content.Context;
import android.content.Intent;
import android.content.pm.*;
import android.os.Process;
import java.security.MessageDigest;

/** What the package manager says of the callee, of an app that is not declared and of one that is not there. */
final class Packages {
    private interface Step {
        Object run() throws Exception;
    }

    private final PackageManager manager;
    private final String own;
    private final String other;

    Packages(Context context) {
        manager = context.getPackageManager();
        own = context.getPackageName();
        other = own.endsWith("caller") ? "org.example.sibling" : "org.example.caller";
    }

    private static void step(String name, Step step) {
        String answer;
        try {
            answer = String.valueOf(step.run());
        } catch (Exception e) {
            answer = e.getClass().getSimpleName();
        }
        CallerActivity.say("package " + name + ": " + answer);
    }

    private byte[] digest(String name) throws Exception {
        PackageInfo info = manager.getPackageInfo(name, PackageManager.GET_SIGNING_CERTIFICATES);
        return MessageDigest.getInstance("SHA-256")
                .digest(info.signingInfo.getApkContentsSigners()[0].toByteArray());
    }

    void run() {
        String callee = "org.example.callee";
        step("own", () -> manager.checkSignatures(own, own) == 0
                && own.equals(manager.getNameForUid(Process.myUid())));
        step("info", () -> {
            PackageInfo info = manager.getPackageInfo(callee, PackageManager.GET_PERMISSIONS);
            return info.versionName + " " + info.packageName + " " + info.permissions.length;
        });
        step("application", () -> {
            ApplicationInfo info = manager.getApplicationInfo(callee, 0);
            int uid = manager.getPackageUid(callee, 0);
            return info.targetSdkVersion + " " + (info.uid == uid && uid != Process.myUid()) + " "
                    + String.join(",", manager.getPackagesForUid(uid));
        });
        step("certificate", () -> {
            byte[] digest = digest(callee);
            return manager.hasSigningCertificate(callee, digest, PackageManager.CERT_INPUT_SHA256)
                    + " same " + java.util.Arrays.equals(digest, digest(own))
                    + " compared " + manager.checkSignatures(own, callee);
        });
        step("provider", () -> manager.resolveContentProvider("org.example.callee.notes", 0).name);
        step("service", () -> manager.queryIntentServices(
                new Intent("org.example.callee.OPEN").setPackage(callee), 0).size());
        for (String name : new String[] {other, "org.example.absent"}) {
            step(name, () -> manager.getPackageInfo(name, 0).packageName);
            step(name, () -> manager.checkSignatures(own, name));
            step(name, () -> manager.getPackageUid(name, 0));
        }
    }
}
