package app.kotoba.client.ui.components

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.drawscope.Stroke
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.core.RubySegment
import kotlin.math.roundToInt

/** Furigana size relative to the base font (Expo `RUBY_SCALE`). */
const val RUBY_SCALE = 0.5f

/** How far a too-long reading may be squeezed horizontally before its column widens. */
private const val MIN_RUBY_SCALE_X = 0.75f

/**
 * One ruby column: the reading centred over the base text. The reading may overhang into the
 * neighbours (Japanese typesetting) instead of widening the column.
 */
@Composable
private fun RubyColumn(base: String, reading: String?, reserve: Boolean, fontSize: TextUnit, color: Color, rubyColor: Color, weight: FontWeight?) {
    val rubySize = (fontSize.value * RUBY_SCALE).coerceAtLeast(8f).sp
    val rubyLine = (rubySize.value * 1.25f).sp
    val baseLine = (fontSize.value * 1.45f).sp
    val rubyLinePx = with(LocalDensity.current) { rubyLine.roundToPx() }
    Layout(
        content = {
            if (reading != null) {
                Text(reading, color = rubyColor, fontSize = rubySize, lineHeight = rubyLine, maxLines = 1, softWrap = false, textAlign = TextAlign.Center)
            }
            Text(base, color = color, fontSize = fontSize, lineHeight = baseLine, fontWeight = weight, softWrap = false, maxLines = 1)
        },
    ) { measurables, _ ->
        val baseM = measurables.last().measure(Constraints())
        val rubyM = if (reading != null) measurables.first().measure(Constraints()) else null
        val top = if (reading != null || reserve) rubyLinePx else 0
        // A reading wider than its base is compressed (down to 75 %); only beyond that does the
        // column widen, so neighbouring readings never overlap.
        val scale = if (rubyM != null && rubyM.width > baseM.width) maxOf(MIN_RUBY_SCALE_X, baseM.width.toFloat() / rubyM.width) else 1f
        val rubyWidth = rubyM?.let { (it.width * scale).roundToInt() } ?: 0
        val width = maxOf(baseM.width, rubyWidth)
        layout(width, top + baseM.height) {
            rubyM?.placeWithLayer(((width - rubyM.width) / 2f).roundToInt(), (top - rubyM.height).coerceAtLeast(0)) { scaleX = scale }
            baseM.place((width - baseM.width) / 2, top)
        }
    }
}

/**
 * Furigana renderer (Expo `Ruby`): segments side by side, readings above kanji runs. With
 * `reserve`, the furigana line is kept even without readings so chunks share a baseline.
 */
@Composable
fun Ruby(
    segments: List<RubySegment>,
    modifier: Modifier = Modifier,
    showFurigana: Boolean = true,
    reserve: Boolean = showFurigana,
    fontSize: TextUnit = 20.sp,
    color: Color = Kotoba.colors.text,
    rubyColor: Color = Kotoba.colors.ruby,
    weight: FontWeight? = null,
) {
    val label = segments.joinToString("") { it.t }
    Row(modifier.clearAndSetSemantics { contentDescription = label }, verticalAlignment = Alignment.Bottom) {
        segments.forEach { seg ->
            RubyColumn(seg.t, if (showFurigana) seg.r?.takeIf { it.isNotEmpty() } else null, reserve, fontSize, color, rubyColor, weight)
        }
    }
}

/** Ruby for a word from lemma + reading (library rows, review cards). */
@Composable
fun RubyWord(text: String, reading: String?, modifier: Modifier = Modifier, showFurigana: Boolean = true, fontSize: TextUnit = 20.sp, weight: FontWeight? = null, reserve: Boolean = showFurigana) {
    val segments = app.kotoba.core.wordRuby(text, reading)
    Ruby(segments, modifier, showFurigana, reserve, fontSize, weight = weight)
}

/** Vertical spacer the height of a furigana line for a base font size. */
@Composable
fun RubySpacer(fontSize: TextUnit = 20.sp) {
    Spacer(Modifier.height(((fontSize.value * RUBY_SCALE).coerceAtLeast(8f) * 1.25f).dp))
}

// =============================================================================================
// Drawing helpers
// =============================================================================================

/** A dashed rounded border. */
fun Modifier.dashedBorder(color: Color, radius: Dp, width: Dp = 1.dp): Modifier = drawBehind {
    val w = width.toPx()
    drawRoundRect(
        color = color,
        style = Stroke(width = w, pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx()))),
        cornerRadius = CornerRadius(radius.toPx()),
        topLeft = Offset(w / 2, w / 2),
        size = size.copy(width = size.width - w, height = size.height - w),
    )
}

/** A bottom border (solid or dashed), like RN `borderBottomWidth`. */
fun Modifier.bottomLine(color: Color, width: Dp, dashed: Boolean = false): Modifier = drawBehind {
    val w = width.toPx()
    val y = size.height - w / 2
    drawLine(
        color = color,
        start = Offset(0f, y),
        end = Offset(size.width, y),
        strokeWidth = w,
        pathEffect = if (dashed) PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx())) else null,
    )
}

/** A hairline on the right edge (split compound parts). */
fun Modifier.rightHairline(color: Color): Modifier = drawBehind {
    val w = 0.5.dp.toPx()
    drawLine(color, Offset(size.width - w / 2, 0f), Offset(size.width - w / 2, size.height), w)
}
