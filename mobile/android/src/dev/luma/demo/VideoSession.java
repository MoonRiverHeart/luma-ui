package dev.luma.demo;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import java.io.File;
import java.io.FileOutputStream;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Called on the video account worker, never on the frame or audio threads. */
final class VideoSession {
    private static final String ALIAS = "dev.luma.demo.bilibili";
    private static final int IV_BYTES = 12;
    private static Context app;

    static synchronized void init(Context context) {
        app = context.getApplicationContext();
    }

    private static AtomicFile file() {
        return new AtomicFile(new File(app.getNoBackupFilesDir(), "video-session.v1"));
    }

    private static SecretKey key(boolean create) throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        SecretKey existing = (SecretKey) store.getKey(ALIAS, null);
        if (existing != null || !create) return existing;
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).build());
        return generator.generateKey();
    }

    static synchronized byte[] read() {
        try {
            AtomicFile file = file();
            if (!file.getBaseFile().exists()) return new byte[0];
            if (file.getBaseFile().length() > 2048 + IV_BYTES + 16) return null;
            byte[] data = file.readFully();
            if (data.length <= IV_BYTES + 16) return null;
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key(false), new GCMParameterSpec(128, data, 0, IV_BYTES));
            return cipher.doFinal(data, IV_BYTES, data.length - IV_BYTES);
        } catch (Exception unavailable) {
            return null;
        }
    }

    static synchronized boolean write(byte[] token) {
        try {
            AtomicFile file = file();
            if (token.length == 0) {
                file.delete();
                return !file.getBaseFile().exists();
            }
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key(true));
            byte[] iv = cipher.getIV();
            if (iv.length != IV_BYTES) return false;
            byte[] ciphertext = cipher.doFinal(token);
            FileOutputStream stream = file.startWrite();
            try {
                stream.write(iv);
                stream.write(ciphertext);
                file.finishWrite(stream);
            } catch (Exception error) {
                file.failWrite(stream);
                return false;
            }
            return true;
        } catch (Exception unavailable) {
            return false;
        } finally {
            Arrays.fill(token, (byte) 0);
        }
    }
}
