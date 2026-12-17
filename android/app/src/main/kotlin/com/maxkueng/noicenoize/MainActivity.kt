package com.maxkueng.noicenoize

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.maxkueng.noicenoize.ui.NoiseScreen
import com.maxkueng.noicenoize.ui.NoiseTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Shows [Player]'s sound. The sound itself doesn't depend on this activity. */
class MainActivity : ComponentActivity() {

    private val askForNotifications =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) {}
    private var askedForNotifications = false

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            NoiseTheme {
                val state = Player.state
                LaunchedEffect(state.playing) {
                    if (state.playing) askForNotificationsOnce()
                }
                NoiseScreen(state, Player, measureSpectrum = Native::spectrum)
            }
        }
        // The sleep timer and the notification's stop button change the
        // state without the interface doing anything.
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    delay(REFRESH_MS)
                    Player.refresh()
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        Player.interfaceShown()
    }

    override fun onStop() {
        Player.interfaceHidden()
        super.onStop()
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
            askForNotifications.launch(permission)
        }
    }

    private companion object {
        const val REFRESH_MS = 250L
    }
}
