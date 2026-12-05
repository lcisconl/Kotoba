package app.kotoba.client.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.core.ArticleDifficulty
import app.kotoba.core.JlptLevel
import app.kotoba.core.LevelCounts
import kotlin.math.roundToInt

fun LevelCounts.asList(): List<Pair<JlptLevel, Int>> = listOf(
    JlptLevel.N5 to n5, JlptLevel.N4 to n4, JlptLevel.N3 to n3, JlptLevel.N2 to n2, JlptLevel.N1 to n1, JlptLevel.BEYOND to beyond,
)

/** Stacked horizontal bar N5 → N1 → 超纲 (Expo `LevelDistributionBar`). */
@Composable
fun LevelDistributionBar(distribution: LevelCounts, modifier: Modifier = Modifier, legend: Boolean = false) {
    val c = Kotoba.colors
    val parts = distribution.asList().filter { it.second > 0 }
    val total = parts.sumOf { it.second }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)).background(c.surfaceAlt)) {
            parts.forEach { (level, n) -> Box(Modifier.weight(n.toFloat()).fillMaxHeight().background(c.level(level))) }
        }
        if (legend && total > 0) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                parts.forEach { (level, n) ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Box(Modifier.size(8.dp).clip(RoundedCornerShape(2.dp)).background(c.level(level)))
                        Caption("${Zh.levelLabel(level)} ${(n * 100.0 / total).roundToInt()}%", color = c.textSecondary)
                    }
                }
            }
        }
    }
}

/** Coverage meter, suggested level and level distribution of an article (Expo `DifficultySummary`). */
@Composable
fun DifficultySummary(d: ArticleDifficulty, modifier: Modifier = Modifier, compact: Boolean = false) {
    val c = Kotoba.colors
    val overall = d.overallLevel ?: d.suggestedLevel
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(c.surfaceAlt)) {
                    Box(Modifier.fillMaxWidth(d.coverage.toFloat().coerceIn(0f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp)).background(c.success))
                }
                Caption(Zh.Reading.coverageValue(d.coverage), color = c.textSecondary)
            }
            if (overall != null) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (!compact) Caption(Zh.Reading.suggestedLevel)
                    LevelBadge(overall)
                }
            }
            if (!compact) Caption(Zh.Reading.tokenCount(d.tokenCount))
        }
        if (d.suggestedLevel != null || d.grammarSuggestedLevel != null) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Caption(Zh.Grammar.diffWords)
                LevelBadge(d.suggestedLevel, showUnknown = true)
                Caption("· ${Zh.Grammar.diffGrammar}")
                if (d.grammarSuggestedLevel != null) LevelBadge(d.grammarSuggestedLevel) else Caption("—")
                if (!compact && d.grammarCount > 0) Caption(Zh.Grammar.grammarCount(d.grammarCount))
            }
        }
        if (d.tokenCount > 0) LevelDistributionBar(d.distribution, legend = !compact)
    }
}
