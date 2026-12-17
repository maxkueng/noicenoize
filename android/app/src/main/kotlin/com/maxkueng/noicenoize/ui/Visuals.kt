package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.NoiseState.Scale.Companion.METERS
import com.maxkueng.noicenoize.NoiseState.Scale.Companion.SPECTRUM_CURVES
import com.maxkueng.noicenoize.VisualsSource
import kotlin.math.ln

/** A scope's screen: dark whatever the theme, so the noise's color shows. */
val Screen = Color(0xFF0B0B0E)
val Grid = Color.White.copy(alpha = 0.07f)
val Label = Color(0xFF8A8A90)
val LabelText = TextStyle(color = Label, fontSize = 10.sp)

/** The bright end of the colors that go with [tint]. */
fun hot(tint: Color): Color = lerp(tint, Color.White, 0.55f)

private val FrequencyTicks = listOf(
    20.0 to "20", 50.0 to "50", 100.0 to "100", 200.0 to "200", 500.0 to "500",
    1000.0 to "1k", 2000.0 to "2k", 5000.0 to "5k", 10000.0 to "10k", 20000.0 to "20k",
)

/** Frames between measurements: while sound plays, and while it doesn't. */
private const val BUSY_EVERY = 2
private const val IDLE_EVERY = 20

/** After playback stops the visuals take about this long to settle. */
private const val SETTLE_NANOS = 3_000_000_000L

/**
 * The latest measurements, shared by the visuals. They read [count] or
 * [rows] while drawing, so new measurements redraw them without recomposing.
 */
class Measurements(val scale: NoiseState.Scale) {
    /** As [VisualsSource.measure] wrote it. */
    val values = FloatArray(scale.visualsLength)

    /** As [VisualsSource.waterfall] wrote it. */
    val waterfall = FloatArray(scale.waterfallLength)

    /** Goes up with each measurement. */
    var count by mutableIntStateOf(0)
        private set

    /** Changes when [waterfall] does. */
    var rows by mutableIntStateOf(-1)
        private set

    private val meters = SPECTRUM_CURVES * scale.points

    /** Where the stereo cloud starts in [values]. */
    val cloud = meters + METERS

    val levelLeft get() = values[meters]
    val levelRight get() = values[meters + 1]
    val correlation get() = values[meters + 2]

    init {
        values.fill(scale.dbBottom, 0, meters)
    }

    fun take(source: VisualsSource) {
        source.measure(values)
        val newRows = values[meters + 3].toInt()
        if (newRows != rows) {
            source.waterfall(waterfall)
            rows = newRows
        }
        count++
    }
}

/**
 * The visuals, one at a time, swiped between: the spectrum, its recent
 * history, and the stereo field.
 */
@Composable
fun Visuals(state: NoiseState, source: VisualsSource, modifier: Modifier = Modifier) {
    val measurements = remember(state.scale) { Measurements(state.scale) }
    val playing by rememberUpdatedState(state.playing)
    LaunchedEffect(measurements, source) {
        var frame = 0L
        var lastPlayed = Long.MIN_VALUE / 2
        while (true) {
            val now = withFrameNanos { it }
            if (playing) lastPlayed = now
            val every = if (now - lastPlayed < SETTLE_NANOS) BUSY_EVERY else IDLE_EVERY
            if (frame++ % every == 0L) measurements.take(source)
        }
    }

    val tint = Color(state.tint)
    val pages = rememberPagerState { 3 }
    Column(modifier) {
        HorizontalPager(
            pages,
            Modifier
                .weight(1f)
                .clip(MaterialTheme.shapes.large)
                .background(Screen),
        ) { page ->
            when (page) {
                0 -> Spectrum(measurements, tint)
                1 -> Waterfall(measurements, tint)
                else -> StereoField(measurements, tint)
            }
        }
        Row(
            Modifier.fillMaxWidth().height(16.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            repeat(pages.pageCount) { page ->
                val color = MaterialTheme.colorScheme.onSurfaceVariant
                Box(
                    Modifier
                        .size(6.dp)
                        .background(if (page == pages.currentPage) color else color.copy(alpha = 0.3f), CircleShape),
                )
            }
        }
    }
}

/** Where the spectrum and the waterfall plot, leaving room for the frequency labels. */
fun DrawScope.frequencyPlot() = Rect(0f, 8.dp.toPx(), size.width, size.height - 18.dp.toPx())

/** Where [hz] is across a plot. */
fun Rect.x(hz: Double, scale: NoiseState.Scale): Float =
    left + width * (ln(hz / scale.fMin) / ln(scale.fMax / scale.fMin)).toFloat()

/** Vertical lines at round frequencies, named under [plot]. */
fun DrawScope.frequencyGrid(plot: Rect, scale: NoiseState.Scale, text: TextMeasurer) {
    var lastLabelEnd = 0f
    for ((hz, name) in FrequencyTicks) {
        if (hz > scale.fMax) break
        val x = plot.x(hz, scale)
        drawLine(Grid, Offset(x, plot.top), Offset(x, plot.bottom))
        val label = text.measure(name, LabelText)
        val left = x - label.size.width / 2
        // Skip labels that would run into the previous one or off the edge.
        if (left > lastLabelEnd + 4.dp.toPx() && left + label.size.width < size.width) {
            drawText(label, topLeft = Offset(left, plot.bottom + 2.dp.toPx()))
            lastLabelEnd = left + label.size.width
        }
    }
}
