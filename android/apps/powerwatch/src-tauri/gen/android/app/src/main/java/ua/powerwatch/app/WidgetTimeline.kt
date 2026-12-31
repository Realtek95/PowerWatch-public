package ua.powerwatch.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.text.TextPaint
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.floor
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/** Two Rust-projected half days. Drawing never fetches or changes schedule data. */
internal object WidgetTimeline {
    private data class Period(val top: Float, val height: Float, val state: String, val label: String)

    fun draw(context: Context, canvas: Canvas, bands: JSONArray?, x: Float, top: Float,
             width: Float, height: Float, dark: Boolean, fontScale: Float, currentTime: String, compact: Boolean = false) {
        if (height < 8f || width < 30f) return
        val painter = Renderer(context, canvas, dark, fontScale)
        val columnWidth = (width - 8f) / 2f
        for (column in 0..1) {
            val band = bands?.optJSONObject(column)
            painter.half(band, if (column == 0) "00:00–12:00" else "12:00–24:00",
                x + column * (columnWidth + 8f), top, columnWidth, height, currentTime, compact)
        }
    }

    private class Renderer(val context: Context, val canvas: Canvas, val dark: Boolean, val fontScale: Float) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        private val muted = color("#657382", "#b5c3ca")
        private val line = color("#e4e9ee", "#405057")
        private val surface = color("#ffffff", "#233137")
        private fun color(light: String, dark: String) = Color.parseColor(if (this.dark) dark else light)
        private fun fill(state: String) = when (state) {
            "available" -> color("#b6e8aa", "#69ae60")
            "outage" -> color("#b9c1cb", "#6b7482")
            "switching" -> color("#e7c970", "#b18c3f")
            else -> color("#e1e5e9", "#3e434b")
        }
        private fun ink(state: String) = when (state) {
            "available" -> color("#207c33", "#b6edb4")
            "switching" -> color("#8d6512", "#f5d37b")
            "outage" -> color("#46515f", "#e0e4e9")
            else -> muted
        }
        private fun pill(state: String) = when (state) {
            "available" -> color("#e8f6e4", "#293c2a")
            "outage" -> color("#eef0f3", "#353b44")
            "switching" -> color("#faf0d1", "#494029")
            else -> color("#eff1f3", "#33363d")
        }
        private fun stroke(color: Int, width: Float = .8f) {
            paint.style = Paint.Style.STROKE
            paint.color = color
            paint.strokeWidth = width
        }
        private fun box(x: Float, y: Float, w: Float, h: Float, color: Int, radius: Float) {
            paint.style = Paint.Style.FILL
            paint.color = color
            canvas.drawRoundRect(x, y, x + w, y + h, radius, radius, paint)
        }
        private fun text(value: String, x: Float, baseline: Float, size: Float, color: Int,
                         maxWidth: Float, bold: Boolean = false) {
            if (value.isEmpty() || maxWidth <= 0f) return
            val font = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
                this.color = color
                textSize = size * fontScale
                typeface = if (bold) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            }
            // Preserve every digit; an interval is never replaced by an ellipsis.
            val measured = font.measureText(value)
            if (measured > maxWidth) font.textSize *= maxWidth / measured
            canvas.drawText(value, x, baseline, font)
        }
        fun half(band: JSONObject?, defaultLabel: String, x: Float, top: Float, width: Float, height: Float, currentTime: String, compact: Boolean) {
            val ticksWidth = if (compact) 30f else if (width < 105f) 19f else 23f
            val railX = x + ticksWidth
            val railWidth = if (compact) 5f else if (width < 105f) 6f else 8f
            val labelX = railX + railWidth + if(compact)6f else 7f
            val labelWidth = (x + width - labelX).coerceAtLeast(1f)
            val railTop = top + 18f
            val railHeight = (height - 23f).coerceAtLeast(1f)
            val values = band?.optJSONArray("segments")
            val periods = if (values == null || values.length() == 0)
                listOf(Period(0f, 1f, "unknown", context.getString(R.string.widget_unknown_short)))
            else (0 until values.length()).map { index ->
                val part = values.getJSONObject(index)
                Period(part.optDouble("top").toFloat().coerceIn(0f, 1f),
                    part.optDouble("height").toFloat().coerceIn(0f, 1f),
                    part.optString("state", "unknown"), part.optString("label"))
            }
            val baseSize = if (compact) 10f else if (width < 105f) 7f else 9f
            val pillHeight = baseSize * fontScale * 1.25f + 4f
            val capacity = floor(railHeight / (pillHeight + 1f)).toInt().coerceAtLeast(1)
            val named = periods.indices.filter { periods[it].label.isNotEmpty() }
            // On an unusually dense day keep the full rail. Limited callouts
            // prioritise uncertainty and outages; the half-day header marks more.
            val shown = if (named.size <= capacity) named else named.sortedWith(
                compareByDescending<Int> { when (periods[it].state) {
                    "unknown" -> 4; "switching" -> 3; "outage" -> 2; else -> 1
                } }.thenByDescending { periods[it].height }
            ).take(capacity).sorted()
            val centers = shown.map { index ->
                (railTop + (periods[index].top + periods[index].height / 2f) * railHeight)
                    .coerceIn(railTop + pillHeight / 2f, railTop + max(pillHeight / 2f, railHeight - pillHeight / 2f))
            }.toMutableList()
            for (i in 1 until centers.size) centers[i] = max(centers[i], centers[i - 1] + pillHeight + 1f)
            if (centers.isNotEmpty()) {
                centers[centers.lastIndex] = min(centers.last(), railTop + railHeight - pillHeight / 2f)
                for (i in centers.lastIndex - 1 downTo 0) centers[i] = min(centers[i], centers[i + 1] - pillHeight - 1f)
            }
            box(x, top, width, 12f, line, 4f)
            text(band?.optString("label") ?: defaultLabel, x + 3f, top + 9f, if(compact)8f else 6.5f, muted,
                width - if (shown.size < named.size) 12f else 6f, true)
            if (shown.size < named.size) text("…", x + width - 8f, top + 9f, 7f, muted, 8f)
            for (part in periods) {
                val y = railTop + part.top * railHeight
                stroke(line, .6f)
                canvas.drawLine(railX, y, x + width, y, paint)
            }
            stroke(line, .6f)
            canvas.drawLine(railX, railTop + railHeight, x + width, railTop + railHeight, paint)
            val ticks = band?.optJSONArray("ticks") ?: JSONArray().apply {
                val firstHour = defaultLabel.substringBefore(':').toInt()
                for (hour in 0..12) put(JSONObject().put("position", hour / 12.0)
                    .put("major", hour % 2 == 0)
                    .put("label", if (hour % 2 == 0) String.format(java.util.Locale.ROOT, "%02d:00", firstHour + hour) else ""))
            }
            // Rust projects the marker only into today's applicable half.
            // The age of the schedule has no bearing on the local clock.
            val nowY = if (band?.isNull("nowPosition") == false)
                railTop + railHeight * band.optDouble("nowPosition").toFloat() else null
            val axisSize = if(compact)7.5f else 6f
            for (i in 0 until ticks.length()) {
                val tick = ticks.getJSONObject(i)
                val label = tick.optString("label")
                val major = tick.optBoolean("major", label.isNotEmpty())
                val y = railTop + railHeight * tick.optDouble("position").toFloat()
                stroke(muted, if (major) .75f else .5f)
                canvas.drawLine(railX - if (major) 5f else 3f, y, railX - 1f, y, paint)
                if (major && (nowY == null || abs(y - nowY) > (axisSize+.5f) * fontScale + 2f))
                    text(label.substringBefore(' '), x, y + 2f, axisSize, muted, ticksWidth - 6f)
            }
            for (part in periods) {
                val y = railTop + part.top * railHeight
                val h = max(.5f, part.height * railHeight - 1f)
                box(railX, y + .5f, railWidth, h, fill(part.state), 2f)
                if (part.state == "unknown" || part.state == "switching") {
                    canvas.save()
                    canvas.clipRect(railX, y + .5f, railX + railWidth, y + h)
                    stroke(ink(part.state), .5f)
                    var hatch = y - railWidth
                    while (hatch < y + h) {
                        canvas.drawLine(railX, hatch + railWidth, railX + railWidth, hatch, paint)
                        hatch += 4f
                    }
                    canvas.restore()
                }
            }
            val cursor = color("#27883d", "#b3e7c1")
            for ((slot, index) in shown.withIndex()) {
                val part = periods[index]
                val y = railTop + part.top * railHeight
                val h = part.height * railHeight
                val middle = y + h / 2f
                val center = centers[slot]
                val edge = min(2f, h / 6f)
                val bx = railX + railWidth + 2f
                stroke(ink(part.state), .6f)
                val brace = Path().apply {
                    moveTo(bx, y + edge); rLineTo(1f, 0f)
                    quadTo(bx + 3f, y + edge, bx + 3f, y + edge * 2f)
                    lineTo(bx + 3f, middle - edge)
                    quadTo(bx + 3f, middle, bx + 5f, middle)
                    quadTo(bx + 3f, middle, bx + 3f, middle + edge)
                    lineTo(bx + 3f, y + h - edge * 2f)
                    quadTo(bx + 3f, y + h - edge, bx + 1f, y + h - edge)
                    lineTo(bx, y + h - edge)
                    moveTo(bx + 5f, middle); lineTo(labelX, center)
                }
                canvas.drawPath(brace, paint)
                box(labelX, center - pillHeight / 2f, labelWidth, pillHeight, pill(part.state), pillHeight / 2f)
                if (compact) {
                    val glyphSize = min(12f * fontScale, labelWidth - 4f).coerceAtLeast(3f)
                    glyph(part.state, labelX + (labelWidth - glyphSize) / 2f, center - glyphSize / 2f, glyphSize)
                } else {
                    val glyphSize = 5.5f
                    glyph(part.state, labelX + 2f, center - glyphSize / 2f, glyphSize)
                    text(part.label, labelX + glyphSize + 4f, center + baseSize * fontScale * .34f,
                        baseSize, ink(part.state), labelWidth - glyphSize - 6f, true)
                }
            }
            if (nowY != null) {
                stroke(cursor, 1.1f)
                canvas.drawLine(railX - 2f, nowY, x + width, nowY, paint)
                box(x + width - 2.5f, nowY - 2.5f, 5f, 5f, surface, 2.5f)
                stroke(cursor, 1f)
                canvas.drawCircle(x + width, nowY, 2.5f, paint)
                text(currentTime, x, nowY + 2f, axisSize+.5f, cursor, ticksWidth - 6f, true)
            }
            paint.style = Paint.Style.FILL
        }
        private fun glyph(state: String, x: Float, y: Float, size: Float) {
            val ink = ink(state)
            if (state == "unknown") {
                text("?", x, y + size * .9f, size, ink, size, true)
                return
            }
            if (state == "switching") {
                stroke(ink, .8f)
                val path = Path().apply {
                    moveTo(x, y + size * .3f); lineTo(x + size, y + size * .3f)
                    lineTo(x + size * .7f, y)
                    moveTo(x + size, y + size * .7f); lineTo(x, y + size * .7f)
                    lineTo(x + size * .3f, y + size)
                }
                canvas.drawPath(path, paint)
                return
            }
            context.getDrawable(R.drawable.ic_notification)?.mutate()?.apply {
                setBounds(x.toInt(), y.toInt(), (x + size).toInt(), (y + size).toInt())
                setTint(ink)
                draw(canvas)
            }
            if (state == "outage") {
                stroke(pill(state), 2.2f)
                canvas.drawLine(x, y + size, x + size, y, paint)
                stroke(ink, .8f)
                canvas.drawLine(x, y + size, x + size, y, paint)
            }
        }
    }
}
