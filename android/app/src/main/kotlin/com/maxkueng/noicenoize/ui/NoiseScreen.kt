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
import androidx.compose.material3.Checkbox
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
import com.maxkueng.noicenoize.VisualsSource

/** The preset [NoiseActions.reset] goes back to. */
private const val DEFAULT_PRESET = "Super Deep Red"

/**
 * The whole interface. It only shows [state] and reports to [actions], so it
 * runs without the native library, in previews and tests.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NoiseScreen(state: NoiseState, actions: NoiseActions, visuals: VisualsSource) {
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
                    MoreMenu(state, actions)
                },
            )
        },
        bottomBar = { Transport(state, actions) },
    ) { padding ->
        BoxWithConstraints(Modifier.padding(padding).fillMaxSize()) {
            val visualsPane = @Composable { modifier: Modifier ->
                Visuals(state, visuals, modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp))
            }
            val controls = @Composable { modifier: Modifier ->
                Column(modifier.verticalScroll(rememberScrollState())) {
                    state.error?.let { NoAudio(it) }
                    Controls(state, actions)
                }
            }
            // The visuals stay put while the controls scroll: above them
            // on a phone held upright, beside them where there is the width.
            val visualsHeight = if (maxHeight < 560.dp) 156.dp else 212.dp
            if (maxWidth < 600.dp) {
                Column {
                    visualsPane(Modifier.fillMaxWidth().height(visualsHeight))
                    controls(Modifier.weight(1f))
                }
            } else {
                Row {
                    visualsPane(Modifier.weight(1f).fillMaxHeight())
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
private fun MoreMenu(state: NoiseState, actions: NoiseActions) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) {
            Icon(painterResource(R.drawable.ic_more), stringResource(R.string.more))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.quieten_others)) },
                onClick = { actions.quietenOthers(!state.quietenOthers) },
                trailingIcon = { Checkbox(checked = state.quietenOthers, onCheckedChange = null) },
            )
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
