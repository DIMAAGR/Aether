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
        System.out.println("verified_v3=3 tampered=rejected fixture_permission_capability=true "
                + "google_to_fixture=false fixture_to_google=false");
    }
}
