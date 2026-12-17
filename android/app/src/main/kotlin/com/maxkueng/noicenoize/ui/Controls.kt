package com.maxkueng.noicenoize.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R
import java.util.Locale

/** Everything that shapes the sound, in sections that fold away. */
@Composable
fun Controls(state: NoiseState, actions: NoiseActions, modifier: Modifier = Modifier) {
    Column(modifier) {
        Section(stringResource(R.string.presets)) { Presets(state, actions) }
        Section(stringResource(R.string.color)) { ColorControls(state, actions) }
        Section(stringResource(R.string.filters)) { FilterControls(state, actions) }
        Section(stringResource(R.string.eq), open = false) { EqControls(state, actions) }
        Section(stringResource(R.string.motion), open = false, last = true) {
            MotionControls(state, actions)
        }
    }
}

@Composable
private fun Section(
    title: String,
    open: Boolean = true,
    last: Boolean = false,
    content: @Composable () -> Unit,
) {
    var isOpen by rememberSaveable(title) { mutableStateOf(open) }
    val turn by animateFloatAsState(if (isOpen) 180f else 0f, label = "chevron")
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button) { isOpen = !isOpen }
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            title,
            Modifier.weight(1f),
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.primary,
        )
        Icon(
            painterResource(R.drawable.ic_expand),
            contentDescription = null,
            Modifier.rotate(turn),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    AnimatedVisibility(isOpen) {
        Column(
            Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            content()
        }
    }
    if (!last) HorizontalDivider()
}

@Composable
private fun ColorControls(state: NoiseState, actions: NoiseActions) {
    DialSlider(Dials.color, stringResource(R.string.slope, state.colorName), state, actions)
    Text(
        stringResource(
            R.string.slope_per_octave,
            String.format(Locale.ROOT, "%+.1f", -3.0103 * state.number(Dials.color.key)),
        ),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    DialSlider(Dials.colorFloor, stringResource(R.string.slope_floor), state, actions)
}

@Composable
private fun FilterControls(state: NoiseState, actions: NoiseActions) {
    Filter(stringResource(R.string.high_pass), "hp_on", "hp_order", Dials.highPass, state, actions)
    Filter(stringResource(R.string.low_pass), "lp_on", "lp_order", Dials.lowPass, state, actions)
}

/** A high-pass or low-pass filter: on/off, how steep, and where it cuts. */
@Composable
private fun Filter(
    name: String,
    onKey: String,
    orderKey: String,
    cutoff: Dial,
    state: NoiseState,
    actions: NoiseActions,
) {
    val on = state.switch(onKey)
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Switch) { actions.set(onKey, !on) }
            .heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Switch(checked = on, onCheckedChange = null)
    }
    // Butterworth orders. Each order adds 6 dB per octave.
    val orders = listOf(1, 2, 4, 8)
    val order = state.number(orderKey).toInt()
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
        orders.forEachIndexed { i, choice ->
            SegmentedButton(
                selected = order == choice,
                onClick = { actions.set(orderKey, choice) },
                shape = SegmentedButtonDefaults.itemShape(i, orders.size),
                enabled = on,
                icon = {},
            ) {
                Text(stringResource(R.string.steepness, choice * 6), maxLines = 1)
            }
        }
    }
    DialSlider(cutoff, stringResource(R.string.cutoff), state, actions, enabled = on)
}

@Composable
private fun EqControls(state: NoiseState, actions: NoiseActions) {
    DialSlider(Dials.lowShelf, stringResource(R.string.low_shelf), state, actions)
    DialSlider(Dials.lowShelfHz, stringResource(R.string.low_freq), state, actions)
    DialSlider(Dials.mid, stringResource(R.string.mid_peak), state, actions)
    DialSlider(Dials.midHz, stringResource(R.string.mid_freq), state, actions)
    DialSlider(Dials.midQ, stringResource(R.string.mid_q), state, actions)
    DialSlider(Dials.highShelf, stringResource(R.string.high_shelf), state, actions)
    DialSlider(Dials.highShelfHz, stringResource(R.string.high_freq), state, actions)
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
        TextButton(onClick = {
            for (gain in listOf(Dials.lowShelf, Dials.mid, Dials.highShelf)) actions.set(gain.key, 0.0)
        }) {
            Text(stringResource(R.string.flatten))
        }
    }
}

@Composable
private fun MotionControls(state: NoiseState, actions: NoiseActions) {
    val lowPass = state.switch("lp_on")
    DialSlider(Dials.width, stringResource(R.string.stereo_width), state, actions)
    DialSlider(Dials.wavesDepth, stringResource(R.string.waves_depth), state, actions)
    DialSlider(
        Dials.wavePeriod, stringResource(R.string.wave_period), state, actions,
        enabled = state.number(Dials.wavesDepth.key) > 0,
    )
    // Drift wanders the low-pass cutoff, so there is none without it.
    DialSlider(Dials.drift, stringResource(R.string.cutoff_drift), state, actions, enabled = lowPass)
    DialSlider(
        Dials.driftSpeed, stringResource(R.string.drift_speed), state, actions,
        enabled = lowPass && state.number(Dials.drift.key) > 0,
    )
    DialSlider(Dials.crackle, stringResource(R.string.crackle), state, actions)
    DialSlider(
        Dials.crackleLevel, stringResource(R.string.crackle_level), state, actions,
        enabled = state.number(Dials.crackle.key) > 0,
    )
}

/** The sound's numeric settings. The ranges are those of the desktop app. */
object Dials {
    val volume = Dial("volume_db", -40.0, 12.0, step = 0.5, format = ::decibels)

    val color = Dial("color", -2.0, 4.0, step = 0.05)
    val colorFloor = frequency("color_floor_hz", 1.0, 200.0)

    val highPass = frequency("hp_hz", 10.0, 2000.0)
    val lowPass = frequency("lp_hz", 30.0, 20000.0)

    val lowShelf = gain("low_shelf_db")
    val lowShelfHz = frequency("low_shelf_hz", 20.0, 1000.0)
    val mid = gain("mid_db")
    val midHz = frequency("mid_hz", 30.0, 12000.0)
    val midQ = Dial("mid_q", 0.2, 10.0, Curve.Logarithmic)
    val highShelf = gain("high_shelf_db")
    val highShelfHz = frequency("high_shelf_hz", 1000.0, 18000.0)

    val width = Dial("width", 0.0, 1.0)
    val wavesDepth = Dial("waves_depth", 0.0, 1.0)
    val wavePeriod = Dial("waves_period_s", 2.0, 40.0, step = 0.5) { "${decimals(it, 1)} s" }
    val drift = Dial("drift_octaves", 0.0, 2.0) { "${decimals(it, 2)} oct" }
    val driftSpeed = Dial("drift_rate_hz", 0.01, 2.0, Curve.Logarithmic) { "${decimals(it, 2)} Hz" }
    val crackle = Dial("crackle_density", 0.0, 3000.0, Curve.Cubic, step = 1.0) { "${decimals(it, 0)} /s" }
    val crackleLevel = Dial("crackle_level", 0.0, 1.0)

    private fun frequency(key: String, min: Double, max: Double) =
        Dial(key, min, max, Curve.Logarithmic, step = 0.1, format = ::hertz)

    private fun gain(key: String) = Dial(key, -18.0, 18.0, step = 0.5, format = ::decibels)
}
