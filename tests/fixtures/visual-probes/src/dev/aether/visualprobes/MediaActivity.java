package dev.aether.visualprobes;

import android.app.Activity;
import android.media.MediaPlayer;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;

// The MediaPlayer contract of the hosted runtime (AET-153). First, which
// library serves each Binder JNI helper that libmedia_jni imports, logged
// before anything can abort. Then a player on its own thread: create it and
// give it the app's own silent file. Nothing is ever started, so no sound
// can reach the host whatever the outcome.
public final class MediaActivity extends Activity {
    private static final String TAG = "AetherMediaProbe";
    private static final String[] HELPERS = {
        "_ZN7android19parcelForJavaObjectEP7_JNIEnvP8_jobject",
        "_ZN7android20ibinderForJavaObjectEP7_JNIEnvP8_jobject",
        "_ZN7android20javaObjectForIBinderEP7_JNIEnvRKNS_2spINS_7IBinderEEE",
        "_ZN7android22createJavaParcelObjectEP7_JNIEnv",
    };

    private static native String binding(String library, String[] symbols);

    private TextView view;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String result;
        try {
            Class.forName("android.media.MediaPlayer");
            result = "class=ok";
        } catch (Throwable error) {
            result = "class=" + error.getClass().getSimpleName();
        }
        try {
            System.loadLibrary("aethermedia");
            result += " " + binding("libmedia_jni.so", HELPERS);
        } catch (Throwable error) {
            result += " binding=" + error.getClass().getSimpleName();
        }
        Log.i(TAG, "media: " + result);
        view = new TextView(this);
        view.setGravity(Gravity.CENTER);
        view.setText(result);
        view.setTextSize(16);
        setContentView(view);
        File silence = new File(getFilesDir(), "silence.wav");
        new Thread(() -> play(silence), "AetherMediaProbe").start();
    }

    private void play(File silence) {
        String result;
        MediaPlayer player = null;
        try {
            writeSilence(silence);
            player = new MediaPlayer();
            result = "player=created";
            player.setDataSource(silence.getPath());
            result += " source=ok";
            player.prepare();
            result += " prepare=ok";
        } catch (Throwable error) {
            result = (player == null ? "player=" : "player=created failure=")
                    + error.getClass().getSimpleName();
        } finally {
            if (player != null) player.release();
        }
        Log.i(TAG, "player: " + result);
        final String shown = result;
        runOnUiThread(() -> view.append("\n" + shown));
    }

    // 0.1 s of 8 kHz mono 16-bit PCM silence in a RIFF/WAVE container.
    private static void writeSilence(File file) throws java.io.IOException {
        int samples = 800, data = samples * 2;
        byte[] wav = new byte[44 + data];
        put(wav, 0, "RIFF");
        int32(wav, 4, 36 + data);
        put(wav, 8, "WAVEfmt ");
        int32(wav, 16, 16);
        wav[20] = 1; // PCM
        wav[22] = 1; // mono
        int32(wav, 24, 8000);
        int32(wav, 28, 16000);
        wav[32] = 2;
        wav[34] = 16;
        put(wav, 36, "data");
        int32(wav, 40, data);
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(wav);
        }
    }

    private static void put(byte[] out, int at, String ascii) {
        for (int i = 0; i < ascii.length(); i++) out[at + i] = (byte) ascii.charAt(i);
    }

    private static void int32(byte[] out, int at, int value) {
        for (int i = 0; i < 4; i++) out[at + i] = (byte) (value >>> (8 * i));
    }
}
