import android.content.pm.ActivityInfo;
import android.net.Uri;
import android.content.Intent;
import android.content.IntentFilter;
import java.io.File;
import java.util.HashSet;
import java.util.Set;
import java.lang.reflect.Method;

/** Runs the OS certificate verifier on fixture archives without installing them. */
public final class ProfileSignatures {
    private static Object verify(String path, boolean valid) throws Exception {
        Class<?> parser = Class.forName("android.content.pm.parsing.result.ParseTypeImpl");
        Object input = parser.getMethod("forDefaultParsing").invoke(null);
        Method verifier = Class.forName("android.util.apk.ApkSignatureVerifier").getMethod(
                "verify", Class.forName("android.content.pm.parsing.result.ParseInput"),
                String.class, int.class);
        Object result = verifier.invoke(null, input, path, 3);
        if ((boolean) parser.getMethod("isError").invoke(result) == valid) {
            throw new AssertionError(path + " verification: " + parser.getMethod("getErrorMessage").invoke(result));
        }
        return parser.getMethod("getResult").invoke(result);
    }

    private static void checkInstaller(String path) throws Exception {
        // PackageParser.parsePackage returns the original parsed activity intent filters.
        Class<?> parser = Class.forName("android.content.pm.PackageParser");
        Object pkg = parser.getMethod("parsePackage", File.class, int.class)
                .invoke(parser.getConstructor().newInstance(), new File(path), 0);
        String packageName = (String) pkg.getClass().getField("packageName").get(pkg);
        if (!"com.android.packageinstaller".equals(packageName)) {
            throw new AssertionError(packageName);
        }
        for (String action : new String[] {Intent.ACTION_INSTALL_PACKAGE, Intent.ACTION_UNINSTALL_PACKAGE}) {
            boolean install = action.equals(Intent.ACTION_INSTALL_PACKAGE);
            String type = install ? "application/vnd.android.package-archive" : null;
            Uri uri = Uri.parse(install ? "content://test/fixture.apk" : "package:dev.aether.fixture");
            Set<String> matches = new HashSet<>();
            for (Object activity : (Iterable<?>) pkg.getClass().getField("activities").get(pkg)) {
                ActivityInfo info = (ActivityInfo) activity.getClass().getField("info").get(activity);
                if (!info.exported) continue;
                for (Object entry : (Iterable<?>) activity.getClass().getField("intents").get(activity)) {
                    IntentFilter filter = (IntentFilter) entry;
                    if (filter.match(action, type, uri.getScheme(), uri, Set.of(Intent.CATEGORY_DEFAULT),
                            "AetherFixture") >= 0) {
                        matches.add(info.name);
                    }
                }
            }
            String expected = packageName + (install ? ".InstallStart" : ".UninstallerActivity");
            if (!matches.equals(Set.of(expected))) throw new AssertionError(action + " " + matches);
            System.out.println(action + "=" + expected);
        }
    }

    public static void main(String[] args) throws Exception {
        Object reference = verify("/system/framework/framework-res.apk", true);
        Object platform = verify(args[0], true);
        Object shared = verify(args[1], true);
        verify(args[2], false);
        Class<?> details = platform.getClass();
        Method check = details.getMethod("checkCapability", details, int.class);
        int permission = Class.forName("android.content.pm.SigningDetails$CertCapabilities")
                .getField("PERMISSION").getInt(null);
        if (!(boolean) check.invoke(shared, platform, permission)
                || (boolean) check.invoke(reference, platform, permission)
                || (boolean) check.invoke(platform, reference, permission)) {
            throw new AssertionError("unexpected signature capability");
        }
        if (args.length == 4) {
            Object installer = verify(args[3], true);
            if (!(boolean) check.invoke(installer, platform, permission)
                    || (boolean) check.invoke(installer, reference, permission)) {
                throw new AssertionError("unexpected installer permission capability");
            }
            checkInstaller(args[3]);
            System.out.println("installer_v3=verified fixture_permission_capability=true google=false");
        }
        System.out.println("verified_v3=3 tampered=rejected fixture_permission_capability=true "
                + "google_to_fixture=false fixture_to_google=false");
    }
}
