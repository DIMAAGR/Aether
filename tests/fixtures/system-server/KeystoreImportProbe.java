// Own, ephemeral AES key only. Never read Android system aliases or log key material.
import android.security.keystore.KeyInfo;
import android.security.keystore.KeyProperties;
import android.security.keystore.KeyProtection;
import java.security.KeyStore;
import java.security.Security;
import java.util.UUID;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.GCMParameterSpec;

public final class KeystoreImportProbe {
    public static void main(String[] args) throws Exception {
        if (Security.getProvider("AndroidKeyStore") == null) {
            Class.forName("android.security.keystore2.AndroidKeyStoreProvider")
                    .getMethod("install").invoke(null);
        }
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        String alias = "aether-probe-" + UUID.randomUUID();
        if (store.containsAlias(alias)) throw new AssertionError("alias collision");
        KeyGenerator generator = KeyGenerator.getInstance("AES");
        generator.init(256);
        SecretKey key = generator.generateKey();
        KeyProtection policy = new KeyProtection.Builder(KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build();
        try {
            store.setEntry(alias, new KeyStore.SecretKeyEntry(key), policy);
            SecretKey managed = (SecretKey) store.getKey(alias, null);
            KeyInfo info = (KeyInfo) SecretKeyFactory.getInstance("AES", "AndroidKeyStore")
                    .getKeySpec(managed, KeyInfo.class);
            if (info.getOrigin() != KeyProperties.ORIGIN_IMPORTED || info.getKeySize() != 256
                    || info.getPurposes() != KeyProperties.PURPOSE_DECRYPT || managed.getEncoded() != null) {
                throw new AssertionError("unexpected imported key policy");
            }
            System.out.println("AES-256 imported decrypt-only nonexportable level=" + info.getSecurityLevel());
            Cipher enc = Cipher.getInstance("AES/GCM/NoPadding");
            enc.init(Cipher.ENCRYPT_MODE, key);
            byte[] sealed = enc.doFinal(new byte[]{42});
            Cipher dec = Cipher.getInstance("AES/GCM/NoPadding");
            dec.init(Cipher.DECRYPT_MODE, managed, new GCMParameterSpec(128, enc.getIV()));
            if (!java.util.Arrays.equals(dec.doFinal(sealed), new byte[]{42})) throw new AssertionError();
            try {
                Cipher.getInstance("AES/GCM/NoPadding").init(Cipher.ENCRYPT_MODE, managed);
                throw new AssertionError("encryption unexpectedly allowed");
            } catch (java.security.InvalidKeyException expected) {
                System.out.println("decryption passed, encryption denied");
            }
        } finally {
            store.deleteEntry(alias);
            if (store.containsAlias(alias)) throw new AssertionError("key retained");
            System.out.println("alias absent after deletion");
        }
    }
}
