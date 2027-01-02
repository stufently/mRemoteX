package io.mremotex;

import static java.nio.charset.StandardCharsets.UTF_8;

import android.hardware.biometrics.BiometricPrompt;
import android.os.*;
import android.security.keystore.*;
import android.util.Base64;
import java.io.*;
import java.security.*;
import java.util.Arrays;
import java.util.function.Consumer;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;

final class Vault {
    static final class Access {
        byte[] password, key;
        Access(byte[] password, byte[] key) {
            this.password = password;
            this.key = key;
        }
        void wipe() {
            Arrays.fill(password, (byte) 0);
            if (key != null)
                Arrays.fill(key, (byte) 0);
        }
        byte[] pack() {
            return java.nio.ByteBuffer
                .allocate(4 + password.length + (key == null ? 0 : key.length))
                .putInt(password.length)
                .put(password)
                .put(key == null ? new byte[0] : key)
                .array();
        }
        static Access unpack(byte[] plain) {
            java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(plain);
            int n = b.getInt();
            if (n < 0 || n > b.remaining())
                throw new IllegalArgumentException();
            byte[] pass = new byte[n];
            b.get(pass);
            byte[] key = b.hasRemaining() ? new byte[b.remaining()] : null;
            if (key != null)
                b.get(key);
            return new Access(pass, key);
        }
    }

    // One authentication per encryption or decryption. Bind to the exact account.
    static void authorize(Main app, Main.Tab t, Access save, Consumer<Access> done) {
        String alias = "login." + t.profile.optString("id");
        boolean write = save != null;
        try {
            KeyStore store = KeyStore.getInstance("AndroidKeyStore");
            store.load(null);
            if (write && !store.containsAlias(alias)) {
                KeyGenerator g = KeyGenerator.getInstance("AES", "AndroidKeyStore");
                KeyGenParameterSpec.Builder spec =
                    new KeyGenParameterSpec
                        .Builder(
                            alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                        .setUserAuthenticationRequired(true)
                        .setInvalidatedByBiometricEnrollment(true);
                if (Build.VERSION.SDK_INT >= 30)
                    spec.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG);
                g.init(spec.build());
                g.generateKey();
            }
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            Key k = store.getKey(alias, null);
            byte[] encrypted =
                write ? null : Base64.decode(app.prefs.getString(alias, ""), Base64.NO_WRAP);
            if (write)
                c.init(Cipher.ENCRYPT_MODE, k);
            else
                c.init(Cipher.DECRYPT_MODE, k, new GCMParameterSpec(128, encrypted, 0, 12));
            BiometricPrompt.Builder prompt =
                new BiometricPrompt.Builder(app)
                    .setTitle(write ? "Protect login" : "Unlock login")
                    .setSubtitle(t.user + " @ " + t.address)
                    .setNegativeButton("Cancel", app.getMainExecutor(), (d, w) -> {
                        if (save != null)
                            save.wipe();
                    });
            if (Build.VERSION.SDK_INT >= 30)
                prompt.setAllowedAuthenticators(
                    android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG);
            prompt.build().authenticate(new BiometricPrompt.CryptoObject(c),
                new CancellationSignal(), app.getMainExecutor(),
                new BiometricPrompt.AuthenticationCallback() {
                    public void onAuthenticationError(int code, CharSequence error) {
                        if (save != null)
                            save.wipe();
                        app.note("Biometric login unavailable or cancelled");
                    }
                    public void onAuthenticationSucceeded(
                        BiometricPrompt.AuthenticationResult result) {
                        byte[] plain = null;
                        try {
                            if (app.isDestroyed() || result.getCryptoObject().getCipher() != c)
                                throw new GeneralSecurityException();
                            c.updateAAD((alias + "\0" + t.address + "\0" + t.user).getBytes(UTF_8));
                            if (write) {
                                plain = save.pack();
                                byte[] body = c.doFinal(plain);
                                byte[] blob = java.nio.ByteBuffer.allocate(12 + body.length)
                                                  .put(c.getIV())
                                                  .put(body)
                                                  .array();
                                t.pending = Base64.encodeToString(blob, Base64.NO_WRAP);
                                done.accept(save);
                            } else {
                                plain = c.doFinal(encrypted, 12, encrypted.length - 12);
                                done.accept(Access.unpack(plain));
                            }
                        } catch (Exception e) {
                            if (save != null)
                                save.wipe();
                            app.note(
                                "Login unavailable. Check the account or forget the saved login.");
                        } finally {
                            if (plain != null)
                                Arrays.fill(plain, (byte) 0);
                        }
                    }
                });
        } catch (Exception e) {
            if (save != null)
                save.wipe();
            app.note("Set up strong biometrics or forget the old login and save again.");
        }
    }
    static void forget(Main app, String id) {
        String alias = "login." + id;
        app.prefs.edit().remove(alias).remove("account." + id).apply();
        for (Main.Tab t : Main.tabs.values())
            if (t.profile.optString("id").equals(id))
                t.release();
        try {
            KeyStore store = KeyStore.getInstance("AndroidKeyStore");
            store.load(null);
            store.deleteEntry(alias);
        } catch (Exception e) {
            app.note("Could not remove the device key");
        }
    }
}
