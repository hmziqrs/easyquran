package fyi.easyquran.media;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;

import java.util.function.IntConsumer;

/**
 * The recitation player's media session, its notification and the foreground service that keeps the app running while
 * it plays ({@code src/services/media_session/android.rs} calls the static methods over JNI). Java because Android takes
 * the session's callback and the service as classes only. Everything after a call's hop runs on the UI thread.
 */
public final class Playback extends Service {
    private static final String TAG = "easyquran";
    private static final String CHANNEL = "recitation";
    private static final int NOTIFICATION = 0x4551;
    private static final String EXTRA_COMMAND = "command";

    // `Command`'s numbers in `media_session.rs`.
    private static final int PLAY = 0;
    private static final int PAUSE = 1;
    private static final int PREVIOUS = 3;
    private static final int NEXT = 4;
    private static final int SEEK_BACKWARD = 5;
    private static final int SEEK_FORWARD = 6;
    private static final int STOP = 7;
    private static final int INTERRUPT = 8;
    private static final int RESUME = 9;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static IntConsumer sink;
    /** Channel, play, pause, previous and next, in the app's language. */
    private static String[] labels;
    private static MediaSession session;
    private static Playback running;
    private static boolean playing;
    private static boolean loading;
    private static boolean resumeAfterInterruption;
    private static boolean starting;
    private static boolean canPrevious;
    private static boolean canNext;
    private static MediaMetadata metadata;

    private AudioFocusRequest focus;
    private boolean interrupted;

