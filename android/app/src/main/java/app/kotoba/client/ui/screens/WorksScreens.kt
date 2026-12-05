package app.kotoba.client.ui.screens

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.MenuBook
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.FileUpload
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.AppHandles
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.DifficultySummary
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.PollWhile
import app.kotoba.client.ui.components.RowGroup
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.formatBytes
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.WorkDetail
import app.kotoba.core.WorkPart
import app.kotoba.core.WorkSummary
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** `POST /works` limits (docs/api.md "Works"). */
private const val WORK_FILE_MAX_BYTES = 12L * 1024 * 1024
private const val WORK_TEXT_MAX_LENGTH = 2_000_000

/** How often the works list and the table of contents refresh while parts are being analysed. */
internal const val ANALYSIS_POLL_MS = 5_000L

/** UI cache keys shared by the works screens and the reader. */
internal const val WORKS_LIST_KEY = "works"
internal fun workCacheKey(id: Long) = "work:$id"
internal const val WORK_DRAFT_KEY = "work:draft"

/** Opens a part of a work in the reader. */
internal fun AppHandles.openPart(sourceId: Long) = nav.navigate("source/$sourceId")

/** Opens the first part of a work (fetches the table of contents when it is not cached). */
internal suspend fun AppHandles.startWork(id: Long) {
    val detail = cache.get<WorkDetail>(workCacheKey(id)) ?: core.getWork(id).also { cache.put(workCacheKey(id), it) }
    val first = detail.parts.firstOrNull() ?: return
    openPart(first.sourceId)
}

/** Deletes a work and drops it from the cached list and table of contents. */
internal suspend fun AppHandles.deleteWork(id: Long) {
    core.deleteWork(id)
    cache.remove(workCacheKey(id))
    cache.get<PagedList<WorkSummary>>(WORKS_LIST_KEY)?.items?.removeAll { it.id == id }
}

/** "18 章 · 130 节 · 57.1 万字". */
private fun WorkSummary.stats(): String = listOf(Zh.Works.chapters(chapterCount), Zh.Works.parts(partCount), Zh.Works.chars(charCount)).joinToString(" · ")

// =============================================================================================
// Works list (the 我的作品 half of the reading tab)
// =============================================================================================

/** A work card: title, size, analysis progress, difficulty and continue / start reading. */
@Composable
internal fun WorkRow(w: WorkSummary, onOpen: () -> Unit, onContinue: () -> Unit, onLongClick: () -> Unit) {
    val c = Kotoba.colors
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.lg))
            .background(c.surface)
            .border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .combinedClickable(onClick = onOpen, onLongClick = onLongClick)
            .padding(Space.lg),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(Icons.AutoMirrored.Outlined.MenuBook, null, tint = c.textSecondary, modifier = Modifier.size(18.dp).padding(top = 2.dp))
                Text(w.title, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 2)
            }
            Caption("${w.stats()} · ${formatRelativeTime(w.createdAt)}")
        }
        if (w.readyCount < w.partCount) AnalysisProgress(w.readyCount, w.partCount)
        w.difficulty?.let { DifficultySummary(it, compact = true) }
        KDivider()
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.md)) {
            val last = w.lastIndex
            Caption(
                if (w.lastSourceId != null && last != null) "${Zh.Works.lastRead} ${Zh.Works.partOf(last + 1, w.partCount)}" else Zh.Works.parts(w.partCount),
                Modifier.weight(1f),
                color = c.textSecondary,
            )
            KButton(
                if (w.lastSourceId != null) Zh.Works.continueReading else Zh.Works.startReading, onContinue,
                size = ButtonSize.Sm, variant = ButtonVariant.Secondary, icon = Icons.Outlined.PlayArrow,
            )
        }
    }
}

/** Thin bar + "后台分析中 72 / 130". */
@Composable
private fun AnalysisProgress(ready: Int, total: Int) {
    val c = Kotoba.colors
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Box(Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(c.surfaceAlt)) {
            Box(Modifier.fillMaxWidth(if (total > 0) ready.toFloat() / total else 0f).fillMaxHeight().clip(RoundedCornerShape(2.dp)).background(c.primary))
        }
        Caption(Zh.Works.analysing(ready, total), color = c.textSecondary)
    }
}

