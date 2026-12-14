// The phone's volume while a song goes bit-perfect (M2 step 2, from the Flutter app's Volume.kt,
// crates/player/android/core/src/main/java/Volume.kt). Android's mixer then applies no volume and leaves it to the
// DAC, and a DAC on a phone seldom has one Android drives: the gain Android's own curve gives the media volume's step
// on that device is applied by Rust (crates/audio's phone output) instead. At the top step the gain is exactly 1, and
// the samples go untouched. Each change reaches Rust as Playing's other events do (`Playing.said("gain …")`), on the
// thread of Rust's that waits there: Java never calls Rust.

package es.germade.jackbird.makepad;

import android.content.Context;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

public final class Volume {
    private Volume() {}

    /** How often the volume is read while a song goes bit-perfect, in milliseconds. */
    private static final long EVERY = 200L;

    /** The range Android's curve is replaced by when it cannot be read for the device, in dB. */
    private static final float RANGE_DB = 60f;

    private static final String TAG = "jackbird";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private static AudioManager manager;
    private static int deviceType = AudioDeviceInfo.TYPE_USB_HEADSET;
    private static int index = -1;
    private static boolean muted;
    private static float gain = 1f;

    private static final Runnable POLL = new Runnable() {
        @Override
        public void run() {
            read();
            MAIN.postDelayed(this, EVERY);
        }
    };

    /** Follows the media volume for `device` from now on, read at once: a song never starts at full scale. */
    static void follow(Context context, AudioDeviceInfo device) {
        AudioManager found = context.getSystemService(AudioManager.class);
        if (found == null) return;
        synchronized (Volume.class) {
            manager = found;
            deviceType = device.getType();
            index = -1;
        }
        read();
        MAIN.removeCallbacks(POLL);
        MAIN.postDelayed(POLL, EVERY);
    }

    /** Stops following it: the song goes through Android's mixer, which applies the volume itself. */
    static void stop() {
        MAIN.removeCallbacks(POLL);
        synchronized (Volume.class) {
            manager = null;
            index = -1;
            gain = 1f;
        }
        Playing.said("gain 1");
    }

    /** Reads the media volume; a change of the step sets the gain, and Rust is told. */
    private static void read() {
        float now;
        synchronized (Volume.class) {
            if (manager == null) return;
            int step = manager.getStreamVolume(AudioManager.STREAM_MUSIC);
            boolean silent = manager.isStreamMute(AudioManager.STREAM_MUSIC);
            if (step == index && silent == muted) return;
            index = step;
            muted = silent;
            int top = manager.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
            if (silent || step <= 0) gain = 0f;
            else if (step >= top) gain = 1f;
            else gain = gainOf(decibels(step, top));
            now = gain;
            Log.i(TAG, "bit-perfect: the phone's volume at " + step + " of " + top + (silent ? ", muted" : "") + ": gain " + gain);
        }
        Playing.said("gain " + now);
    }

    /** The step's level on the device as Android's curve gives it; a curve of RANGE_DB if it cannot. */
    private static float decibels(int step, int top) {
        float curve = RANGE_DB * ((float) step / top - 1f);
        try {
            return manager.getStreamVolumeDb(AudioManager.STREAM_MUSIC, step, deviceType);
        } catch (IllegalArgumentException error) {
            return curve;
        }
    }

    /** A level in dB as a gain, within 0 and 1 (0 for silence, or a level that is not a number). */
    static float gainOf(float decibels) {
        if (Float.isNaN(decibels) || decibels == Float.NEGATIVE_INFINITY) return 0f;
        return Math.max(0f, Math.min(1f, (float) Math.pow(10.0, decibels / 20.0)));
    }
}
