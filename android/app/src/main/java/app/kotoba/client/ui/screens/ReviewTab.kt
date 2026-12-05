package app.kotoba.client.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.ListRow
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.RowGroup
import app.kotoba.client.ui.components.SectionHeader
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.CardFilter
import app.kotoba.core.CardSubject
import app.kotoba.core.CardType
import app.kotoba.core.JlptLevel
import app.kotoba.core.PosCategory
import app.kotoba.core.SourceSort
import app.kotoba.core.SourcesQuery
import app.kotoba.core.SyncPhase
import app.kotoba.core.reviewFilterCount
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

val EMPTY_FILTER = CardFilter(null, null, null, null, null, null, null)

fun describeFilter(f: CardFilter): String = listOfNotNull(
    when (f.subject) {
        CardSubject.WORD -> Zh.Grammar.subjectWords
        CardSubject.GRAMMAR -> Zh.Grammar.subjectGrammar
        null -> null
    },
    f.types?.takeIf { it.isNotEmpty() }?.joinToString("/") { Zh.cardType(it, true) },
    f.pos?.let { Zh.pos(it) },
    f.level?.let { Zh.levelLabel(it) },
    f.tag?.let { "#$it" },
    f.sourceId?.let { Zh.ReviewHome.sourceFallback(it) },
).joinToString(" · ")

