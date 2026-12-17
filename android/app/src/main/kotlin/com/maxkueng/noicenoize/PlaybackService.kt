package com.maxkueng.noicenoize

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * Runs while sound plays. The sound itself is [Player]'s; this service is
 * what tells Android the app is busy, so it isn't frozen in the background,
 * and it keeps the processor awake when the screen is off. Its notification
 * has the stop button.
 *
 * The app doesn't ask for audio focus here. That is deliberate: Android
 * mixes the noise with whatever else is playing, and neither side pauses the
 * other. The one exception is the user's to turn on: see [Ducking].
 */
class PlaybackService : Service() {

    private val handler = Handler(Looper.getMainLooper())
    private var wakeLock: PowerManager.WakeLock? = null

    /**
     * Keeps the native side ticking while the interface may be closed, and
     * ends the service once playback has ended, e.g. by the sleep timer.
     */
    private val watchPlayback = object : Runnable {
        override fun run() {
            Player.refresh()
            if (Player.state.playing) {
                handler.postDelayed(this, POLL_MS)
            } else {
                stopSelf()
            }
        }
    }

    /** Headphones were unplugged: don't carry on through the speaker. */
    private val becomingNoisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            Player.play(false)
            stopSelf()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = true
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "noicenoize:playback")
            .apply { acquire() }
        ContextCompat.registerReceiver(
            this,
            becomingNoisy,
            IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            Player.play(false)
            stopSelf()
            return START_NOT_STICKY
        }
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        } else {
            0
        }
        ServiceCompat.startForeground(this, NOTIFICATION_ID, notification(), type)
        handler.removeCallbacks(watchPlayback)
        handler.postDelayed(watchPlayback, POLL_MS)
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        handler.removeCallbacks(watchPlayback)
        unregisterReceiver(becomingNoisy)
        wakeLock?.release()
        running = false
        Player.closeIfIdle()
        super.onDestroy()
    }

    private fun notification(): Notification {
        NotificationManagerCompat.from(this).createNotificationChannel(
            NotificationChannelCompat.Builder(CHANNEL, NotificationManagerCompat.IMPORTANCE_LOW)
                .setName(getString(R.string.playback_channel))
                .build()
        )
        val immutable = PendingIntent.FLAG_IMMUTABLE
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), immutable
        )
        val stop = PendingIntent.getService(
            this, 0, Intent(this, PlaybackService::class.java).setAction(ACTION_STOP), immutable
        )
        return NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.playback_title))
            .setContentText(Player.state.presetName)
            .setContentIntent(open)
            .addAction(0, getString(R.string.stop), stop)
            .setOngoing(true)
            .setSilent(true)
            .setCategory(NotificationCompat.CATEGORY_TRANSPORT)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .build()
    }

    companion object {
        private const val ACTION_STOP = "com.maxkueng.noicenoize.STOP"
        private const val CHANNEL = "playback"
        private const val NOTIFICATION_ID = 1
        private const val POLL_MS = 1000L

        /** The service exists. Only touched on the main thread. */
        private var running = false

        /** Does nothing if the service already runs. */
        fun start(context: Context) {
            if (running) return
            ContextCompat.startForegroundService(
                context, Intent(context, PlaybackService::class.java)
            )
        }
    }
}
