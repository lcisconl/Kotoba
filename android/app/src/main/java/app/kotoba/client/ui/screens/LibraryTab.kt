package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FilterAlt
import androidx.compose.material.icons.outlined.FilterAlt
import androidx.compose.material.icons.outlined.Leaderboard
import androidx.compose.material.icons.outlined.School
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.ViewAgenda
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.ListRow
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.RowGroup
import app.kotoba.client.ui.components.RubyWord
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.StatusChip
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.GrammarListItem
import app.kotoba.core.GrammarQuery
import app.kotoba.core.GrammarStatusFilter
import app.kotoba.core.JlptLevel
import app.kotoba.core.PosCategory
import app.kotoba.core.SourceSort
import app.kotoba.core.SourcesQuery
import app.kotoba.core.Word
import app.kotoba.core.WordSort
import app.kotoba.core.WordStatus
import app.kotoba.core.WordsQuery
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.json.JSONTokener

/** Custom meaning, else the first [max] Chinese meanings (Expo `wordMeaningText`). */
fun wordMeaningText(w: Word, max: Int = 3): String =
    w.customMeaning?.trim()?.takeIf { it.isNotEmpty() } ?: w.meaning.zh.take(max).joinToString("；")

/** Infinite-scroll trigger for a LazyColumn. */
@Composable
fun LoadMoreEffect(state: androidx.compose.foundation.lazy.LazyListState, canLoad: () -> Boolean, load: suspend () -> Unit) {
    // The lambdas close over the current query's list: always call the latest ones.
    val currentCanLoad by rememberUpdatedState(canLoad)
    val currentLoad by rememberUpdatedState(load)
    LaunchedEffect(state) {
        snapshotFlow { Triple(state.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0, state.layoutInfo.totalItemsCount, currentCanLoad()) }
            .collect { (last, total, can) -> if (total > 0 && last >= total - 4 && can) currentLoad() }
    }
}

/** Enum value as the API / Expo pref wire string ("n3", "learning", "recent"). */
internal fun Enum<*>.wire(): String = name.lowercase()
internal inline fun <reified E : Enum<E>> wireEnum(s: String?): E? = s?.let { v -> enumValues<E>().firstOrNull { it.name.lowercase() == v } }

/**
 * A device pref (core `getPref`/`setPref`, Expo `usePref`) held in the UI cache so that coming
 * back to a screen reads it synchronously. `null` until loaded the first time.
 */
@Composable
internal fun <T : Any> rememberPref(key: String, parse: (String?) -> T, encode: (T) -> String): Pair<T?, (T) -> Unit> {
    val app = LocalApp.current
    val scope = rememberCoroutineScope()
    var value by remember(key) { mutableStateOf(app.cache.get<T>("pref:$key")) }
    LaunchedEffect(key) {
        if (value == null) {
            val loaded = parse(runCatching { app.core.getPref(key) }.getOrNull())
            app.cache.put("pref:$key", loaded)
            value = loaded
        }
    }
    return value to { v: T ->
        value = v
        app.cache.put("pref:$key", v)
        scope.launch { runCatching { app.core.setPref(key, encode(v)) } }
    }
}

/** A JSON string pref value ("\"grammar\"" -> grammar). */
internal fun jsonString(raw: String?): String? = raw?.let { runCatching { JSONTokener(it).nextValue() as? String }.getOrNull() }

/** Library tab: words or grammar (「单词 | 语法」). */
@Composable
fun LibraryTab() {
    // Expo usePref("library.mode", "words").
    val (mode, setMode) = rememberPref("library.mode", { raw -> if (jsonString(raw) == "grammar") "grammar" else "words" }, { JSONObject.quote(it) })
    if (mode == null) return
    val grammar = mode == "grammar"
    val switcher: @Composable () -> Unit = {
        Segmented(listOf(false to Zh.Grammar.libWords, true to Zh.Grammar.libGrammar), grammar, { setMode(if (it) "grammar" else "words") }, Modifier.fillMaxWidth())
    }
    if (grammar) GrammarLibrary(switcher) else WordLibrary(switcher)
}