/** True while some work in the list still has parts queued for analysis. */
internal fun List<WorkSummary>.analysing() = any { it.readyCount < it.partCount }

// =============================================================================================
// Table of contents
// =============================================================================================

/** Consecutive parts of one chapter. */
private class ChapterGroup(val chapter: String?, val parts: List<WorkPart>)

private fun groupChapters(parts: List<WorkPart>): List<ChapterGroup> {
    val out = mutableListOf<ChapterGroup>()
    var current = mutableListOf<WorkPart>()
    parts.forEach { p ->
        if (current.isNotEmpty() && current.last().chapter != p.chapter) {
            out += ChapterGroup(current.first().chapter, current)
            current = mutableListOf()
        }
        current += p
    }
    if (current.isNotEmpty()) out += ChapterGroup(current.first().chapter, current)
    return out
}

/** A work's table of contents: parts grouped by chapter, the part read last, continue reading. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WorkScreen(id: Long) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val key = workCacheKey(id)
    val state = rememberAsync(id) { app.core.getWork(id).also { app.cache.put(key, it) } }
    val detail = state.data ?: app.cache.get<WorkDetail>(key)
    PollWhile(detail != null && detail.work.readyCount < detail.work.partCount, ANALYSIS_POLL_MS) { state.reload() }

    Scaffold(
        containerColor = c.background,
        topBar = {
            BackTopBar(detail?.work?.title ?: Zh.Screens.work) {
                if (detail != null) {
                    IconButton({
                        confirm = ConfirmRequest("${Zh.Works.deleteWork}「${detail.work.title}」？", Zh.Works.deleteWorkConfirm, Zh.Common.delete, true) {
                            scope.launch {
                                try {
                                    app.deleteWork(id)
                                    app.nav.popBackStack()
                                } catch (e: CancellationException) {
                                    throw e
                                } catch (e: Exception) {
                                    app.toast(errorMessage(e))
                                }
                            }
                        }
                    }) { Icon(Icons.Outlined.Delete, Zh.Works.deleteWork) }
                }
            }
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            when {
                detail == null && state.error != null -> ErrorView(state.error!!, { state.reload() })
                detail == null -> LoadingView()
                else -> PullToRefreshBox(state.refreshing, { state.refresh() }, Modifier.fillMaxSize()) {
                    TableOfContents(detail) { app.openPart(it) }
                }
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}

@Composable
private fun TableOfContents(detail: WorkDetail, onOpen: (Long) -> Unit) {
    val c = Kotoba.colors
    val work = detail.work
    val groups = remember(detail.parts) { groupChapters(detail.parts) }
    val lastPart = detail.parts.firstOrNull { it.sourceId == work.lastSourceId }
    val listState = rememberLazyListState()
    // Once per visit: bring the chapter read last into view (item 0 is the header card).
    var scrolled by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(groups) {
        if (scrolled) return@LaunchedEffect
        scrolled = true
        val g = groups.indexOfFirst { grp -> grp.parts.any { it.sourceId == work.lastSourceId } }
        if (g > 1) listState.scrollToItem(g)
    }
    LazyColumn(Modifier.fillMaxSize(), listState, contentPadding = PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(Space.md)) {
        item(key = "header") {
            SurfaceCard {
                Heading(work.title, size = 18)
                Caption(work.stats())
                if (work.readyCount < work.partCount) AnalysisProgress(work.readyCount, work.partCount)
                work.difficulty?.let { DifficultySummary(it, Modifier.padding(top = 4.dp), compact = true) }
                val target = lastPart ?: detail.parts.firstOrNull()
                if (target != null) {
                    KButton(
                        if (lastPart != null) "${Zh.Works.continueReading} · ${lastPart.title}" else Zh.Works.startReading,
                        { onOpen(target.sourceId) },
                        Modifier.padding(top = 6.dp),
                        icon = Icons.Outlined.PlayArrow,
                        fullWidth = true,
                    )
                }
            }
        }
        itemsIndexed(groups, key = { i, _ -> "chapter:$i" }) { _, g ->
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (g.parts.size > 1) {
                    Row(Modifier.padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(g.chapter ?: work.title, Modifier.weight(1f), color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 2)
                        Caption("${Zh.Works.parts(g.parts.size)} · ${Zh.Works.chars(g.parts.sumOf { it.charCount })}")
                    }
                }
                RowGroup {
                    g.parts.forEachIndexed { i, p ->
                        if (i > 0) KDivider(inset = 16)
                        PartRow(
                            p,
                            title = if (g.parts.size > 1) Zh.Works.section(i + 1) else p.title,
                            last = p.sourceId == work.lastSourceId,
                        ) { onOpen(p.sourceId) }
                    }
                }
            }
        }
    }
}

@Composable
private fun PartRow(p: WorkPart, title: String, last: Boolean, onClick: () -> Unit) {
    val c = Kotoba.colors
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(start = 0.dp, end = Space.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The part read last: a primary bar on the leading edge.
        Box(Modifier.width(4.dp).height(44.dp).background(if (last) c.primary else androidx.compose.ui.graphics.Color.Transparent))
        Column(Modifier.weight(1f).padding(start = 12.dp, top = 10.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Body(title, color = if (last) c.primary else c.text, weight = if (last) FontWeight.SemiBold else null, maxLines = 2)
            val bits = buildList {
                add(Zh.Works.chars(p.charCount))
                val d = p.difficulty
                if (!p.ready) add(Zh.Works.notReady) else if (d != null && d.tokenCount > 0) add(Zh.Reading.coverageValue(d.coverage))
                if (last) add(Zh.Works.lastRead)
            }
            Caption(bits.joinToString(" · "), color = if (last) c.primary else c.textMuted)
        }
        val level = p.difficulty?.let { it.overallLevel ?: it.suggestedLevel }
        if (p.ready && level != null) LevelBadge(level)
    }
}

// =============================================================================================
// Import
// =============================================================================================

private data class PickedFile(val uri: String, val name: String, val size: Long?)

private fun queryFile(context: Context, uri: Uri): PickedFile {
    var name = uri.lastPathSegment ?: "work.txt"
    var size: Long? = null
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { cur ->
        if (cur.moveToFirst()) {
            cur.getColumnIndex(OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }?.let { i -> cur.getString(i)?.let { name = it } }
            cur.getColumnIndex(OpenableColumns.SIZE).takeIf { it >= 0 && !cur.isNull(it) }?.let { i -> size = cur.getLong(i) }
        }
    }
    return PickedFile(uri.toString(), name, size)
}

/** Reads at most [WORK_FILE_MAX_BYTES] + 1 bytes (enough to tell the file is too large). */
private fun readLimited(context: Context, uri: Uri): ByteArray {
    val input = context.contentResolver.openInputStream(uri) ?: error("cannot open $uri")
    return input.use { s ->
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(64 * 1024)
        while (out.size() <= WORK_FILE_MAX_BYTES) {
            val n = s.read(buf)
            if (n < 0) break
            out.write(buf, 0, n)
        }
        out.toByteArray()
    }
}

