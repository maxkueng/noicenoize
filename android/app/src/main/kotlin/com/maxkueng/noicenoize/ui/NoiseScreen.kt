package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R

/** The preset [NoiseActions.reset] goes back to. */
private const val DEFAULT_PRESET = "Super Deep Red"

/**
 * The whole interface. It only shows [state] and reports to [actions], so it
 * runs without the native library, in previews and tests.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NoiseScreen(state: NoiseState, actions: NoiseActions, measureSpectrum: (FloatArray) -> Unit) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text(stringResource(R.string.app_name))
                        Text(
                            "${state.presetName} · ${state.colorName}",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                },
                actions = {
                    SleepTimer(state, actions)
                    MoreMenu(actions)
                },
            )
        },
        bottomBar = { Transport(state, actions) },
    ) { padding ->
        BoxWithConstraints(Modifier.padding(padding).fillMaxSize()) {
            val spectrum = @Composable { modifier: Modifier ->
                Spectrum(state, measureSpectrum, modifier.padding(horizontal = 16.dp, vertical = 8.dp))
            }
            val controls = @Composable { modifier: Modifier ->
                Column(modifier.verticalScroll(rememberScrollState())) {
                    state.error?.let { NoAudio(it) }
                    Controls(state, actions)
                }
            }
            // The spectrum stays put while the controls scroll: above them
            // on a phone held upright, beside them where there is the width.
            val spectrumHeight = if (maxHeight < 560.dp) 132.dp else 188.dp
            if (maxWidth < 600.dp) {
                Column {
                    spectrum(Modifier.fillMaxWidth().height(spectrumHeight))
                    controls(Modifier.weight(1f))
                }
            } else {
                Row {
                    spectrum(Modifier.weight(1f).fillMaxHeight())
                    controls(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun NoAudio(why: String) {
    Text(
        stringResource(R.string.no_audio, why),
        Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.error,
    )
}

@Composable
private fun MoreMenu(actions: NoiseActions) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) {
            Icon(painterResource(R.drawable.ic_more), stringResource(R.string.more))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.reset, DEFAULT_PRESET)) },
                onClick = {
                    actions.reset()
                    open = false
                },
            )
        }
    }
}
