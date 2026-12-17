package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.R
import java.util.Locale
import kotlin.math.log10
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt

private val Guide = Color.White.copy(alpha = 0.09f)
private val Trough = Color(0xFF18181B)

/** The meters show levels from this up to 0 dB. */
private const val METER_FLOOR_DB = -60f

/**
 * The stereo field: a cloud of where the sound sits between the ears
 * (straight up is mono, the diagonals are the left and right ear alone),
 * with the level of each ear and the correlation between them.
 */
@Composable
fun StereoField(measurements: Measurements, tint: Color, modifier: Modifier = Modifier) {
    val scale = measurements.scale
    val picture = remember(scale) { Picture(scale.cloud, scale.cloud) }
    val text = rememberTextMeasurer()
    val description = stringResource(R.string.stereo_field)
    val mono = stringResource(R.string.stereo_mono)
    val wide = stringResource(R.string.stereo_wide)
    val hot = hot(tint)
    Canvas(modifier.fillMaxSize().semantics { contentDescription = description }) {
        picture.show(measurements.count to tint) {
            for (i in it.indices) {
                val brightness = measurements.values[measurements.cloud + i]
                it[i] = lerp(tint, hot, brightness * brightness)
                    .copy(alpha = min(brightness * 0.9f, 1f))
                    .toArgb()
            }
        }
        // The cloud beside the meters where the panel is wide, above them otherwise.
        val pad = 12.dp.toPx()
        val sideBySide = size.width > size.height * 1.4f
        val cloud: Rect
        val meters: Rect
        if (sideBySide) {
            cloud = Rect(0f, 0f, size.height, size.height)
            meters = Rect(size.height + pad, 0f, size.width - pad, size.height)
        } else {
            val metersHeight = 84.dp.toPx()
            cloud = Rect(0f, 0f, size.width, size.height - metersHeight)
            meters = Rect(pad, cloud.bottom, size.width - pad, size.height)
        }

        val center = cloud.center
        val radius = (min(cloud.width, cloud.height) / 2 - 20.dp.toPx()).coerceAtLeast(10.dp.toPx())
        val level = ((measurements.levelLeft + measurements.levelRight) * 3f).coerceAtMost(1f)
        drawCircle(
            Brush.radialGradient(
                listOf(tint.copy(alpha = 0.10f + 0.25f * level), Color.Transparent),
                center,
                radius * 1.15f,
            ),
            radius * 1.15f,
            center,
        )
        guides(center, radius, mono, text)
        val half = (radius * scale.cloudSpan).roundToInt()
        drawImage(
            picture.image,
            dstOffset = IntOffset(center.x.roundToInt() - half, center.y.roundToInt() - half),
            dstSize = IntSize(2 * half, 2 * half),
            filterQuality = FilterQuality.Low,
        )

        val row = 18.dp.toPx()
        var y = meters.center.y - 2 * row
        for ((name, rms) in listOf("L" to measurements.levelLeft, "R" to measurements.levelRight)) {
            val db = 20f * log10(rms.coerceAtLeast(1e-6f))
            val fill = (1f - db / METER_FLOOR_DB).coerceIn(0f, 1f)
            val value = if (db <= METER_FLOOR_DB + 1f) "−∞" else String.format(Locale.ROOT, "%.1f", db)
            val bar = meter(meters, y, name, value, text)
            drawRoundRect(
                Brush.horizontalGradient(
                    listOf(tint.copy(alpha = 0.35f), lerp(tint, hot, 0.6f * fill)),
                    bar.left,
                    bar.left + bar.width * fill,
                ),
                bar.topLeft,
                Size(bar.width * fill, bar.height),
                CornerRadius(bar.height / 2),
            )
            y += row
        }

        y += row / 2
        val correlation = measurements.correlation.coerceIn(-1f, 1f)
        val bar = meter(meters, y, "φ", String.format(Locale.ROOT, "%+.2f", correlation), text)
        val tick = 2.dp.toPx()
        drawLine(Label, Offset(bar.center.x, bar.top - tick), Offset(bar.center.x, bar.bottom + tick))
        drawCircle(lerp(tint, hot, 0.7f), 5.dp.toPx(), Offset(bar.center.x + bar.width / 2 * correlation, bar.center.y))
        for ((label, at) in listOf("−1" to 0f, wide to 0.5f, mono to 1f)) {
            val measured = text.measure(label, LabelText)
            val x = bar.left + (bar.width - measured.size.width) * at
            drawText(measured, topLeft = Offset(x, bar.bottom + 4.dp.toPx()))
        }
    }
}

/** The circle full scale stays in, the axes of each ear alone, and their names. */
private fun DrawScope.guides(center: Offset, radius: Float, mono: String, text: TextMeasurer) {
    val line = Stroke(1.dp.toPx())
    drawCircle(Guide, radius, center, style = line)
    drawCircle(Guide, radius / 2, center, style = line)
    val d = radius / sqrt(2f)
    drawLine(Guide, center + Offset(-d, -d), center + Offset(d, d))
    drawLine(Guide, center + Offset(d, -d), center + Offset(-d, d))
    drawLine(Guide, center + Offset(0f, -radius), center + Offset(0f, radius))

    val gap = 3.dp.toPx()
    val left = text.measure("L", LabelText)
    drawText(left, topLeft = center + Offset(-d - gap - left.size.width, -d - gap - left.size.height))
    val right = text.measure("R", LabelText)
    drawText(right, topLeft = center + Offset(d + gap, -d - gap - right.size.height))
    val top = text.measure(mono, LabelText)
    drawText(top, topLeft = center + Offset(-top.size.width / 2f, -radius - gap - top.size.height))
}

/**
 * Draws an empty meter in [area] at height [y], with its [name] before it
 * and its [value] after it. Returns where its bar is.
 */
private fun DrawScope.meter(area: Rect, y: Float, name: String, value: String, text: TextMeasurer): Rect {
    val height = 8.dp.toPx()
    val bar = Rect(area.left + 18.dp.toPx(), y, area.right - 40.dp.toPx(), y + height)
    drawRoundRect(Trough, bar.topLeft, bar.size, CornerRadius(height / 2))
    val nameText = text.measure(name, LabelText)
    drawText(nameText, topLeft = Offset(area.left, bar.center.y - nameText.size.height / 2f))
    val valueText = text.measure(value, LabelText)
    drawText(
        valueText,
        topLeft = Offset(area.right - valueText.size.width, bar.center.y - valueText.size.height / 2f),
    )
    return bar
}
