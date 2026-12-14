// The player's session (M2 step 2, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14 07:33 UTC; M1's
// proof of the background before it): a foreground service of the media playback kind, with a notification in
// Android's MediaStyle and a MediaSession, Android's own (no AndroidX, which cargo-makepad cannot build). Rust
// sounds the music (jackbird-audio, through AAudio) and says here what the session shows: the song's title, artist,
// album and cover, its length, where it is, playing or paused (`show`). The session's keys (the notification's, the
// lock screen's, a headset's) and the volume's gain (Volume.java) go into a queue, and a thread of Rust's waits in
// `next()` for each: Java never calls Rust, so there is no native method and no unsafe code.

package es.germade.jackbird.makepad;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import java.util.concurrent.LinkedBlockingQueue;

public final class Playing extends Service {
    private static final int NOTIFICATION = 1;
    private static final String CHANNEL = "playing";
    private static final String PREVIOUS = "previous", PLAY = "play", PAUSE = "pause", NEXT = "next", STOP = "stop";

    /** What happened, oldest first, until Rust takes it: a key, "seek <ms>", or "gain <0–1>". */
    private static final LinkedBlockingQueue<String> EVENTS = new LinkedBlockingQueue<>();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    /** The service while it runs. */
    private static volatile Playing running;

    /** What Rust said last (the main thread's). */
    private static String channelName = "";
    private static String[] keyNames = {"", "", "", ""};
    private static String key;
    private static String title = "", artist = "", album = "";
    private static Bitmap cover;
    private static long duration, position, at;
    private static boolean playing;

    private MediaSession session;
    private PowerManager.WakeLock awake;

    /** The next thing that happened, waited for. Rust's thread waits here. */
    public static String next() throws InterruptedException {
        return EVENTS.take();
    }

    /** Something for Rust (Volume's gain). */
    static void said(String event) {
        EVENTS.add(event);
    }

    /**
     * What the session shows, as Rust says it: `texts` (the channel's name, then the keys' names: previous, play,
     * pause, next), the song (`songKey`, none: nothing loaded, and the service ends), its title, artist and album,
     * its cover's bytes (none: the one it had, for the same song), its length and where it is (ms), and whether it
     * plays. The service starts in the foreground the first time, from the activity in sight (Android allows it then).
     */
    public static void show(Context context, String[] texts, String songKey, String songTitle, String songArtist,
                            String songAlbum, byte[] coverBytes, long length, long now, boolean on) {
        Context app = context.getApplicationContext();
        MAIN.post(() -> {
            if (texts.length == 5) {
                channelName = texts[0];
                keyNames = new String[] {texts[1], texts[2], texts[3], texts[4]};
            }
            if (songKey == null) {
                key = null;
                playing = false;
                Playing service = running;
                if (service != null) service.end();
                return;
            }
            if (coverBytes != null) {
                cover = BitmapFactory.decodeByteArray(coverBytes, 0, coverBytes.length);
            } else if (!songKey.equals(key)) {
                cover = null;
            }
            key = songKey;
            title = songTitle;
            artist = songArtist;
            album = songAlbum;
            duration = length;
            position = now;
            at = SystemClock.elapsedRealtime();
            playing = on;
            Playing service = running;
            if (service != null) {
                service.refresh();
            } else {
                try {
                    app.startForegroundService(new Intent(app, Playing.class));
                } catch (RuntimeException refused) {
                    // Out of sight Android refuses it (12 and later): the next `show` with the app in sight starts it.
                    android.util.Log.w("jackbird", "the player's session could not start: " + refused);
                }
            }
        });
    }

    @Override
    public void onCreate() {
        super.onCreate();
        getSystemService(NotificationManager.class)
            .createNotificationChannel(new NotificationChannel(CHANNEL, channelName, NotificationManager.IMPORTANCE_LOW));
        session = new MediaSession(this, "jackbird");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { EVENTS.add(PLAY); }
            @Override public void onPause() { EVENTS.add(PAUSE); }
            @Override public void onSkipToNext() { EVENTS.add(NEXT); }
            @Override public void onSkipToPrevious() { EVENTS.add(PREVIOUS); }
            @Override public void onStop() { EVENTS.add(STOP); }
            @Override public void onSeekTo(long to) { EVENTS.add("seek " + to); }
        }, MAIN);
        session.setActive(true);
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "jackbird:playing");
        awake.setReferenceCounted(false);
        running = this;
        session.setMetadata(metadata());
        session.setPlaybackState(state());
        Notification notification = notification();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIFICATION, notification);
        }
        hold();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        // A key of the notification's (Android before 13 sends these; later ones go through the session).
        String action = intent == null ? null : intent.getAction();
        if (action != null) EVENTS.add(action);
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onDestroy() {
        running = null;
        if (awake.isHeld()) awake.release();
        session.setActive(false);
        session.release();
        super.onDestroy();
    }

    /** Nothing loaded: the notification goes, and the service ends. */
    private void end() {
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
    }

    /** The session and the notification as Rust said last. */
    private void refresh() {
        session.setMetadata(metadata());
        session.setPlaybackState(state());
        getSystemService(NotificationManager.class).notify(NOTIFICATION, notification());
        hold();
    }

    /** The phone kept awake while the music plays (the screen off), let sleep once it does not. */
    private void hold() {
        if (playing && !awake.isHeld()) awake.acquire();
        else if (!playing && awake.isHeld()) awake.release();
    }

    private MediaMetadata metadata() {
        MediaMetadata.Builder built = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, duration);
        if (cover != null) built.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover);
        return built.build();
    }

    private PlaybackState state() {
        return new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_STOP
                | PlaybackState.ACTION_SEEK_TO)
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position, playing ? 1f : 0f, at)
            .build();
    }

    private Notification.Action action(int icon, String name, String event, int code) {
        PendingIntent intent = PendingIntent.getService(this, code, new Intent(this, Playing.class).setAction(event), PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), name, intent).build();
    }

    private Notification notification() {
        Notification.Builder builder = new Notification.Builder(this, CHANNEL);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) builder.setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE));
        if (cover != null) builder.setLargeIcon(cover);
        PendingIntent dismissed = PendingIntent.getService(this, 5, new Intent(this, Playing.class).setAction(STOP), PendingIntent.FLAG_IMMUTABLE);
        return builder
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title)
            .setContentText(artist)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            // Paused, it can be swiped away: the music stops.
            .setOngoing(playing)
            .setDeleteIntent(dismissed)
            .setShowWhen(false)
            .addAction(action(android.R.drawable.ic_media_previous, keyNames[0], PREVIOUS, 1))
            .addAction(playing
                ? action(android.R.drawable.ic_media_pause, keyNames[2], PAUSE, 2)
                : action(android.R.drawable.ic_media_play, keyNames[1], PLAY, 3))
            .addAction(action(android.R.drawable.ic_media_next, keyNames[3], NEXT, 4))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2))
            .build();
    }
}