private data class WordFilters(val level: JlptLevel? = null, val status: WordStatus? = null, val tag: String? = null, val sourceId: Long? = null, val sort: WordSort = WordSort.RECENT) {
    val active get() = listOfNotNull(level, status, tag, sourceId).size

    /** Expo `library.filters` JSON: {level?, status?, tag?, sourceId?, sort}. */
    fun toJson(): String = JSONObject().apply {
        level?.let { put("level", it.wire()) }
        status?.let { put("status", it.wire()) }
        tag?.let { put("tag", it) }
        sourceId?.let { put("sourceId", it) }
        put("sort", sort.wire())
    }.toString()

    companion object {
        fun parse(raw: String?): WordFilters = runCatching {
            val o = JSONObject(raw!!)
            WordFilters(
                level = wireEnum<JlptLevel>(o.optString("level").ifEmpty { null }),
                status = wireEnum<WordStatus>(o.optString("status").ifEmpty { null }),
                tag = o.optString("tag").ifEmpty { null },
                sourceId = if (o.has("sourceId") && !o.isNull("sourceId")) o.getLong("sourceId") else null,
                sort = wireEnum<WordSort>(o.optString("sort").ifEmpty { null }) ?: WordSort.RECENT,
            )
        }.getOrDefault(WordFilters())
    }
}

private data class GrammarFilters(val level: JlptLevel? = null, val status: GrammarStatusFilter = GrammarStatusFilter.MINE) {
    /** Expo `library.grammarFilters` JSON: {level?, status}. */
    fun toJson(): String = JSONObject().apply {
        level?.let { put("level", it.wire()) }
        put("status", status.wire())
    }.toString()

