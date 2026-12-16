package com.maxkueng.noicenoize

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.google.androidgamesdk.GameActivity

/**
 * Hosts the native app. GameActivity hands the window, input and lifecycle
 * events to the Rust library, which draws the whole interface itself.
 */
class MainActivity : GameActivity() {

    private val handler = Handler(Looper.getMainLooper())
    private var askedForNotifications = false

    /**
     * Starts [PlaybackService] when playback starts. This only has to work
     * while the app is on screen, which is where the play button is; the
     * service notices by itself when playback ends.
     */
    private val watchPlayback = object : Runnable {
        override fun run() {
            if (Native.isPlaying() && !PlaybackService.running) {
                askForNotificationsOnce()
                PlaybackService.start(this@MainActivity)
            }
            handler.postDelayed(this, POLL_MS)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        keepClearOfSystemBars()
    }

    override fun onStart() {
        super.onStart()
        handler.post(watchPlayback)
    }

    override fun onStop() {
        handler.removeCallbacks(watchPlayback)
        super.onStop()
    }

    override fun onDestroy() {
        // The native app, and its sound, end with the activity.
        PlaybackService.stop(this)
        super.onDestroy()
    }

    /**
     * Since Android 13 the playback notification is only shown with this
     * permission. Playback in the background works without it too.
     */
    private fun askForNotificationsOnce() {
        if (askedForNotifications || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        askedForNotifications = true
        val permission = Manifest.permission.POST_NOTIFICATIONS
        if (ContextCompat.checkSelfPermission(this, permission) != PackageManager.PERMISSION_GRANTED) {
            ActivityCompat.requestPermissions(this, arrayOf(permission), 0)
        }
    }

    /**
     * Since Android 15 apps draw behind the status and navigation bars. The
     * native side doesn't know about those, so the drawing surface is inset
     * to stay clear of them, of display cutouts and of the on-screen keyboard.
     */
    private fun keepClearOfSystemBars() {
        val content = findViewById<View>(android.R.id.content)
        ViewCompat.setOnApplyWindowInsetsListener(content) { view, windowInsets ->
            val insets = windowInsets.getInsets(
                WindowInsetsCompat.Type.systemBars() or
                    WindowInsetsCompat.Type.displayCutout() or
                    WindowInsetsCompat.Type.ime()
            )
            view.setPadding(insets.left, insets.top, insets.right, insets.bottom)
            WindowInsetsCompat.CONSUMED
        }
    }

    companion object {
        private const val POLL_MS = 250L

        init {
            // GameActivity needs the library loaded before it is created.
            Native.load()
        }
    }
}