    private final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            send(PAUSE);
        }
    };

    /** Sets where the system's commands go. */
    public static void install(IntConsumer commands, String[] texts) {
        MAIN.post(() -> {
            sink = commands;
            labels = texts;
        });
    }

    /** Shows what plays. */
    public static void update(Context app, String title, String artist, String album, boolean isPlaying,
            boolean isLoading, boolean resume, boolean previous, boolean next, long positionMs, long durationMs, float rate) {
        MAIN.post(() -> {
            try {
                show(app, title, artist, album, isPlaying, isLoading, resume, previous, next, positionMs, durationMs, rate);
            } catch (RuntimeException e) {
                starting = false;
                Log.w(TAG, "Could not update playback notification");
                if (running != null) running.end();
            }
        });
    }

    /** Nothing plays: the session, the notification and the service go. */
    public static void clear(Context app) {
        MAIN.post(() -> {
            playing = false;
            loading = false;
            resumeAfterInterruption = false;
            metadata = null;
            if (session != null) {
                session.setActive(false);
                session.release();
                session = null;
            }
            if (running != null) running.end();
            manager(app).cancel(NOTIFICATION);
        });
    }

    private static void show(Context app, String title, String artist, String album, boolean isPlaying,
            boolean isLoading, boolean resume, boolean previous, boolean next, long positionMs, long durationMs, float rate) {
        if (session == null) {
            session = new MediaSession(app, TAG);
            session.setCallback(new Commands(), MAIN);
            session.setSessionActivity(openApp(app));
            session.setActive(true);
        }
        playing = isPlaying;
        loading = isLoading;
        resumeAfterInterruption = resume;
        canPrevious = previous;
        canNext = next;
        metadata = new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, durationMs > 0 ? durationMs : -1)
                .build();
        session.setMetadata(metadata);
        int state = PlaybackState.STATE_PAUSED;
        if (loading) state = PlaybackState.STATE_BUFFERING;
        if (playing) state = PlaybackState.STATE_PLAYING;
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                        | (previous ? PlaybackState.ACTION_SKIP_TO_PREVIOUS : 0)
                        | (next ? PlaybackState.ACTION_SKIP_TO_NEXT : 0)
                        | PlaybackState.ACTION_STOP | PlaybackState.ACTION_REWIND | PlaybackState.ACTION_FAST_FORWARD)
                .setState(state, positionMs, isPlaying ? rate : 0f)
                .build());
        if ((playing || loading) && running == null && !starting) {
            channel(app);
            starting = true;
            app.startForegroundService(new Intent(app, Playback.class));
        } else if (running != null) {
            running.refresh();
        }
    }

    private static void send(int command) {
        if (sink != null) sink.accept(command);
    }

    private static NotificationManager manager(Context context) {
        return (NotificationManager) context.getSystemService(NOTIFICATION_SERVICE);
    }

    private static String label(int index) {
        return labels != null && index < labels.length ? labels[index] : "";
    }

    private static void channel(Context context) {
        NotificationChannel channel =
                new NotificationChannel(CHANNEL, label(0), NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        manager(context).createNotificationChannel(channel);
    }

    private static final class Commands extends MediaSession.Callback {
        @Override
        public void onPlay() {
            send(PLAY);
        }

        @Override
        public void onPause() {
            send(PAUSE);
        }

        @Override
        public void onStop() {
            send(STOP);
        }

        @Override
        public void onSkipToPrevious() {
            send(PREVIOUS);
        }

        @Override
        public void onSkipToNext() {
            send(NEXT);
        }

        @Override
        public void onRewind() {
            send(SEEK_BACKWARD);
        }

        @Override
        public void onFastForward() {
            send(SEEK_FORWARD);
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        running = this;
        IntentFilter filter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(noisy, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            registerReceiver(noisy, filter);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        running = this;
        starting = false;
        try {
            channel(this);
            foreground();
            if (session == null) {
                end();
            } else {
                int command = intent != null ? intent.getIntExtra(EXTRA_COMMAND, -1) : -1;
                if (command >= 0) send(command);
                refresh();
            }
        } catch (RuntimeException e) {
            Log.w(TAG, "Could not start playback foreground service");
            end();
            send(PAUSE);
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent root) {
        send(STOP);
        clear(getApplicationContext());
    }

    @Override
    public void onDestroy() {
        abandonFocus();
        unregisterReceiver(noisy);
        if (running == this) {
            running = null;
            if (playing || loading || resumeAfterInterruption) send(STOP);
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void end() {
        abandonFocus();
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
        running = null;
    }

    private void foreground() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIFICATION, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIFICATION, notification());
        }
    }

    private AudioManager audio() {
        return getSystemService(AudioManager.class);
    }

    private void abandonFocus() {
        if (focus != null) {
            audio().abandonAudioFocusRequest(focus);
            focus = null;
        }
        interrupted = false;
    }

    private boolean requestFocus() {
        if (focus != null) return true;
        AudioFocusRequest request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                        .build())
                .setWillPauseWhenDucked(true)
                .setOnAudioFocusChangeListener(this::focusChanged, MAIN)
                .build();
        if (audio().requestAudioFocus(request) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return false;
        focus = request;
        return true;
    }

    private void focusChanged(int change) {
        if (focus == null || running != this) return;
        if (change == AudioManager.AUDIOFOCUS_LOSS) {
            abandonFocus();
            send(PAUSE);
        } else if (change == AudioManager.AUDIOFOCUS_GAIN) {
            if (interrupted) {
                interrupted = false;
                send(RESUME);
                MAIN.postDelayed(() -> {
                    if (running == this && !playing && !loading && !interrupted) refresh();
                }, 5000);
            }
        } else if ((playing || loading) && !interrupted) {
            interrupted = true;
            send(INTERRUPT);
        }
    }

    private void refresh() {
        if (playing || loading || (interrupted && resumeAfterInterruption)) {
            foreground();
            if ((playing || loading) && !requestFocus()) send(PAUSE);
            return;
        }
        abandonFocus();
        stopForeground(STOP_FOREGROUND_DETACH);
        manager(this).notify(NOTIFICATION, notification());
        stopSelf();
        running = null;
    }

    private static PendingIntent openApp(Context context) {
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (open == null) return null;
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification notification() {
        Notification.MediaStyle style = new Notification.MediaStyle();
        if (session != null) style.setMediaSession(session.getSessionToken());
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setContentIntent(openApp(this))
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setStyle(style)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOnlyAlertOnce(true)
                .setOngoing(playing || loading);
        int count = 0;
        if (canPrevious) {
            builder.addAction(action(android.R.drawable.ic_media_previous, 3, PREVIOUS));
            count++;
        }
        builder.addAction((playing || loading)
                ? action(android.R.drawable.ic_media_pause, 2, PAUSE)
                : action(android.R.drawable.ic_media_play, 1, PLAY));
        count++;
        if (canNext) {
            builder.addAction(action(android.R.drawable.ic_media_next, 4, NEXT));
            count++;
        }
        int[] compact = new int[count];
        for (int i = 0; i < count; i++) compact[i] = i;
        style.setShowActionsInCompactView(compact);
        if (metadata != null) {
            builder.setContentTitle(metadata.getString(MediaMetadata.METADATA_KEY_TITLE))
                    .setContentText(metadata.getString(MediaMetadata.METADATA_KEY_ARTIST));
        }
        return builder.build();
    }

    private Notification.Action action(int icon, int text, int command) {
        Intent intent = new Intent(this, Playback.class).putExtra(EXTRA_COMMAND, command);
        PendingIntent pending = PendingIntent.getForegroundService(this, command + 1, intent,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(
                android.graphics.drawable.Icon.createWithResource(this, icon), label(text), pending).build();
    }
}
