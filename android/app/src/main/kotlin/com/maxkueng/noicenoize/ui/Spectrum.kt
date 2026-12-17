package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R

/**
 * The spectrum of the sound: what is measured (filled), its recent peaks
 * (faint) and what the settings are designed to give (dashed).
 */
@Composable
fun Spectrum(measurements: Measurements, tint: Color, modifier: Modifier = Modifier) {
    val scale = measurements.scale
    val points = scale.points
    val text = rememberTextMeasurer()
    val description = stringResource(R.string.spectrum)
    Canvas(modifier.fillMaxSize().semantics { contentDescription = description }) {
        measurements.count
        val plot = frequencyPlot()
        frequencyGrid(plot, scale, text)
        var db = scale.dbTop - 20f
        while (db > scale.dbBottom) {
            val y = plot.y(db, scale)
            drawLine(Grid, Offset(plot.left, y), Offset(plot.right, y))
            if (db.toInt() % 40 == 0) {
                val label = text.measure("${db.toInt()} dB", LabelText)
                drawText(label, topLeft = Offset(plot.left + 6.dp.toPx(), y - label.size.height))
            }
            db -= 20f
        }

        fun curve(index: Int) = Path().apply {
            for (i in 0 until points) {
                val x = plot.left + plot.width * i / (points - 1)
                val y = plot.y(measurements.values[index * points + i], scale)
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
        drawPath(now, hot(tint), style = Stroke(1.5.dp.toPx()))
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
