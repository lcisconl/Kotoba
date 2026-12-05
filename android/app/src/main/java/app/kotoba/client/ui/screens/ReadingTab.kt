package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Book
import androidx.compose.material.icons.outlined.CameraAlt
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.DifficultySummary
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.SourceSort
import app.kotoba.core.SourceSummary
import app.kotoba.core.SourceType
import app.kotoba.core.SourcesQuery
import kotlinx.coroutines.launch

fun sourceTypeIcon(t: SourceType): ImageVector = when (t) {
    SourceType.TEXT -> Icons.Outlined.Description
    SourceType.URL -> Icons.Outlined.Language
    SourceType.IMAGE -> Icons.Outlined.Image
    SourceType.MANUAL -> Icons.Outlined.EditNote
    else -> Icons.Outlined.Description
}

/** Cursor-paged list state shared by the list screens. */
class PagedList<T> {
    val items = mutableStateListOf<T>()
    var cursor by mutableStateOf<String?>(null)
    var done by mutableStateOf(false)
    var loading by mutableStateOf(false)
    var refreshing by mutableStateOf(false)
    var error by mutableStateOf<Throwable?>(null)
    var loaded by mutableStateOf(false)
    /** The library tick of the last successful first-page load (cached lists reload when it moved). */
    var stamp: Int = -1

    /**
     * Loads the first page ([reset]) or the next one. [pulled] = started by pull to refresh (shows
     * the indicator; background reloads keep the shown items without it).
     */
    suspend fun load(reset: Boolean, fetch: suspend (cursor: String?) -> Pair<List<T>, String?>, pulled: Boolean = false) {
        if (loading && !reset) return
        if (!reset && done) return
        loading = true
        if (reset) refreshing = pulled && loaded
        try {
            val (page, next) = fetch(if (reset) null else cursor)
            if (reset) items.clear()
            items.addAll(page)
            cursor = next
            done = next == null
            error = null
            loaded = true
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e
        } finally {
            loading = false
            refreshing = false
        }
    }

    /** First load, or a reload when [tick] (library changes) moved since the last one. */
    suspend fun ensureFresh(tick: Int, fetch: suspend (cursor: String?) -> Pair<List<T>, String?>) {
        if (loaded && stamp == tick && error == null) return
        load(true, fetch)
        if (error == null) stamp = tick
    }
}

/** Reading tab: import entry points and my sources (recent / by difficulty). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReadingTab() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var sort by rememberSaveable { mutableStateOf(SourceSort.RECENT) }
    val list = remember(sort) { app.cache.getOrPut("sources:$sort") { PagedList<SourceSummary>() } }
    val libraryTick by app.model.libraryTick.collectAsState()
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val fetch: suspend (String?) -> Pair<List<SourceSummary>, String?> = { cursor ->
        val page = app.core.listSources(SourcesQuery(sort = sort, sourceType = null, cursor = cursor, limit = 20))
        page.items to page.nextCursor
    }
    LaunchedEffect(sort, libraryTick) { list.ensureFresh(libraryTick, fetch) }
    val listState = rememberLazyListState()
    LoadMoreEffect(listState, { list.loaded && !list.done && !list.loading }) { list.load(false, fetch) }

    PullToRefreshBox(list.refreshing, { scope.launch { list.load(true, fetch, pulled = true) } }, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), listState, contentPadding = androidx.compose.foundation.layout.PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(Space.lg), modifier = Modifier.padding(bottom = Space.xs)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        ImportButton(Icons.Outlined.ContentPaste, Zh.Reading.importText, Modifier.weight(1f)) { app.nav.navigate("import/text?url=false") }
                        ImportButton(Icons.Outlined.Link, Zh.Reading.importUrl, Modifier.weight(1f)) { app.nav.navigate("import/text?url=true") }
                        ImportButton(Icons.Outlined.CameraAlt, Zh.Reading.importImage, Modifier.weight(1f)) { app.nav.navigate("import/image") }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Heading(Zh.Reading.sources, Modifier.weight(1f), size = 18)
                        Segmented(listOf(SourceSort.RECENT to Zh.Reading.sortRecent, SourceSort.DIFFICULTY to Zh.Reading.sortDifficulty), sort, { sort = it }, Modifier.width(160.dp))
                    }
                }
            }
            items(list.items, key = { it.id }) { s ->
                SourceRow(s, onClick = { app.nav.navigate("source/${s.id}") }, onLongClick = {
                    confirm = ConfirmRequest("${Zh.Reading.deleteSource}「${s.title}」？", Zh.Reading.deleteSourceConfirm, Zh.Common.delete, true) {
                        scope.launch {
                            try {
                                app.core.deleteSource(s.id)
                                list.items.remove(s)
                            } catch (e: Exception) {
                                app.toast(errorMessage(e))
                            }
                        }
                    }
                })
            }
            if (list.items.isEmpty()) {
                item {
                    when {
                        !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                        list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                        else -> EmptyState(Zh.Reading.emptySources, hint = Zh.Reading.emptySourcesHint, icon = Icons.Outlined.Book)
                    }
                }
            } else if (list.loading && !list.refreshing) {
                item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}

@Composable
private fun ImportButton(icon: ImageVector, label: String, modifier: Modifier, onClick: () -> Unit) {
    val c = Kotoba.colors
    Column(
        modifier
            .clip(RoundedCornerShape(12.dp))
            .background(c.surface)
            .border(0.5.dp, c.border, RoundedCornerShape(12.dp))
            .combinedClickable(onClick = onClick)
            .padding(vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(icon, null, tint = c.primary, modifier = Modifier.size(24.dp))
        Text(label, color = c.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun SourceRow(s: SourceSummary, onClick: () -> Unit, onLongClick: () -> Unit) {
    val c = Kotoba.colors
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.lg))
            .background(c.surface)
            .border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(Space.lg),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(sourceTypeIcon(s.sourceType), null, tint = c.textSecondary, modifier = Modifier.size(18.dp).padding(top = 2.dp))
            Text(s.title.ifBlank { Zh.sourceType(s.sourceType) }, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 2)
        }
        Caption(listOf(Zh.sourceType(s.sourceType), formatRelativeTime(s.createdAt), "${s.charCount} 字").joinToString(" · "), Modifier.padding(top = 4.dp))
        s.difficulty?.let { DifficultySummary(it, Modifier.padding(top = 10.dp), compact = true) }
    }
}
