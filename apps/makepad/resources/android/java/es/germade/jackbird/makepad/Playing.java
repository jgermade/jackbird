// M1's proof of the phone's background (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14 01:20 UTC): a
// foreground service of the media playback kind, with a notification in Android's MediaStyle and a MediaSession,
// Android's own (no AndroidX, which cargo-makepad cannot build). It plays nothing yet. Its keys (the
// notification's, the lock screen's, a headset's when Android routes them here) go into a queue, and a thread of
// Rust's waits in `next()` for each: Java never calls Rust, so there is no native method and no unsafe code. Rust
// answers with `playing(boolean)`, which the notification and the session show.

package es.germade.jackbird.makepad;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import java.util.concurrent.LinkedBlockingQueue;

public final class Playing extends Service {
    private static final int NOTIFICATION = 1;
    private static final String CHANNEL = "playing";
    private static final String PREVIOUS = "previous", PLAY = "play", PAUSE = "pause", NEXT = "next", STOP = "stop";

    /** The keys pressed, oldest first, until Rust takes them. */
    private static final LinkedBlockingQueue<String> KEYS = new LinkedBlockingQueue<>();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    /** The service while it runs. */
    private static volatile Playing running;
    /** Rust's last answer. */
    private static volatile boolean playing;
    /** The texts, Rust's (locales/): the channel's name, the title, and the keys' (previous, play, pause, next). */
    private static volatile String channelName = "", title = "";
    private static volatile String[] keyNames = {"", "", "", ""};

    private MediaSession session;

    /**
     * Starts the service in the foreground, from the activity in sight (Android allows it then), with its texts.
     */
    public static void start(Context context, String channel, String songTitle, String[] keys) {
        channelName = channel;
        title = songTitle;
        if (keys.length == 4) keyNames = keys.clone();
        context.startForegroundService(new Intent(context, Playing.class));
    }

    /** The next key pressed ("previous", "play", "pause", "next", "stop"), waited for. Rust's thread waits here. */
    public static String next() throws InterruptedException {
        return KEYS.take();
    }

    /** Rust's answer: playing or paused, which the notification and the session then show. */
    public static void playing(boolean now) {
        playing = now;
        MAIN.post(() -> {
            Playing service = running;
            if (service != null) service.show();
        });
    }

    @Override
    public void onCreate() {
        super.onCreate();
        getSystemService(NotificationManager.class)
            .createNotificationChannel(new NotificationChannel(CHANNEL, channelName, NotificationManager.IMPORTANCE_LOW));
        session = new MediaSession(this, "jackbird");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { KEYS.add(PLAY); }
            @Override public void onPause() { KEYS.add(PAUSE); }
            @Override public void onSkipToNext() { KEYS.add(NEXT); }
            @Override public void onSkipToPrevious() { KEYS.add(PREVIOUS); }
            @Override public void onStop() { KEYS.add(STOP); }
        }, MAIN);
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title).build());
        session.setActive(true);
        running = this;
        Notification notification = notification();
        session.setPlaybackState(state());
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIFICATION, notification);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        // A key of the notification's (Android before 13 sends these; later ones go through the session).
        String key = intent == null ? null : intent.getAction();
        if (key != null) KEYS.add(key);
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onDestroy() {
        running = null;
        session.setActive(false);
        session.release();
        super.onDestroy();
    }

    /** The notification and the session as Rust last answered. */
    private void show() {
        session.setPlaybackState(state());
        getSystemService(NotificationManager.class).notify(NOTIFICATION, notification());
    }

    private PlaybackState state() {
        return new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_STOP)
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, PlaybackState.PLAYBACK_POSITION_UNKNOWN, playing ? 1f : 0f)
            .build();
    }

    private Notification.Action action(int icon, String name, String key, int code) {
        PendingIntent intent = PendingIntent.getService(this, code, new Intent(this, Playing.class).setAction(key), PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), name, intent).build();
    }

    private Notification notification() {
        Notification.Builder builder = new Notification.Builder(this, CHANNEL);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) builder.setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE));
        return builder
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(true)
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
