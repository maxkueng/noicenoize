package com.maxkueng.noicenoize

import android.os.Bundle
import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.google.androidgamesdk.GameActivity

/**
 * Hosts the native app. GameActivity hands the window, input and lifecycle
 * events to the Rust library, which draws the whole interface itself.
 */
class MainActivity : GameActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        keepClearOfSystemBars()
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
        init {
            System.loadLibrary("noicenoize_android")
        }
    }
}