/**
 * Imports a long text as a work: a .txt file (UTF-8 / UTF-16 / Shift_JIS, ≤ 12 MB) or pasted
 * text; the server splits it into chapters and parts. Opens the table of contents when done.
 * [paste] starts in paste mode with the text handed over by the text import ([WORK_DRAFT_KEY]).
 */
@Composable
fun ImportWorkScreen(paste: Boolean) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pasteMode by rememberSaveable { mutableStateOf(paste) }
    var text by rememberSaveable(stateSaver = BoundedTextSaver) { mutableStateOf(if (paste) app.cache.get<String>(WORK_DRAFT_KEY).orEmpty() else "") }
    var title by rememberSaveable { mutableStateOf("") }
    var fileUri by rememberSaveable { mutableStateOf<String?>(null) }
    var fileName by rememberSaveable { mutableStateOf<String?>(null) }
    var fileSize by rememberSaveable { mutableStateOf<Long?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { app.cache.remove(WORK_DRAFT_KEY) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        error = null
        val f = runCatching { queryFile(context, uri) }.getOrElse { PickedFile(uri.toString(), "work.txt", null) }
        fileUri = f.uri
        fileName = f.name
        fileSize = f.size
        if (title.isBlank()) title = f.name.substringBeforeLast('.', f.name)
    }
    val fileTooLarge = (fileSize ?: 0L) > WORK_FILE_MAX_BYTES
    val textTooLong = text.length > WORK_TEXT_MAX_LENGTH
    val canSubmit = !busy && if (pasteMode) text.isNotBlank() && !textTooLong else fileUri != null && !fileTooLarge

    fun submit() {
        if (!canSubmit) return
        busy = true
        error = null
        scope.launch {
            try {
                val detail = if (pasteMode) {
                    app.core.importWorkText(text, title.trim().ifEmpty { null })
                } else {
                    val uri = Uri.parse(fileUri)
                    val bytes = withContext(Dispatchers.IO) { readLimited(context, uri) }
                    if (bytes.size > WORK_FILE_MAX_BYTES) {
                        error = Zh.Errors.forCode("work_file_too_large")
                        busy = false
                        return@launch
                    }
                    app.core.importWorkFile(bytes, fileName, title.trim().ifEmpty { null })
                }
                app.cache.put(workCacheKey(detail.work.id), detail)
                app.nav.popBackStack()
                app.nav.navigate("work/${detail.work.id}")
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                error = errorMessage(e)
                busy = false
            }
        }
    }

    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.importWork) }) { padding ->
        Column(
            Modifier.padding(padding).fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Segmented(listOf(false to Zh.Works.modeFile, true to Zh.Works.modePaste), pasteMode, { pasteMode = it; error = null }, Modifier.fillMaxWidth())
            if (!pasteMode) {
                val name = fileName
                if (name == null) {
                    KButton(Zh.Works.pickFile, { picker.launch(arrayOf("text/plain", "text/*")) }, icon = Icons.Outlined.FileUpload, fullWidth = true, size = ButtonSize.Lg, variant = ButtonVariant.Secondary, enabled = !busy)
                } else {
                    SurfaceCard {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Icon(Icons.Outlined.Description, null, tint = c.primary, modifier = Modifier.size(28.dp))
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Body(name, weight = FontWeight.Medium, maxLines = 2)
                                fileSize?.let { Caption(formatBytes(it), color = if (fileTooLarge) c.danger else c.textMuted) }
                            }
                            KButton(Zh.Works.changeFile, { picker.launch(arrayOf("text/plain", "text/*")) }, size = ButtonSize.Sm, variant = ButtonVariant.Ghost, enabled = !busy)
                        }
                        if (fileTooLarge) Caption(Zh.Errors.forCode("work_file_too_large")!!, color = c.danger)
                    }
                }
            } else {
                KTextField(
                    text, { text = it }, Modifier.heightIn(min = 220.dp), placeholder = Zh.Works.pastePlaceholder,
                    singleLine = false, minLines = 9, maxLines = 18, error = if (textTooLong) Zh.Errors.forCode("work_text_too_long") else null,
                )
                Caption("${"%,d".format(text.length)} / ${"%,d".format(WORK_TEXT_MAX_LENGTH)}", Modifier.fillMaxWidth(), align = TextAlign.End)
            }
            KTextField(title, { title = it }, label = Zh.Reading.title, placeholder = if (pasteMode) Zh.Reading.titlePlaceholder else Zh.Works.titlePlaceholder, enabled = !busy)
            Caption(Zh.Works.importHint)
            error?.let { Body(it, color = c.danger) }
            KButton(if (busy) Zh.Works.importing else Zh.Works.import, { submit() }, Modifier.padding(top = 8.dp), icon = Icons.AutoMirrored.Outlined.MenuBook, loading = busy, enabled = canSubmit, fullWidth = true, size = ButtonSize.Lg)
        }
    }
}

// =============================================================================================
// Reading position of parts (kept on the device)
// =============================================================================================

/** Scroll position of each part of a work, so a part opens where it was left. */
internal object ReadingPositions {
    private const val PREFS = "reading_positions"

    fun get(context: Context, sourceId: Long): Pair<Int, Int>? {
        val v = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(sourceId.toString(), null) ?: return null
        val (i, o) = v.split(':').mapNotNull { it.toIntOrNull() }.takeIf { it.size == 2 } ?: return null
        return i to o
    }

    fun put(context: Context, sourceId: Long, index: Int, offset: Int) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        if (index == 0 && offset == 0) prefs.edit().remove(sourceId.toString()).apply()
        else prefs.edit().putString(sourceId.toString(), "$index:$offset").apply()
    }
}
