// Android's mixer for jackbird's own player (M2 step 2, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// 2026-12-14 07:33 UTC): the Flutter app's BitPerfect.mixerFor (crates/player/android/core/src/main/java/
// BitPerfect.kt), without Media3's sink, which this app does not have. Before each song crates/audio's phone output
// asks for the USB DAC's mixer in one of the formats that carry the song as it is (AudioMixerAttributes'
// MIXER_BEHAVIOR_BIT_PERFECT, Android 14 and later), best first; Android takes one, or the song goes through its own
// mixer. While a song goes bit-perfect Android applies no volume: Volume.java follows the phone's, for Rust to apply.
// Rust calls `mixerFor` from the player's thread, through JNI.
//
// cargo-makepad builds the app against Android 13's SDK (API 33), which has no AudioMixerAttributes: Android 14's
// calls are reached by reflection, on a phone that has them.

package es.germade.jackbird.makepad;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioDeviceInfo;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.os.Build;
import android.util.Log;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;

public final class BitPerfect {
    private static final String TAG = "jackbird";

    private BitPerfect() {}

    /** The media attributes the player plays with, as Android's. */
    private static final AudioAttributes ATTRIBUTES = new AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
        .build();

    /** The USB device connected for output, if any. */
    static AudioDeviceInfo usbDevice(Context context) {
        AudioManager manager = context.getSystemService(AudioManager.class);
        if (manager == null) return null;
        for (AudioDeviceInfo device : manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
            if (device.getType() == AudioDeviceInfo.TYPE_USB_HEADSET || device.getType() == AudioDeviceInfo.TYPE_USB_DEVICE) {
                return device;
            }
        }
        return null;
    }

    private static String sampleName(int encoding) {
        switch (encoding) {
            case AudioFormat.ENCODING_PCM_16BIT: return "16-bit";
            case AudioFormat.ENCODING_PCM_24BIT_PACKED: return "24-bit";
            case AudioFormat.ENCODING_PCM_32BIT: return "32-bit";
            case AudioFormat.ENCODING_PCM_FLOAT: return "float";
            case AudioFormat.ENCODING_PCM_8BIT: return "8-bit";
            default: return "encoding " + encoding;
        }
    }

    /** Android's encoding for a sample's name, as `sampleName` writes it; -1 for another. */
    private static int encodingOf(String name) {
        switch (name) {
            case "16-bit": return AudioFormat.ENCODING_PCM_16BIT;
            case "24-bit": return AudioFormat.ENCODING_PCM_24BIT_PACKED;
            case "32-bit": return AudioFormat.ENCODING_PCM_32BIT;
            case "float": return AudioFormat.ENCODING_PCM_FLOAT;
            default: return -1;
        }
    }

    /** Android 14's AudioMixerAttributes, a mixer's format and behaviour. */
    private static Class<?> mixerClass() throws ReflectiveOperationException {
        return Class.forName("android.media.AudioMixerAttributes");
    }

    /** What the USB DAC's mixers offer bit-perfect (`AudioManager.getSupportedMixerAttributes`). */
    private static List<Object> bitPerfectMixers(AudioManager manager, AudioDeviceInfo usb) throws ReflectiveOperationException {
        Class<?> mixer = mixerClass();
        int bitPerfect = mixer.getField("MIXER_BEHAVIOR_BIT_PERFECT").getInt(null);
        Method behavior = mixer.getMethod("getMixerBehavior");
        List<?> offered = (List<?>) AudioManager.class.getMethod("getSupportedMixerAttributes", AudioDeviceInfo.class).invoke(manager, usb);
        List<Object> all = new ArrayList<>();
        for (Object each : offered) {
            if ((Integer) behavior.invoke(each) == bitPerfect) all.add(each);
        }
        return all;
    }

    /** A mixer's format. */
    private static AudioFormat formatOf(Object mixer) throws ReflectiveOperationException {
        return (AudioFormat) mixerClass().getMethod("getFormat").invoke(mixer);
    }

    /** The mixer `mixer` asked of Android for the player's attributes on the USB DAC; whether Android took it. */
    private static boolean prefer(AudioManager manager, AudioDeviceInfo usb, Object mixer) throws ReflectiveOperationException {
        Method set = AudioManager.class.getMethod("setPreferredMixerAttributes", AudioAttributes.class, AudioDeviceInfo.class, mixerClass());
        return (Boolean) set.invoke(manager, ATTRIBUTES, usb, mixer);
    }

    /** Android's own mixer again for the player's attributes on the USB DAC. */
    private static void clear(AudioManager manager, AudioDeviceInfo usb) throws ReflectiveOperationException {
        AudioManager.class.getMethod("clearPreferredMixerAttributes", AudioAttributes.class, AudioDeviceInfo.class).invoke(manager, ATTRIBUTES, usb);
    }

    /**
     * The USB DAC's mixer set to the first of `samples` (by name, best first) it offers bit-perfect at `rate` and
     * `channels`, else Android's own mixer again (with `samples` empty, always). Its answer, five strings: the sample
     * taken ("" for none: through Android's mixer), the device's name ("Android" for the phone's own), the USB DAC's
     * id ("-1": none), "1" when a USB DAC is connected, and what it offers bit-perfect. The phone's volume is followed
     * while the song goes bit-perfect.
     */
    public static String[] mixerFor(Context context, int rate, int channels, String[] samples) {
        Volume.stop();
        AudioManager manager = context.getSystemService(AudioManager.class);
        if (manager == null) return new String[] {"", "Android", "-1", "0", ""};
        AudioDeviceInfo usb = usbDevice(context);
        String device = usb != null && usb.getProductName() != null ? usb.getProductName().toString() : "Android";
        if (Build.VERSION.SDK_INT < 34 || usb == null) {
            return new String[] {"", device, "-1", usb != null ? "1" : "0", ""};
        }
        String id = Integer.toString(usb.getId());
        try {
            List<Object> all = bitPerfectMixers(manager, usb);
            LinkedHashSet<String> described = new LinkedHashSet<>();
            for (Object offered : all) {
                AudioFormat format = formatOf(offered);
                described.add(sampleName(format.getEncoding()) + "/" + format.getSampleRate() / 1000.0);
            }
            String offeredText = String.join(", ", described);
            String takenName = null;
            Object taken = null;
            for (String name : samples) {
                int encoding = encodingOf(name);
                for (Object offered : all) {
                    AudioFormat format = formatOf(offered);
                    if (format.getSampleRate() == rate && format.getChannelCount() == channels && format.getEncoding() == encoding) {
                        takenName = name;
                        taken = offered;
                        break;
                    }
                }
                if (taken != null) break;
            }
            if (taken != null && prefer(manager, usb, taken)) {
                Volume.follow(context, usb);
                Log.i(TAG, "bit-perfect (own player): " + takenName + " at " + rate + "/" + channels + "ch to " + device);
                return new String[] {takenName, device, id, "1", offeredText};
            }
            if (taken != null) {
                Log.w(TAG, "bit-perfect (own player): Android refused the mixer's format " + taken);
            } else if (samples.length > 0) {
                Log.i(TAG, "bit-perfect (own player): the DAC offers none of " + String.join(", ", samples) + " at " + rate + "/" + channels + "ch (it offers " + offeredText + ")");
            }
            clear(manager, usb);
            return new String[] {"", device, id, "1", offeredText};
        } catch (ReflectiveOperationException | RuntimeException error) {
            Log.w(TAG, "bit-perfect (own player): Android's mixer calls failed", error);
            return new String[] {"", device, id, "1", ""};
        }
    }
}