/** Review tab: today's due/new counts, review scope filters, start button, sync status. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReviewTab() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val settings by app.model.settings.collectAsState()
    val sync by app.model.sync.collectAsState()
    val reviewTick by app.model.reviewTick.collectAsState()
    var filter by remember { mutableStateOf<CardFilter?>(null) }
    LaunchedEffect(Unit) { filter = runCatching { app.core.reviewFilter() }.getOrDefault(EMPTY_FILTER) }
    val f = filter ?: EMPTY_FILTER
    val nFilters = reviewFilterCount(f).toInt()
    var showFilters by remember(filter == null) { mutableStateOf(nFilters > 0) }
    var minute by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(60_000); minute++
        }
    }
    val overview = rememberAsync(f, reviewTick, settings, minute) { app.core.reviewOverview(f) }

    fun setFilter(next: CardFilter) {
        filter = next
        scope.launch { runCatching { app.core.setReviewFilter(next) } }
    }

    PullToRefreshBox(sync.phase == SyncPhase.SYNCING, { app.model.syncNow() }, Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(Space.md)) {
            SurfaceCard {
                Text(Zh.ReviewHome.todo + if (nFilters > 0) "（${Zh.ReviewHome.filtered}）" else "", color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                val o = overview.data
                // Expo: the counts spin only while pending; a failed load shows 0 / 0 and the done state.
                val failed = o == null && overview.error != null
                val pending = o == null && !failed
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Count(Zh.ReviewHome.dueLabel, o?.counts?.dueCount ?: 0, c.primary, pending, Modifier.weight(1f))
                    Count(Zh.ReviewHome.newLabel, o?.counts?.newCount ?: 0, c.warning, pending, Modifier.weight(1f))
                }
                Caption(
                    listOfNotNull(
                        Zh.ReviewHome.newIntroduced(o?.counts?.newIntroducedToday ?: 0, settings.dailyNewLimit + settings.dailyNewGrammarLimit),
                        o?.reviewedToday?.takeIf { it > 0 }?.let { Zh.ReviewHome.reviewedToday(it) },
                    ).joinToString(" · "),
                )
                val total = (o?.counts?.dueCount ?: 0) + (o?.counts?.newCount ?: 0)
                when {
                    total > 0 -> KButton(Zh.ReviewHome.start, { app.nav.navigate("review/session") }, icon = Icons.Filled.PlayArrow, size = ButtonSize.Lg, fullWidth = true)
                    o != null && !o.hasCards -> Done(Zh.ReviewHome.noCards, Zh.ReviewHome.noCardsHint)
                    o != null || failed -> Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Body(if (nFilters > 0) Zh.ReviewHome.allDoneFiltered else Zh.ReviewHome.allDone, weight = FontWeight.SemiBold)
                        if (nFilters > 0 && o != null && o.allCounts.dueCount + o.allCounts.newCount > 0) {
                            KButton(Zh.ReviewHome.clearFilters, { setFilter(EMPTY_FILTER) }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                        } else {
                            Body(Zh.ReviewHome.nothingDueHint, color = c.textSecondary)
                        }
                    }
                }
            }

            SectionHeader(
                Zh.ReviewHome.filters + if (nFilters > 0) " · $nFilters" else "",
                actionLabel = if (showFilters) Zh.ReviewHome.hideFilters else Zh.ReviewHome.showFilters,
                onAction = { showFilters = !showFilters },
            )
            if (showFilters) FilterPanel(f, ::setFilter)
            else Caption(if (nFilters > 0) describeFilter(f) else Zh.ReviewHome.noFilters)

            SectionHeader(Zh.ReviewHome.syncSection)
            SurfaceCard {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f)) {
                        Body(
                            when {
                                sync.phase == SyncPhase.SYNCING -> Zh.Sync.syncing
                                sync.pendingCount > 0 -> Zh.Sync.pending(sync.pendingCount)
                                else -> Zh.Sync.allSynced
                            },
                        )
                        Caption(
                            when (sync.phase) {
                                SyncPhase.OFFLINE -> Zh.Sync.offline
                                SyncPhase.ERROR -> sync.lastError ?: Zh.Sync.failed
                                else -> sync.lastSyncAt?.let { Zh.Sync.lastSync(formatRelativeTime(it)) } ?: Zh.Sync.never
                            },
                            color = if (sync.phase == SyncPhase.OFFLINE || sync.phase == SyncPhase.ERROR) c.warning else c.textMuted,
                        )
                    }
                    if (sync.phase == SyncPhase.SYNCING) CircularProgressIndicator(Modifier.size(24.dp))
                    else KButton(Zh.Sync.syncNow, { app.model.syncNow() }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                }
            }

            SectionHeader(Zh.ReviewHome.moreSection)
            RowGroup {
                ListRow(Zh.ReviewHome.stats, subtitle = Zh.ReviewHome.statsHint, onClick = { app.nav.navigate("stats") })
                KDivider(inset = 16)
                ListRow(
                    Zh.Settings.dailyNewLimit,
                    subtitle = "${Zh.Grammar.libWords} ${Zh.Settings.cardsValue(settings.dailyNewLimit)} · ${Zh.Grammar.libGrammar} ${Zh.Settings.cardsValue(settings.dailyNewGrammarLimit)}",
                    onClick = { app.nav.navigate("settings") },
                )
            }
        }
    }
}

@Composable
private fun Count(label: String, value: Int, color: Color, loading: Boolean, modifier: Modifier) {
    Column(modifier.padding(vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        if (loading) CircularProgressIndicator(Modifier.size(32.dp))
        else Text(value.toString(), color = color, fontSize = 40.sp, lineHeight = 46.sp, fontWeight = FontWeight.Bold)
        Caption(label, color = Kotoba.colors.textSecondary)
    }
}

@Composable
private fun Done(title: String, hint: String) {
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Body(title, weight = FontWeight.SemiBold)
        Body(hint, color = Kotoba.colors.textSecondary)
    }
}

@Composable
private fun FilterLabel(text: String) {
    Text(text, color = Kotoba.colors.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
}

@Composable
private fun FilterPanel(f: CardFilter, onChange: (CardFilter) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val tags = rememberAsync(Unit) { app.core.listTags() }
    val sources = rememberAsync(Unit) { app.core.listSources(SourcesQuery(SourceSort.RECENT, null, null, 50)).items }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterLabel(Zh.Grammar.subject)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Grammar.subjectAll, f.subject == null, { onChange(f.copy(subject = null)) })
            KChip(Zh.Grammar.libWords, f.subject == CardSubject.WORD, { onChange(f.copy(subject = CardSubject.WORD)) })
            KChip(Zh.Grammar.libGrammar, f.subject == CardSubject.GRAMMAR, { onChange(f.copy(subject = CardSubject.GRAMMAR)) })
        }
        FilterLabel(Zh.ReviewHome.cardTypes)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.ReviewHome.allTypes, f.types.isNullOrEmpty(), { onChange(f.copy(types = null)) })
            CardType.entries.forEach { t ->
                val on = f.types?.contains(t) == true
                KChip(Zh.cardType(t, true), on, {
                    val cur = f.types ?: emptyList()
                    val next = if (on) cur - t else cur + t
                    onChange(f.copy(types = next.ifEmpty { null }))
                })
            }
        }
        FilterLabel(Zh.ReviewHome.pos)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Common.all, f.pos == null, { onChange(f.copy(pos = null)) })
            PosCategory.entries.forEach { p -> KChip(Zh.pos(p), f.pos == p, { onChange(f.copy(pos = p)) }) }
        }
        FilterLabel(Zh.ReviewHome.level)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Common.all, f.level == null, { onChange(f.copy(level = null)) })
            JlptLevel.entries.forEach { l -> KChip(Zh.levelLabel(l), f.level == l, { onChange(f.copy(level = l)) }) }
        }
        FilterLabel(Zh.ReviewHome.tag)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Common.all, f.tag == null, { onChange(f.copy(tag = null)) })
            tags.data?.forEach { t -> KChip("#${t.tag}", f.tag == t.tag, { onChange(f.copy(tag = t.tag)) }, count = t.count.toInt()) }
            if (tags.data?.isEmpty() == true) Caption(Zh.Lib.noTags)
        }
        FilterLabel(Zh.ReviewHome.source)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Common.all, f.sourceId == null, { onChange(f.copy(sourceId = null)) })
            val list = sources.data ?: emptyList()
            if (f.sourceId != null && list.none { it.id == f.sourceId }) KChip(Zh.ReviewHome.sourceFallback(f.sourceId!!), true, {})
            list.forEach { s -> KChip(if (s.title.length > 14) s.title.take(14) + "…" else s.title, f.sourceId == s.id, { onChange(f.copy(sourceId = s.id)) }) }
            if (sources.loading && sources.data == null) Caption("正在加载文章…")
            if (sources.error != null) Caption("离线时无法加载文章列表")
        }
    }
}