    companion object {
        fun parse(raw: String?): GrammarFilters = runCatching {
            val o = JSONObject(raw!!)
            GrammarFilters(
                level = wireEnum<JlptLevel>(o.optString("level").ifEmpty { null }),
                status = wireEnum<GrammarStatusFilter>(o.optString("status").ifEmpty { null }) ?: GrammarStatusFilter.MINE,
            )
        }.getOrDefault(GrammarFilters())
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WordLibrary(switcher: @Composable () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var pos by rememberSaveable { mutableStateOf<PosCategory?>(null) }
    var search by rememberSaveable { mutableStateOf("") }
    var q by remember { mutableStateOf(search.trim()) }
    LaunchedEffect(search) { delay(300); q = search.trim() }
    val (storedFilters, setFilters) = rememberPref("library.filters", WordFilters::parse, WordFilters::toJson)
    val filters = storedFilters ?: WordFilters()
    var sheet by remember { mutableStateOf(false) }
    val libraryTick by app.model.libraryTick.collectAsState()
    val query = WordsQuery(pos, filters.level, filters.tag, filters.status, filters.sourceId, q.ifEmpty { null }, filters.sort, null, 30)
    // Kept across navigation (word detail and back keeps the pages; Expo query cache).
    val list = remember(query) { app.cache.getOrPut("words:$query") { PagedList<Word>() } }
    val offlineKey = "words-offline:$query"
    var offline by remember(query) { mutableStateOf(app.cache.get<Boolean>(offlineKey) ?: false) }
    val fetch: suspend (String?) -> Pair<List<Word>, String?> = { cursor ->
        val page = app.core.listWords(query.copy(cursor = cursor))
        offline = page.offline
        app.cache.put(offlineKey, page.offline)
        page.items to page.nextCursor
    }
    LaunchedEffect(query, libraryTick, storedFilters != null) { if (storedFilters != null) list.ensureFresh(libraryTick, fetch) }
    val state = rememberLazyListState()
    LoadMoreEffect(state, { list.loaded && !list.done && !list.loading }) { list.load(false, fetch) }

    PullToRefreshBox(list.refreshing, { scope.launch { list.load(true, fetch, pulled = true) } }, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 4.dp)) {
                    switcher()
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        KTextField(search, { search = it }, Modifier.weight(1f).semantics { contentDescription = Zh.Common.search }, placeholder = Zh.Lib.searchPlaceholder, imeAction = ImeAction.Search,
                            leading = { Icon(Icons.Outlined.Search, null, tint = c.textMuted) })
                        IconButton({ sheet = true }) {
                            Icon(if (filters.active > 0) Icons.Filled.FilterAlt else Icons.Outlined.FilterAlt, Zh.Lib.filters, tint = if (filters.active > 0) c.primary else c.text)
                        }
                    }
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        KChip(Zh.Lib.allPos, pos == null, { pos = null })
                        PosCategory.entries.forEach { p -> KChip(Zh.pos(p), pos == p, { pos = if (pos == p) null else p }) }
                    }
                    if (filters.active > 0) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            filters.level?.let { RemovableChip(Zh.levelLabel(it)) { setFilters(filters.copy(level = null)) } }
                            filters.status?.let { RemovableChip(Zh.status(it)) { setFilters(filters.copy(status = null)) } }
                            filters.tag?.let { RemovableChip("#$it") { setFilters(filters.copy(tag = null)) } }
                            filters.sourceId?.let { RemovableChip("${Zh.Lib.filterSource} #$it") { setFilters(filters.copy(sourceId = null)) } }
                        }
                    }
                    RowGroup {
                        ListRow(Zh.Lib.levelProgressEntry, subtitle = Zh.Lib.levelProgressHint, onClick = { app.nav.navigate("levels") },
                            left = { Icon(Icons.Outlined.Leaderboard, null, tint = c.primary) })
                    }
                    if (offline) Caption(Zh.Lib.offlineList, color = c.warning)
                }
            }
            items(list.items, key = { it.id }) { w -> WordRow(w) { app.nav.navigate("word/${w.id}") } }
            if (list.items.isEmpty()) {
                item {
                    when {
                        !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                        list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                        filters.active > 0 || q.isNotEmpty() || pos != null -> EmptyState(Zh.Lib.noResults, hint = Zh.Lib.noResultsHint, icon = Icons.Outlined.Search)
                        else -> EmptyState(Zh.Lib.empty, hint = Zh.Lib.emptyHint, icon = Icons.Outlined.ViewAgenda)
                    }
                }
            } else if (list.loading && !list.refreshing) {
                item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
            }
        }
    }
    if (sheet) {
        ModalBottomSheet({ sheet = false }, containerColor = c.surface) {
            WordFilterSheet(filters, { setFilters(it) }) { sheet = false }
        }
    }
}

