package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R
import java.util.Locale

/** The bar along the bottom: play or stop, and the volume. */
@Composable
fun Transport(state: NoiseState, actions: NoiseActions, modifier: Modifier = Modifier) {
    Surface(modifier, color = MaterialTheme.colorScheme.surfaceContainer) {
        Row(
            Modifier
                .windowInsetsPadding(
                    WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom),
                )
                .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FloatingActionButton(
                onClick = { actions.play(!state.playing) },
                elevation = FloatingActionButtonDefaults.bottomAppBarFabElevation(),
            ) {
                if (state.playing) {
                    Icon(painterResource(R.drawable.ic_stop), stringResource(R.string.stop))
                } else {
                    Icon(painterResource(R.drawable.ic_play), stringResource(R.string.play))
                }
            }
            Icon(
                painterResource(R.drawable.ic_volume),
                stringResource(R.string.volume),
                Modifier.padding(start = 20.dp, end = 8.dp),
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            val volume = Dials.volume
            Slider(
                value = volume.position(state.number(volume.key)),
                onValueChange = { actions.set(volume.key, volume.value(it)) },
                Modifier.weight(1f),
            )
            Text(
                volume.format(state.number(volume.key)),
                Modifier.widthIn(min = 72.dp),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.End,
            )
        }
    }
}

/** Minutes the sleep timer offers. */
private val SleepChoices = listOf(15L, 30L, 60L, 120L, 240L, 480L, 600L)

/** The sleep timer: its button for the top bar, showing the time left, and its menu. */
@Composable
fun SleepTimer(state: NoiseState, actions: NoiseActions) {
    var open by remember { mutableStateOf(false) }
    val remaining = state.sleepRemainingMs
    Box {
        if (remaining == null) {
            IconButton(onClick = { open = true }) {
                Icon(painterResource(R.drawable.ic_sleep), stringResource(R.string.sleep_timer))
            }
        } else {
            TextButton(onClick = { open = true }) {
                Icon(painterResource(R.drawable.ic_sleep), stringResource(R.string.sleep_timer))
                Text(clock(remaining), Modifier.padding(start = 8.dp))
            }
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.sleep_off)) },
                onClick = {
                    actions.sleep(null)
                    open = false
                },
                enabled = remaining != null,
            )
            for (minutes in SleepChoices) {
                DropdownMenuItem(
                    text = {
                        Text(
                            if (minutes < 60) {
                                stringResource(R.string.sleep_minutes, minutes)
                            } else {
                                stringResource(R.string.sleep_hours, minutes / 60)
                            },
                        )
                    },
                    onClick = {
                        actions.sleep(minutes)
                        open = false
                    },
                )
            }
        }
    }
}

/** `1:05:09`, or `5:09` under an hour. */
private fun clock(ms: Long): String {
    val seconds = (ms + 999) / 1000
    val (h, m, s) = Triple(seconds / 3600, seconds / 60 % 60, seconds % 60)
    return if (h > 0) {
        String.format(Locale.ROOT, "%d:%02d:%02d", h, m, s)
    } else {
        String.format(Locale.ROOT, "%d:%02d", m, s)
    }
}
