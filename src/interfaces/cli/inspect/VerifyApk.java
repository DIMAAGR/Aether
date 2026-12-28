// Checkout-only adapter for the pinned Android SDK apksig. No APK classes
// are loaded. Hash and signature are computed on the same bounded bytes.
import com.android.apksig.ApkVerifier;
import com.android.apksig.util.DataSources;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.util.HexFormat;

class VerifyApk {
    static String digest(byte[] bytes) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
    }

    public static void main(String[] args) throws Exception {
        int length = Integer.parseInt(args[0]);
        if (length < 1 || length > 268435456) System.exit(3);
        byte[] bytes = new byte[length];
        if (System.in.readNBytes(bytes, 0, length) != length || System.in.read() != -1) {
            System.err.println("entrada alterada durante a leitura");
            System.exit(3);
        }
        try {
            var result = new ApkVerifier.Builder(DataSources.asDataSource(ByteBuffer.wrap(bytes)))
                    .setMinCheckedPlatformVersion(35).setMaxCheckedPlatformVersion(35)
                    .build().verify();
            if (!result.isVerified() || result.getSignerCertificates().isEmpty()) {
                System.err.println("assinatura não verificada para API 35");
                for (var issue : result.getAllErrors()) System.err.println(issue.getIssue().name());
                System.exit(3);
            }
            var scheme = result.isVerifiedUsingV31Scheme() ? "v3.1" :
                    result.isVerifiedUsingV3Scheme() ? "v3" :
                    result.isVerifiedUsingV2Scheme() ? "v2" : "v1";
            if (scheme.equals("v1")) {
                // Inert storage gets no signer identity or launch grant.
                if (args.length == 2 && args[1].equals("storage") && result.isVerifiedUsingV1Scheme()) {
                    System.out.println("STORAGE-V1 " + digest(bytes));
                    return;
                }
                System.err.println("somente v1, fora do perfil v2/v3");
                System.exit(3);
            }
            var output = new StringBuilder("API=35 scheme=" + scheme + " SHA256=" + digest(bytes) + "\n");
            for (var cert : result.getSignerCertificates())
                output.append("signer=").append(digest(cert.getEncoded())).append('\n');
            var lineage = result.getSigningCertificateLineage();
            if (lineage != null)
                for (var cert : lineage.getCertificatesInLineage()) {
                    // The bits of SigningDetails.CertCapabilities.
                    var may = lineage.getSignerCapabilities(cert);
                    int flags = (may.hasInstalledData() ? 1 : 0) | (may.hasSharedUid() ? 2 : 0)
                            | (may.hasPermission() ? 4 : 0) | (may.hasRollback() ? 8 : 0)
                            | (may.hasAuth() ? 16 : 0);
                    output.append("lineage=").append(digest(cert.getEncoded()))
                            .append(' ').append(flags).append('\n');
                }
            System.out.print(output);
        } catch (com.android.apksig.apk.ApkFormatException | IllegalArgumentException e) {
            System.err.println("APK inválido: " + e.getClass().getSimpleName());
            System.exit(3);
        }
    }
}