@Composable
private fun RemovableChip(label: String, onRemove: () -> Unit) {
    val c = Kotoba.colors
    // Expo: a selected Chip with a close icon.
    Row(
        Modifier.clip(RoundedCornerShape(50)).background(c.primary).border(1.dp, c.primary, RoundedCornerShape(50))
            .clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onRemove).padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(Icons.Filled.Close, null, tint = c.onPrimary, modifier = Modifier.size(14.dp))
        Text(label, color = c.onPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun WordFilterSheet(filters: WordFilters, onChange: (WordFilters) -> Unit, onClose: () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val tags = rememberAsync(Unit) { app.core.listTags() }
    val sources = rememberAsync(Unit) { app.core.listSources(SourcesQuery(SourceSort.RECENT, null, null, 50)).items }
    Column(Modifier.padding(horizontal = Space.lg).padding(bottom = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Heading(Zh.Lib.filters, size = 18)
        Text(Zh.Lib.sortBy, color = c.textSecondary, fontSize = 14.sp)
        Segmented(listOf(WordSort.RECENT to Zh.Lib.sortRecent, WordSort.DIFFICULTY to Zh.Lib.sortDifficulty, WordSort.KANA to Zh.Lib.sortKana), filters.sort, { onChange(filters.copy(sort = it)) }, Modifier.fillMaxWidth())
        Text(Zh.Lib.filterLevel, color = c.textSecondary, fontSize = 14.sp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Lib.anyLevel, filters.level == null, { onChange(filters.copy(level = null)) })
            JlptLevel.entries.forEach { l -> KChip(Zh.levelLabel(l), filters.level == l, { onChange(filters.copy(level = l)) }) }
        }
        Text(Zh.Lib.filterStatus, color = c.textSecondary, fontSize = 14.sp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Lib.anyStatus, filters.status == null, { onChange(filters.copy(status = null)) })
            listOf(WordStatus.LEARNING, WordStatus.KNOWN, WordStatus.IGNORED).forEach { s ->
                StatusChip(s, selected = filters.status == s, onClick = { onChange(filters.copy(status = s)) }, md = true)
            }
        }
        Text(Zh.Lib.filterTag, color = c.textSecondary, fontSize = 14.sp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Lib.anyTag, filters.tag == null, { onChange(filters.copy(tag = null)) })
            tags.data?.forEach { t -> KChip("#${t.tag}", filters.tag == t.tag, { onChange(filters.copy(tag = t.tag)) }, count = t.count.toInt()) }
            if (tags.data?.isEmpty() == true) Caption(Zh.Lib.noTags)
        }
        Text(Zh.Lib.filterSource, color = c.textSecondary, fontSize = 14.sp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            KChip(Zh.Lib.anySource, filters.sourceId == null, { onChange(filters.copy(sourceId = null)) })
            sources.data?.forEach { s -> KChip(if (s.title.length > 16) s.title.take(16) + "…" else s.title, filters.sourceId == s.id, { onChange(filters.copy(sourceId = s.id)) }) }
            if (sources.error != null) Caption("文章列表加载失败")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(top = 8.dp)) {
            KButton(Zh.Lib.clearFilters, { onChange(WordFilters(sort = filters.sort)) }, Modifier.weight(1f), variant = ButtonVariant.Secondary)
            KButton(Zh.Common.done, onClose, Modifier.weight(1f))
        }
    }
}

/** One word in a list: lemma with furigana, short meaning, level and status. */
@Composable
fun WordRow(w: Word, onClick: () -> Unit) {
    val c = Kotoba.colors
    val meaning = wordMeaningText(w)
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Radius.lg)).background(c.surface).border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .clickable(onClick = onClick).semantics { contentDescription = "${w.lemma} ${w.reading ?: ""}".trim() }.padding(Space.lg),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            RubyWord(w.lemma, w.reading, fontSize = 20.sp)
            Caption(meaning.ifEmpty { if (w.meaning.pending) "生成中…" else Zh.Token.noMeaning }, color = if (meaning.isNotEmpty()) c.textSecondary else c.textMuted, maxLines = 2)
        }
        Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                LevelBadge(w.level, estimated = w.levelEstimated)
                StatusChip(w.status)
            }
            Caption(Zh.pos(w.pos))
        }
    }
}

