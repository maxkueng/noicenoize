package com.maxkueng.noicenoize

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager

/**
 * Asks Android to turn other apps down while the noise plays, the way it
 * does for a navigation voice. Off unless the user wants it: by default the
 * app leaves audio focus alone and just mixes in.
 *
 * How much quieter the others get is Android's choice, and an app may pause
 * instead. An app that starts playing afterwards takes the focus back, and
 * with it its full volume; the noise carries on either way.
 */
class Ducking(context: Context) {

    private val audio = context.getSystemService(AudioManager::class.java)

    private val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build(),
        )
        // Whoever takes the focus from us: the noise doesn't stop for it.
        .setOnAudioFocusChangeListener { change ->
            if (change != AudioManager.AUDIOFOCUS_GAIN) held = false
        }
        .build()

    /** We have asked for the focus and not lost or returned it since. */
    private var held = false

    /** Call when playback or the user's choice changes. */
    fun update(wanted: Boolean) {
        if (wanted == held) return
        if (wanted) {
            held = audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        } else {
            audio.abandonAudioFocusRequest(request)
            held = false
        }
    }

    /** Asks again, after another app took the focus. */
    fun renew(wanted: Boolean) {
        held = false
        update(wanted)
    }
}
