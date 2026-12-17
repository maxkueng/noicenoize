package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import java.util.Locale
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.pow
import kotlin.math.roundToLong

/** How a slider's travel maps to its range. */
enum class Curve {
    Linear,

    /** Equal travel for equal ratios, as for frequencies. The range can't include 0. */
    Logarithmic,

    /** Finer towards the low end, for ranges that start at 0. */
    Cubic,
}

/** One numeric setting of the sound and how its slider behaves. */
class Dial(
    /** The setting's name in [NoiseState.numbers]. */
    val key: String,
    val min: Double,
    val max: Double,
    val curve: Curve = Curve.Linear,
    /** Values snap to multiples of this. */
    val step: Double = 0.01,
    val format: (Double) -> String = { decimals(it, 2) },
) {
    /** Where [value] is along the slider, 0 to 1. */
    fun position(value: Double): Float {
        val v = value.coerceIn(min, max)
        return when (curve) {
            Curve.Linear -> (v - min) / (max - min)
            Curve.Logarithmic -> ln(v / min) / ln(max / min)
            Curve.Cubic -> ((v - min) / (max - min)).pow(1.0 / 3.0)
        }.toFloat()
    }

    /** The value at [position] along the slider, snapped. */
    fun value(position: Float): Double {
        val t = position.toDouble().coerceIn(0.0, 1.0)
        val v = when (curve) {
            Curve.Linear -> min + (max - min) * t
            Curve.Logarithmic -> min * exp(ln(max / min) * t)
            Curve.Cubic -> min + (max - min) * t.pow(3)
        }
        return snap(v).coerceIn(min, max)
    }

    private fun snap(v: Double): Double {
        // Frequencies and the like: finer steps where the numbers are small.
        val step = if (curve == Curve.Linear) step else when {
            v < 100 -> step
            v < 1000 -> step * 10
            else -> step * 100
        }
        return (v / step).roundToLong() * step
    }
}

fun decimals(value: Double, count: Int): String = String.format(Locale.ROOT, "%.${count}f", value)

fun hertz(value: Double): String = "${decimals(value, if (value < 100) 1 else 0)} Hz"

fun decibels(value: Double): String = String.format(Locale.ROOT, "%+.1f dB", value)

/** A labeled slider for [dial], with the value at the end of the label's line. */
@Composable
fun DialSlider(
    dial: Dial,
    label: String,
    state: NoiseState,
    actions: NoiseActions,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val value = state.number(dial.key)
    Column(modifier) {
        Row(Modifier.fillMaxWidth().alpha(if (enabled) 1f else 0.38f)) {
            Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
            Text(
                dial.format(value),
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Slider(
            value = dial.position(value),
            onValueChange = { actions.set(dial.key, dial.value(it)) },
            enabled = enabled,
        )
    }
}