/** A grammar point in a list: level, pattern, short meaning, my status (or an add button). */
@Composable
fun GrammarRow(item: GrammarListItem, onClick: () -> Unit, onAdd: (() -> Unit)? = null, adding: Boolean = false) {
    val c = Kotoba.colors
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Radius.lg)).background(c.surface).border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .clickable(onClick = onClick).semantics { contentDescription = item.pattern }.padding(Space.lg),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        LevelBadge(item.level)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Body(item.pattern, weight = FontWeight.SemiBold)
            (item.meaningZh ?: item.meaningEn)?.let { Caption(it, color = c.textSecondary, maxLines = 2) }
        }
        when {
            item.status != WordStatus.NEW -> StatusChip(item.status)
            onAdd != null -> KButton(Zh.Grammar.add, onAdd, variant = ButtonVariant.Secondary, size = ButtonSize.Sm, icon = Icons.Filled.Add, loading = adding)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GrammarLibrary(switcher: @Composable () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var search by rememberSaveable { mutableStateOf("") }
    var q by remember { mutableStateOf(search.trim()) }
    LaunchedEffect(search) { delay(300); q = search.trim() }
    val (storedFilters, setFilters) = rememberPref("library.grammarFilters", GrammarFilters::parse, GrammarFilters::toJson)
    val gf = storedFilters ?: GrammarFilters()
    val status = gf.status
    val level = gf.level
    val libraryTick by app.model.libraryTick.collectAsState()
    val query = GrammarQuery(level, status, q.ifEmpty { null }, null, 50)
    val list = remember(query) { app.cache.getOrPut("grammar:$query") { PagedList<GrammarListItem>() } }
    val fetch: suspend (String?) -> Pair<List<GrammarListItem>, String?> = { cursor ->
        val page = app.core.listGrammar(query.copy(cursor = cursor))
        page.items to page.nextCursor
    }
    LaunchedEffect(query, libraryTick, storedFilters != null) { if (storedFilters != null) list.ensureFresh(libraryTick, fetch) }
    val state = rememberLazyListState()
    LoadMoreEffect(state, { list.loaded && !list.done && !list.loading }) { list.load(false, fetch) }
    val statuses = listOf(
        GrammarStatusFilter.MINE to "我的", GrammarStatusFilter.LEARNING to Zh.status(WordStatus.LEARNING),
        GrammarStatusFilter.KNOWN to Zh.status(WordStatus.KNOWN), GrammarStatusFilter.IGNORED to Zh.status(WordStatus.IGNORED),
        GrammarStatusFilter.ALL to Zh.Common.all,
    )

    PullToRefreshBox(list.refreshing, { scope.launch { list.load(true, fetch, pulled = true) } }, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 4.dp)) {
                    switcher()
                    KTextField(search, { search = it }, Modifier.semantics { contentDescription = Zh.Grammar.searchPlaceholder }, placeholder = Zh.Grammar.searchPlaceholder, imeAction = ImeAction.Search, leading = { Icon(Icons.Outlined.Search, null, tint = c.textMuted) })
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        statuses.forEach { (s, label) -> KChip(label, status == s, { setFilters(gf.copy(status = s)) }) }
                    }
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        KChip(Zh.Lib.anyLevel, level == null, { setFilters(gf.copy(level = null)) })
                        JlptLevel.entries.filter { it != JlptLevel.BEYOND }.forEach { l -> KChip(Zh.levelLabel(l), level == l, { setFilters(gf.copy(level = l)) }, color = c.level(l)) }
                    }
                    RowGroup {
                        ListRow(Zh.Grammar.browseAll, subtitle = Zh.Grammar.browseAllHint, onClick = { app.nav.navigate("levels") },
                            left = { Icon(Icons.Outlined.Leaderboard, null, tint = c.primary) })
                    }
                }
            }
            items(list.items, key = { it.id }) { g -> GrammarRow(g, { app.nav.navigate("grammar/${g.id}") }) }
            if (list.items.isEmpty()) {
                item {
                    when {
                        !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                        list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                        status == GrammarStatusFilter.MINE && q.isEmpty() && level == null -> EmptyState(Zh.Grammar.empty, hint = Zh.Grammar.emptyHint, icon = Icons.Outlined.School)
                        else -> EmptyState(Zh.Grammar.noMatch, icon = Icons.Outlined.Search)
                    }
                }
            } else if (list.loading && !list.refreshing) {
                item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
            } else {
                item { Caption(Zh.Grammar.attribution, Modifier.fillMaxWidth().padding(vertical = Space.lg), align = androidx.compose.ui.text.style.TextAlign.Center) }
            }
        }
    }
}
