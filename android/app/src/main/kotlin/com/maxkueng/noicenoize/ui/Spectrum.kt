package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R
import kotlin.math.ln

/** A scope's screen: dark whatever the theme, so the noise's color shows. */
private val Screen = Color(0xFF0B0B0E)
private val Grid = Color.White.copy(alpha = 0.07f)
private val Label = Color(0xFF8A8A90)

private val FrequencyTicks = listOf(
    20.0 to "20", 50.0 to "50", 100.0 to "100", 200.0 to "200", 500.0 to "500",
    1000.0 to "1k", 2000.0 to "2k", 5000.0 to "5k", 10000.0 to "10k", 20000.0 to "20k",
)

/** Frames between measurements: while sound plays, and while it doesn't. */
private const val BUSY_EVERY = 2
private const val IDLE_EVERY = 20

/** After playback stops the curve takes about this long to settle. */
private const val SETTLE_NANOS = 3_000_000_000L

/**
 * The spectrum of the sound: what is measured (filled), its recent peaks
 * (faint) and what the settings are designed to give (dashed).
 *
 * [measure] fills an array with those three curves; see `Native.spectrum`.
 */
@Composable
fun Spectrum(state: NoiseState, measure: (FloatArray) -> Unit, modifier: Modifier = Modifier) {
    val points = state.scale.points
    val curves = remember(points) { FloatArray(3 * points) { state.scale.dbBottom } }
    // Read when drawing, so a new measurement redraws without recomposing.
    var measured by remember { mutableIntStateOf(0) }

    val playing by rememberUpdatedState(state.playing)
    LaunchedEffect(curves) {
        var frame = 0L
        var lastPlayed = Long.MIN_VALUE / 2
        while (true) {
            val now = withFrameNanos { it }
            if (playing) lastPlayed = now
            val every = if (now - lastPlayed < SETTLE_NANOS) BUSY_EVERY else IDLE_EVERY
            if (frame++ % every == 0L) {
                measure(curves)
                measured++
            }
        }
    }

    val tint = Color(state.tint)
    val text = rememberTextMeasurer()
    val description = stringResource(R.string.spectrum)
    Canvas(
        modifier
            .clip(MaterialTheme.shapes.large)
            .background(Screen)
            .fillMaxSize()
            .semantics { contentDescription = description },
    ) {
        measured
        val labels = TextStyle(color = Label, fontSize = 10.sp)
        val plot = Rect(0f, 8.dp.toPx(), size.width, size.height - 18.dp.toPx())
        grid(plot, state.scale, text, labels)

        fun curve(index: Int) = Path().apply {
            for (i in 0 until points) {
                val x = plot.left + plot.width * i / (points - 1)
                val y = plot.y(curves[index * points + i], state.scale)
                if (i == 0) moveTo(x, y) else lineTo(x, y)
            }
        }

        val now = curve(0)
        val filled = Path().apply {
            addPath(now)
            lineTo(plot.right, plot.bottom)
            lineTo(plot.left, plot.bottom)
            close()
        }
        drawPath(
            filled,
            Brush.verticalGradient(
                listOf(tint.copy(alpha = 0.75f), tint.copy(alpha = 0.12f)),
                plot.top,
                plot.bottom,
            ),
        )
        drawPath(curve(1), Color.White.copy(alpha = 0.28f), style = Stroke(1.dp.toPx()))
        drawPath(now, lerp(tint, Color.White, 0.55f), style = Stroke(1.5.dp.toPx()))
        drawPath(
            curve(2),
            Color.White.copy(alpha = 0.8f),
            style = Stroke(
                1.dp.toPx(),
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 4.dp.toPx())),
            ),
        )
    }
}

private fun Rect.y(db: Float, scale: NoiseState.Scale): Float {
    val t = (scale.dbTop - db) / (scale.dbTop - scale.dbBottom)
    return top + height * t.coerceIn(0f, 1f)
}

private fun Rect.x(hz: Double, scale: NoiseState.Scale): Float =
    left + width * (ln(hz / scale.fMin) / ln(scale.fMax / scale.fMin)).toFloat()

private fun DrawScope.grid(plot: Rect, scale: NoiseState.Scale, text: TextMeasurer, labels: TextStyle) {
    var lastLabelEnd = 0f
    for ((hz, name) in FrequencyTicks) {
        if (hz > scale.fMax) break
        val x = plot.x(hz, scale)
        drawLine(Grid, Offset(x, plot.top), Offset(x, plot.bottom))
        val label = text.measure(name, labels)
        val left = x - label.size.width / 2
        // Skip labels that would run into the previous one or off the edge.
        if (left > lastLabelEnd + 4.dp.toPx() && left + label.size.width < size.width) {
            drawText(label, topLeft = Offset(left, plot.bottom + 2.dp.toPx()))
            lastLabelEnd = left + label.size.width
        }
    }
    var db = scale.dbTop - 20f
    while (db > scale.dbBottom) {
        val y = plot.y(db, scale)
        drawLine(Grid, Offset(plot.left, y), Offset(plot.right, y))
        if (db.toInt() % 40 == 0) {
            val label = text.measure("${db.toInt()} dB", labels)
            drawText(label, topLeft = Offset(plot.left + 6.dp.toPx(), y - label.size.height))
        }
        db -= 20f
    }
}
