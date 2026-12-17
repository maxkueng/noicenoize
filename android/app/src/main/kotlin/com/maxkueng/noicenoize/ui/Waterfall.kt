package com.maxkueng.noicenoize.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.R
import kotlin.math.pow
import kotlin.math.roundToInt

/** How fast the colors brighten with level. Above 1 keeps quiet parts darker. */
private const val GAMMA = 1.3f

/** The spectrum over the last half minute, newest on top, as a heat map. */
@Composable
fun Waterfall(measurements: Measurements, tint: Color, modifier: Modifier = Modifier) {
    val scale = measurements.scale
    val picture = remember(scale) { Picture(scale.points, scale.rows) }
    val palette = remember(tint) { heatPalette(tint) }
    val text = rememberTextMeasurer()
    val seconds = (scale.rows * scale.rowSecs).roundToInt()
    val description = stringResource(R.string.waterfall, seconds)
    val times = listOf(
        stringResource(R.string.waterfall_now),
        stringResource(R.string.waterfall_ago, seconds / 2),
        stringResource(R.string.waterfall_ago, seconds),
    )
    Canvas(modifier.fillMaxSize().semantics { contentDescription = description }) {
        picture.show(measurements.rows to palette) {
            for (i in it.indices) it[i] = palette[(measurements.waterfall[i] * 255f).toInt().coerceIn(0, 255)]
        }
        val plot = frequencyPlot()
        drawImage(
            picture.image,
            dstOffset = IntOffset(plot.left.roundToInt(), plot.top.roundToInt()),
            dstSize = IntSize(plot.width.roundToInt(), plot.height.roundToInt()),
            filterQuality = FilterQuality.Low,
        )
        frequencyGrid(plot, scale, text)

        // Over the picture, so with a shadow to stay readable on the bright parts.
        val style = LabelText.copy(color = Color.White.copy(alpha = 0.75f), shadow = Shadow(Color.Black, blurRadius = 6f))
        times.forEachIndexed { i, time ->
            val label = text.measure(time, style)
            val y = plot.top + (plot.height - label.size.height) * i / (times.size - 1)
            drawText(label, topLeft = Offset(plot.left + 6.dp.toPx(), y))
        }
    }
}

/** Black → dim tint → tint → highlight → near white, in 256 steps, as ARGB. */
private fun heatPalette(tint: Color): IntArray {
    val black = Color(0xFF050509)
    val dim = lerp(black, tint, 0.3f)
    val hot = hot(tint)
    return IntArray(256) { i ->
        val v = (i / 255f).pow(GAMMA)
        when {
            v < 0.35f -> lerp(black, dim, v / 0.35f)
            v < 0.7f -> lerp(dim, tint, (v - 0.35f) / 0.35f)
            v < 0.9f -> lerp(tint, hot, (v - 0.7f) / 0.2f)
            else -> lerp(hot, lerp(hot, Color.White, 0.7f), (v - 0.9f) / 0.1f)
        }.toArgb()
    }
}

/** A small image that is painted pixel by pixel, and only when it has to be. */
class Picture(private val width: Int, private val height: Int) {
    private val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    private val pixels = IntArray(width * height)
    private var shown: Any? = null

    val image = bitmap.asImageBitmap()

    /** Has [paint] fill in the pixels, as ARGB, unless [what] is already showing. */
    fun show(what: Any, paint: (IntArray) -> Unit) {
        if (what == shown) return
        paint(pixels)
        bitmap.setPixels(pixels, 0, width, 0, 0, width, height)
        shown = what
    }
}
