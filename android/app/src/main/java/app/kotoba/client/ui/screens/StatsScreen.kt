package app.kotoba.client.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Notice
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.DailyStat
import app.kotoba.core.StatsView
import kotlin.math.max
import kotlin.math.roundToInt

/** Review statistics: retention, totals, daily reviews (remembered / again) and new cards. */
@Composable
fun StatsScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    var days by rememberSaveable { mutableStateOf(30) }
    val stats = rememberAsync(days) { app.core.stats(days.toUInt()) }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.stats) }) { padding ->
        Column(Modifier.padding(padding).fillMaxSize().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Segmented(listOf(7 to Zh.Stats.range(7), 30 to Zh.Stats.range(30), 90 to Zh.Stats.range(90)), days, { days = it }, Modifier.fillMaxWidth())
            val data = stats.data
            when {
                data == null && stats.error != null -> ErrorView(stats.error!!, { stats.reload() })
                data == null -> Box(Modifier.fillMaxWidth().height(300.dp)) { LoadingView() }
                else -> {
                    if (data.offline) Notice(Zh.Stats.offline)
                    StatsBody(data, days)
                }
            }
        }
    }
}

@Composable
private fun StatsBody(v: StatsView, days: Int) {
    val c = Kotoba.colors
    val s = v.stats
    val reviews = s.daily.sumOf { it.reviews }
    val again = s.daily.sumOf { it.again }
    var selected by remember(s) { mutableStateOf<Int?>(null) }
    var table by remember { mutableStateOf(false) }
    if (reviews == 0 && s.totalWords == 0) {
        Body(Zh.Stats.noData, color = c.textMuted)
        return
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp), maxItemsInEachRow = 2) {
        val m = Modifier.weight(1f)
        Tile(Zh.Stats.retention, "${(s.retention * 100).roundToInt()}%", m, hint = Zh.Stats.retentionHint)
        Tile(Zh.Stats.totalWords, s.totalWords.toString(), m)
        Tile(Zh.Stats.learning, s.learning.toString(), m)
        Tile(Zh.Stats.known, s.known.toString(), m)
        Tile(Zh.Stats.periodReviews, reviews.toString(), m)
        Tile(Zh.Stats.perDay, "%.1f".format(reviews.toDouble() / max(1, days)), m)
        Tile(Zh.Stats.againRate, if (reviews > 0) "${(again * 100.0 / reviews).roundToInt()}%" else "–", m)
        Tile(Zh.Stats.streak, Zh.Stats.streakValue(v.streak), m)
    }
    SurfaceCard {
        Text(Zh.Stats.dailyReviews, color = c.textSecondary, fontSize = 14.sp)
        BarChart(s.daily, selected) { selected = if (selected == it) null else it }
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Legend(c.success, Zh.Stats.seriesPassed)
            Legend(c.danger, Zh.Stats.seriesAgain)
            Legend(c.warning, "新卡片")
        }
        val sel = selected?.let { s.daily.getOrNull(it) }
        Caption(
            if (sel != null) "${sel.date}：${sel.reviews} 次 · ${Zh.Stats.seriesAgain} ${sel.again} · 新卡片 ${sel.newCards}"
            else "${s.daily.firstOrNull()?.date ?: ""} – ${s.daily.lastOrNull()?.date ?: ""}",
            color = c.textSecondary,
        )
    }
    Text(if (table) Zh.Stats.tableHide else Zh.Stats.tableShow, Modifier.clickable { table = !table }.padding(vertical = 8.dp), color = c.primary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    if (table) {
        SurfaceCard(padded = false) {
            TableRow(listOf(Zh.Stats.tableDate, Zh.Stats.tableReviews, Zh.Stats.tableAgain, Zh.Stats.tableNew), header = true)
            s.daily.reversed().forEach { d -> TableRow(listOf(d.date, d.reviews.toString(), d.again.toString(), d.newCards.toString())) }
        }
    }
}

@Composable
private fun BarChart(daily: List<DailyStat>, selected: Int?, onSelect: (Int) -> Unit) {
    val c = Kotoba.colors
    val maxV = max(1, max(daily.maxOfOrNull { it.reviews } ?: 0, daily.maxOfOrNull { it.newCards } ?: 0))
    Canvas(
        Modifier.fillMaxWidth().height(150.dp).pointerInput(daily) {
            detectTapGestures { pos ->
                val slot = size.width.toFloat() / max(1, daily.size)
                onSelect((pos.x / slot).toInt().coerceIn(0, daily.size - 1))
            }
        },
    ) {
        val h = size.height
        val slot = size.width / max(1, daily.size)
        val bar = max(2f, slot * 0.7f)
        fun y(v: Int) = h - v.toFloat() / maxV * (h - 8f)
        drawLine(c.divider, Offset(0f, h - 0.5f), Offset(size.width, h - 0.5f), 1f)
        daily.forEachIndexed { i, d ->
            val x = i * slot + (slot - bar) / 2
            val alpha = if (selected != null && selected != i) 0.45f else 1f
            val passed = d.reviews - d.again
            if (passed > 0) drawRect(c.success.copy(alpha = alpha), Offset(x, y(d.reviews)), Size(bar, y(d.again) - y(d.reviews)))
            if (d.again > 0) drawRect(c.danger.copy(alpha = alpha), Offset(x, y(d.again)), Size(bar, h - y(d.again)))
            if (d.newCards > 0) drawRect(c.warning.copy(alpha = alpha), Offset(x, y(d.newCards) - 1f), Size(bar, 2.5f * density))
        }
    }
}

@Composable
private fun Legend(color: Color, label: String) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(10.dp).clip(RoundedCornerShape(2.dp)).background(color))
        Caption(label, color = Kotoba.colors.textSecondary)
    }
}

@Composable
private fun Tile(label: String, value: String, modifier: Modifier, hint: String? = null) {
    // Expo accessibilityLabel: "label：value。hint".
    SurfaceCard(modifier.clearAndSetSemantics { contentDescription = if (hint != null) "$label：$value。$hint" else "$label：$value" }) {
        Heading(value)
        Caption(label, color = Kotoba.colors.textSecondary)
    }
}

@Composable
private fun TableRow(cells: List<String>, header: Boolean = false) {
    val c = Kotoba.colors
    Column {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
            cells.forEachIndexed { i, text ->
                Text(
                    text, Modifier.weight(if (i == 0) 2f else 1f), color = if (header) c.textSecondary else c.text, fontSize = 13.sp,
                    fontWeight = if (header) FontWeight.Medium else FontWeight.Normal, textAlign = if (i == 0) TextAlign.Start else TextAlign.End,
                )
            }
        }
        KDivider()
    }
}
