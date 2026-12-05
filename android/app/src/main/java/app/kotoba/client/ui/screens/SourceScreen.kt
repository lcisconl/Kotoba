package app.kotoba.client.ui.screens

import android.graphics.BitmapFactory
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalContext
import app.kotoba.core.WorkDetail
import app.kotoba.core.WorkPosition
import kotlinx.coroutines.flow.collectLatest
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AddCircleOutline
import androidx.compose.material.icons.filled.School
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material.icons.outlined.School
import androidx.compose.material.icons.outlined.TextFields
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.AudioButton
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.DictionaryInfo
import app.kotoba.client.ui.components.DifficultySummary
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.PollWhile
import app.kotoba.client.ui.components.Ruby
import app.kotoba.client.ui.components.RubyWord
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.StatusChip
import app.kotoba.client.ui.components.bottomLine
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.components.rightHairline
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AddGrammar
import app.kotoba.core.AiStatus
import app.kotoba.core.sentenceSegments
import app.kotoba.core.toHiraganaText
import app.kotoba.core.AudioTarget
import app.kotoba.core.GrammarHit
import app.kotoba.core.GrammarText
import app.kotoba.core.Quad
import app.kotoba.core.Reader
import app.kotoba.core.ReaderOptions
import app.kotoba.core.ReaderParagraph
import app.kotoba.core.ReaderTextSegment
import app.kotoba.core.ReaderToken
import app.kotoba.core.ReaderUnit
import app.kotoba.core.RubySegment
import app.kotoba.core.SentenceExplanation
import app.kotoba.core.TokenLook
import app.kotoba.core.TokenTap
import app.kotoba.core.WordStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.max

private data class TokenPick(val sentence: UInt, val key: String)
private data class GrammarPick(val hits: List<GrammarHit>, val sentence: UInt?)

/** Reading view of one source (image sources: photo with overlays + a text tab). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SourceScreen(id: Long) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val settings by app.model.settings.collectAsState()
    var furigana by rememberSaveable { mutableStateOf(settings.furiganaDefault) }
    var grammarOn by rememberSaveable { mutableStateOf(settings.grammarUnderline) }
    var imageTab by rememberSaveable { mutableStateOf(true) }
    var split by rememberSaveable(stateSaver = listSaver<List<String>, String>({ it }, { it })) { mutableStateOf(listOf()) }
    var tokenPick by remember { mutableStateOf<TokenPick?>(null) }
    var grammarPick by remember { mutableStateOf<GrammarPick?>(null) }
    var panel by remember { mutableStateOf<UInt?>(null) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    var version by remember { mutableStateOf(0) }
    // A reader kept in the UI cache (opened before, or handed over by an import) shows at once and
    // is refreshed in the background (Expo: cached query data + background refetch).
    val cacheKey = "reader:$id"
    val reader = rememberAsync(id, version) { app.core.openSource(id).also { app.cache.put(cacheKey, it) } }
    val r = reader.data ?: app.cache.get<Reader>(cacheKey)
    val summary = remember(r) { r?.summary() }
    val isImage = summary?.isImage == true
    val textView = !isImage || !imageTab
    val onChanged: () -> Unit = { version++ }

    // A part of a work: previous / next part, the table of contents, and the scroll position kept
    // on the device so the part opens where it was left.
    val work = summary?.work
    val context = LocalContext.current
    val savedPosition = remember(id) { ReadingPositions.get(context, id) }
    val listState = rememberLazyListState(savedPosition?.first ?: 0, savedPosition?.second ?: 0)
    if (work != null) {
        LaunchedEffect(listState, id) {
            snapshotFlow { listState.firstVisibleItemIndex to listState.firstVisibleItemScrollOffset }
                .collectLatest { (index, offset) ->
                    delay(400)
                    ReadingPositions.put(context, id, index, offset)
                }
        }
    }
    // The table of contents, for the title of the next part (usually cached by the works screens).
    val toc = rememberAsync(work?.id) {
        work?.let { w -> app.cache.get<WorkDetail>(workCacheKey(w.id)) ?: app.core.getWork(w.id).also { app.cache.put(workCacheKey(w.id), it) } }
    }
    val nextTitle = work?.nextSourceId?.let { n -> toc.data?.parts?.firstOrNull { it.sourceId == n }?.title }
    /** Replaces this reader with another part (back still leads to where the reading started). */
    fun openPart(target: Long) {
        val current = app.nav.currentBackStackEntry?.destination?.id
        app.nav.navigate("source/$target") { if (current != null) popUpTo(current) { inclusive = true } }
    }
    /** Back to the table of contents when the reading started there, else opens it. */
    fun openToc(workId: Long) {
        val prev = app.nav.previousBackStackEntry
        if (prev?.destination?.route == "work/{id}" && prev.arguments?.getLong("id") == workId) app.nav.popBackStack()
        else app.nav.navigate("work/$workId")
    }

    Scaffold(
        containerColor = c.background,
        topBar = {
            BackTopBar(summary?.title?.ifBlank { null } ?: Zh.Screens.source) {
                if (textView) {
                    IconButton({ grammarOn = !grammarOn }) {
                        Icon(if (grammarOn) Icons.Filled.School else Icons.Outlined.School, if (grammarOn) Zh.Grammar.toggleOff else Zh.Grammar.toggleOn, tint = if (grammarOn) c.primary else c.textSecondary)
                    }
                    IconButton({ furigana = !furigana }) {
                        Icon(if (furigana) Icons.Filled.TextFields else Icons.Outlined.TextFields, if (furigana) Zh.Reading.furiganaOff else Zh.Reading.furiganaOn, tint = if (furigana) c.primary else c.textSecondary)
                    }
                }
                if (work != null) {
                    IconButton({ openToc(work.id) }) { Icon(Icons.AutoMirrored.Outlined.List, Zh.Works.toc, tint = c.textSecondary) }
                }
                // A part is deleted with its work (table of contents), not on its own.
                if (summary?.sourceId != null && work == null) {
                    IconButton({
                        confirm = ConfirmRequest("${Zh.Reading.deleteSource}「${summary.title ?: ""}」？", Zh.Reading.deleteSourceConfirm, Zh.Common.delete, true) {
                            scope.launch {
                                try {
                                    app.core.deleteSource(id)
                                    app.nav.popBackStack()
                                } catch (e: Exception) {
                                    app.toast(errorMessage(e))
                                }
                            }
                        }
                    }) { Icon(Icons.Outlined.Delete, Zh.Reading.deleteSource) }
                }
            }
        },
        bottomBar = {
            if (work != null) {
                PartNavBar(
                    work,
                    onPrev = work.prevSourceId?.let { prev -> { openPart(prev) } },
                    onToc = { openToc(work.id) },
                    onNext = work.nextSourceId?.let { next -> { openPart(next) } },
                )
            }
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            when {
                r == null && reader.error != null -> ErrorView(reader.error!!, { reader.reload() })
                r == null -> LoadingView()
                // An image source always shows its photo and tabs, even when OCR found no text.
                !isImage && summary?.isEmpty == true -> EmptyState("没有可显示的文本", icon = Icons.Outlined.Description)
                else -> Column(Modifier.fillMaxSize()) {
                    if (isImage) {
                        Segmented(listOf(true to "图片", false to "文本"), imageTab, { imageTab = it }, Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = 10.dp))
                    }
                    if (isImage && imageTab) {
                        ImageAnalysisView(r, id, settings.myLevel, tokenPick?.key) { si, key -> tokenPick = TokenPick(si, key) }
                    } else {
                        ReadingView(
                            r, ReaderOptions(settings.myLevel, furigana, grammarOn, split), tokenPick?.key,
                            onToken = { token -> tokenPick = TokenPick(token.sentenceIndex, token.key) },
                            onGrammar = { token -> grammarPick = GrammarPick(runCatching { r.hitsAt(token.sentenceIndex, token.key, false) }.getOrDefault(emptyList()), token.sentenceIndex) },
                            onSentence = { panel = it },
                            onSplit = { key -> split = if (key in split) split - key else split + key },
                            listState = listState,
                            header = work?.let { w -> { PartHeader(w) { openToc(w.id) } } },
                            footer = work?.let { w ->
                                { PartFooter(w, nextTitle, onNext = { w.nextSourceId?.let(::openPart) }, onToc = { openToc(w.id) }) }
                            },
                        )
                    }
                }
            }
        }
    }

    if (r != null) {
        tokenPick?.let { pick ->
            TokenSheet(
                r, pick, onClose = { tokenPick = null }, onChanged = onChanged,
                onGrammar = { hits -> tokenPick = null; grammarPick = GrammarPick(hits, pick.sentence) },
                onSentence = { tokenPick = null; panel = pick.sentence },
            )
        }
        panel?.let { si ->
            SentencePanel(r, si, onClose = { panel = null }) { hits -> panel = null; grammarPick = GrammarPick(hits, si) }
        }
        grammarPick?.let { pick -> GrammarSheet(r, pick, onClose = { grammarPick = null }, onChanged = onChanged) }
    }
    ConfirmHost(confirm) { confirm = null }
}

// =============================================================================================
// Reading view
// =============================================================================================

@Composable
private fun ReadingView(
    reader: Reader,
    options: ReaderOptions,
    selectedKey: String?,
    onToken: (ReaderToken) -> Unit,
    onGrammar: (ReaderToken) -> Unit,
    onSentence: (UInt) -> Unit,
    onSplit: (String) -> Unit,
    listState: LazyListState = rememberLazyListState(),
    header: (@Composable () -> Unit)? = null,
    footer: (@Composable () -> Unit)? = null,
) {
    val doc = remember(reader, options) { reader.document(options) }
    val summary = remember(reader) { reader.summary() }
    LazyColumn(Modifier.fillMaxSize(), listState, contentPadding = PaddingValues(start = Space.lg, end = Space.lg, bottom = 48.dp)) {
        item {
            Column(Modifier.padding(top = Space.lg, bottom = 4.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                header?.invoke()
                summary.title?.takeIf { it.isNotBlank() }?.let { Heading(it) }
                reader.difficulty()?.let { DifficultySummary(it) }
                if (summary.hasCompounds) Caption("长按可拆分复合词")
            }
        }
        items(doc.paragraphs, key = { it.key }) { p ->
            Paragraph(p, doc.reserveRubySpace, options.showFurigana, selectedKey, onToken, onGrammar, onSentence, onSplit)
        }
        if (footer != null) item(key = "footer") { footer() }
    }
}

// =============================================================================================
// Parts of a work: breadcrumb, end-of-part navigation, bottom bar
// =============================================================================================

/** "魔法使いの夜 · 第三章" above the part title; opens the table of contents. */
@Composable
private fun PartHeader(work: WorkPosition, onToc: () -> Unit) {
    val c = Kotoba.colors
    Row(
        Modifier.clip(RoundedCornerShape(6.dp)).clickable(onClick = onToc).padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(Icons.AutoMirrored.Outlined.List, null, tint = c.primary, modifier = Modifier.size(16.dp))
        Caption(listOfNotNull(work.title, work.chapter?.takeIf { it != work.title }).joinToString(" · "), color = c.primary, maxLines = 1)
        Caption(Zh.Works.partOf(work.index + 1, work.count))
    }
}

/** End of a part: a large "下一节" with the next title, or the end of the work. */
@Composable
private fun PartFooter(work: WorkPosition, nextTitle: String?, onNext: () -> Unit, onToc: () -> Unit) {
    val c = Kotoba.colors
    Column(Modifier.fillMaxWidth().padding(top = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        KDivider()
        if (work.nextSourceId != null) {
            KButton(Zh.Works.next, onNext, Modifier.padding(top = 6.dp), icon = Icons.AutoMirrored.Filled.ArrowForward, fullWidth = true, size = ButtonSize.Lg)
            nextTitle?.let { Caption(Zh.Works.nextTitle(it), Modifier.fillMaxWidth(), align = TextAlign.Center, maxLines = 2) }
        } else {
            Caption(Zh.Works.theEnd, Modifier.fillMaxWidth().padding(top = 6.dp), align = TextAlign.Center, color = c.textSecondary)
            KButton(Zh.Works.toc, onToc, icon = Icons.AutoMirrored.Outlined.List, variant = ButtonVariant.Secondary, fullWidth = true)
        }
    }
}

/** ‹ 上一节 | 第 12 / 130 节 (目录) | 下一节 › */
@Composable
private fun PartNavBar(work: WorkPosition, onPrev: (() -> Unit)?, onToc: () -> Unit, onNext: (() -> Unit)?) {
    val c = Kotoba.colors
    Column(Modifier.fillMaxWidth().background(c.surface).navigationBarsPadding()) {
        KDivider()
        Row(Modifier.fillMaxWidth().height(52.dp), verticalAlignment = Alignment.CenterVertically) {
            PartNavButton(Zh.Works.prev, Icons.AutoMirrored.Filled.KeyboardArrowLeft, leading = true, onClick = onPrev, modifier = Modifier.weight(1f))
            Column(
                Modifier.weight(1.3f).fillMaxHeight().clickable(onClick = onToc).semantics { contentDescription = Zh.Works.toc },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(Zh.Works.partOf(work.index + 1, work.count), color = c.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                work.chapter?.let { Caption(it, maxLines = 1) }
            }
            PartNavButton(Zh.Works.next, Icons.AutoMirrored.Filled.KeyboardArrowRight, leading = false, onClick = onNext, modifier = Modifier.weight(1f))
        }
    }
}

@Composable
private fun PartNavButton(label: String, icon: androidx.compose.ui.graphics.vector.ImageVector, leading: Boolean, onClick: (() -> Unit)?, modifier: Modifier) {
    val c = Kotoba.colors
    val color = if (onClick != null) c.primary else c.textMuted.copy(alpha = 0.5f)
    Row(
        modifier.fillMaxHeight().clickable(enabled = onClick != null) { onClick?.invoke() },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (leading) Icon(icon, null, tint = color, modifier = Modifier.size(22.dp))
        Text(label, color = color, fontSize = 15.sp, fontWeight = FontWeight.Medium)
        if (!leading) Icon(icon, null, tint = color, modifier = Modifier.size(22.dp))
    }
}

/** The article difficulty for the summary block (from the analysis the reader holds). */
private fun Reader.difficulty() = runCatching { summary() }.getOrNull()?.let { s ->
    app.kotoba.core.ArticleDifficulty(
        coverage = s.coverage, tokenCount = s.tokenCount, distribution = s.distribution, suggestedLevel = s.wordLevel,
        grammarCount = s.grammarCount, grammarDistribution = null, grammarSuggestedLevel = s.grammarLevel, overallLevel = s.overallLevel,
    )
}

@Composable
private fun Paragraph(
    p: ReaderParagraph,
    reserve: Boolean,
    furigana: Boolean,
    selectedKey: String?,
    onToken: (ReaderToken) -> Unit,
    onGrammar: (ReaderToken) -> Unit,
    onSentence: (UInt) -> Unit,
    onSplit: (String) -> Unit,
) {
    val c = Kotoba.colors
    // Kinsoku: a unit flagged noBreakBefore stays on the line of the unit before it, so units are
    // grouped and the FlowRow only wraps between groups.
    val groups = remember(p) {
        val out = mutableListOf<MutableList<ReaderUnit>>()
        p.sentences.forEach { s ->
            s.units.forEach { u ->
                val glued = when (u) {
                    is ReaderUnit.Gap -> u.noBreakBefore
                    is ReaderUnit.Token -> u.token.noBreakBefore
                    is ReaderUnit.GrammarChip -> false
                }
                if (glued && out.isNotEmpty()) out.last().add(u) else out.add(mutableListOf(u))
            }
        }
        out
    }
    FlowRow(Modifier.fillMaxWidth().padding(top = if (p.continued) 0.dp else 14.dp), itemVerticalAlignment = Alignment.Bottom) {
        groups.forEach { group ->
            Row(verticalAlignment = Alignment.Bottom) {
                group.forEach { u ->
                    when (u) {
                        is ReaderUnit.Gap -> Ruby(listOf(RubySegment(u.text, null)), showFurigana = false, reserve = reserve)
                        is ReaderUnit.Token -> TokenChunk(u.token, reserve, furigana, u.token.key == selectedKey, onToken, onGrammar, onSplit)
                        is ReaderUnit.GrammarChip -> Box(
                            Modifier.padding(start = 3.dp, bottom = 4.dp).clip(RoundedCornerShape(8.dp)).border(0.5.dp, c.primary, RoundedCornerShape(8.dp))
                                .clickable { onSentence(u.chip.sentenceIndex) }.padding(horizontal = 5.dp)
                                .semantics { contentDescription = u.chip.accessibilityLabel },
                        ) { Text(u.chip.label, color = c.primary, fontSize = 11.sp, lineHeight = 16.sp) }
                    }
                }
            }
        }
    }
}

@Composable
private fun TokenChunk(
    t: ReaderToken,
    reserve: Boolean,
    furigana: Boolean,
    selected: Boolean,
    onToken: (ReaderToken) -> Unit,
    onGrammar: (ReaderToken) -> Unit,
    onSplit: (String) -> Unit,
) {
    val c = Kotoba.colors
    val tok = c.token
    val textColor = when (t.look) {
        TokenLook.NEW -> tok.newText
        TokenLook.LEARNING -> tok.learningText
        else -> c.text
    }
    val shape = RoundedCornerShape(4.dp)
    var mod: Modifier = Modifier.padding(horizontal = 0.5.dp)
    // Expo: a selected / pressed chunk replaces the look background with pressedBg (the dark-mode
    // colours are translucent, so stacking them would darken the chunk).
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val highlight = selected || (pressed && t.tap != TokenTap.INERT)
    if (t.clickable) {
        val bg = when {
            highlight -> tok.pressedBg
            t.look == TokenLook.NEW -> tok.newBg
            t.look == TokenLook.NEW_FAINT -> tok.newFaintBg
            t.look == TokenLook.LEARNING -> tok.learningBg
            else -> null
        }
        if (bg != null) mod = mod.background(bg, shape)
        mod = when (t.look) {
            TokenLook.NEW_FAINT -> mod.bottomLine(tok.newFaintUnderline, 1.dp)
            TokenLook.LEARNING -> mod.bottomLine(tok.learningUnderline, 2.dp)
            else -> mod
        }
        if (t.splitPart) mod = mod.rightHairline(c.border)
    } else if (highlight) {
        mod = mod.background(tok.pressedBg, shape)
    }
    mod = when (t.tap) {
        TokenTap.WORD -> mod.combinedClickable(
            interactionSource = interaction, indication = null,
            // The core's hint ("长按拆分复合词") as the long-press action label.
            onLongClickLabel = if (t.compoundKey != null) t.accessibilityHint else null,
            onLongClick = t.compoundKey?.let { k -> { onSplit(k) } },
        ) { onToken(t) }
        TokenTap.GRAMMAR -> mod.clickable(interactionSource = interaction, indication = null) { onGrammar(t) }
        TokenTap.INERT -> mod
    }
    mod = mod.semantics { contentDescription = t.accessibilityLabel }
    Row(mod, verticalAlignment = Alignment.Bottom) {
        t.pieces.forEach { piece ->
            val u = piece.underline
            Ruby(
                piece.segments,
                if (u != null) Modifier.bottomLine(c.level(u.level), 2.dp, u.dashed) else Modifier,
                showFurigana = furigana, reserve = reserve, color = textColor,
            )
        }
    }
}

// =============================================================================================
// Image view
// =============================================================================================

private val ZOOMS = listOf(1f, 1.5f, 2f, 3f)

private fun Quad.points() = listOf(topLeft, topRight, bottomRight, bottomLeft).map { Offset(it.x.toFloat(), it.y.toFloat()) }

private fun inside(p: Offset, poly: List<Offset>): Boolean {
    var hit = false
    var j = poly.size - 1
    for (i in poly.indices) {
        val a = poly[i]
        val b = poly[j]
        if ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) hit = !hit
        j = i
    }
    return hit
}

@Composable
private fun ImageAnalysisView(reader: Reader, sourceId: Long, myLevel: app.kotoba.core.JlptLevel?, selectedKey: String?, onToken: (UInt, String) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val layer = remember(reader, myLevel) { reader.imageLayer(myLevel) }
    // Expo useAuthedImageSource: loading / error / data (an error shows ErrorView, not a spinner).
    val image = rememberAsync(sourceId) {
        val path = app.core.sourceImage(sourceId)
        withContext(Dispatchers.IO) {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, bounds)
            var sample = 1
            while (max(bounds.outWidth, bounds.outHeight) / sample > 3000) sample *= 2
            BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
                ?: throw IllegalStateException("cannot decode image")
        }
    }
    val bitmap = image.data
    var zoom by remember { mutableStateOf(0) }
    if (layer == null || layer.width <= 0 || layer.height <= 0) {
        EmptyState("图片数据不可用")
        return
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val density = LocalDensity.current
        val widthPx = with(density) { maxWidth.toPx() } * ZOOMS[zoom]
        val scale = widthPx / layer.width
        val heightPx = layer.height * scale
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 72.dp)) {
            Box(Modifier.horizontalScroll(rememberScrollState(), enabled = zoom > 0)) {
            Box(Modifier.size(with(density) { widthPx.toDp() }, with(density) { heightPx.toDp() })) {
                bitmap?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds) }
                if (image.loading && bitmap == null) CircularProgressIndicator(Modifier.align(Alignment.Center), color = c.primary)
                Canvas(
                    Modifier.fillMaxSize().pointerInput(layer, scale) {
                        detectTapGestures { pos ->
                            val p = Offset(pos.x / scale, pos.y / scale)
                            layer.overlays.firstOrNull { o -> o.quads.any { inside(p, it.points()) } }?.let { onToken(it.sentenceIndex, it.tokenKey) }
                        }
                    },
                ) {
                    layer.overlays.forEach { o ->
                        val fill = when (o.look) {
                            TokenLook.NEW -> c.token.newOverlay
                            TokenLook.NEW_FAINT -> c.token.newFaintOverlay
                            TokenLook.LEARNING -> c.token.learningOverlay
                            TokenLook.PLAIN -> Color(0x03000000)
                        }
                        o.quads.forEach { q ->
                            val pts = q.points().map { Offset(it.x * scale, it.y * scale) }
                            val path = Path().apply { moveTo(pts[0].x, pts[0].y); pts.drop(1).forEach { lineTo(it.x, it.y) }; close() }
                            if (o.tokenKey == selectedKey) {
                                // Expo: pressedBg at 0.55 opacity plus the outline.
                                drawPath(path, c.token.pressedBg, alpha = 0.55f)
                                drawPath(path, c.token.overlayStroke, style = Stroke(width = 1.5.dp.toPx()))
                            } else {
                                drawPath(path, fill)
                            }
                        }
                    }
                }
            }
            }
            image.error?.let { ErrorView(it, { image.reload() }) }
            Caption("点击高亮的词查看释义，「文本」页可以逐句阅读。", Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp))
        }
        // Expo zoom pill: − | 1.5× | +
        Row(
            Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = 16.dp)
                .clip(RoundedCornerShape(24.dp)).background(c.surface).border(0.5.dp, c.border, RoundedCornerShape(24.dp)).padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ZoomButton(Icons.Outlined.Remove, "缩小", zoom > 0) { zoom-- }
            val z = ZOOMS[zoom]
            Text(if (z % 1f == 0f) "${z.toInt()}×" else "${z}×", Modifier.widthIn(min = 32.dp), color = c.textSecondary, fontSize = 13.sp, textAlign = TextAlign.Center)
            ZoomButton(Icons.Filled.Add, "放大", zoom < ZOOMS.size - 1) { zoom++ }
        }
    }
}

@Composable
private fun ZoomButton(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, enabled: Boolean, onClick: () -> Unit) {
    val c = Kotoba.colors
    Box(Modifier.size(44.dp).clip(RoundedCornerShape(22.dp)).clickable(enabled = enabled, role = Role.Button, onClick = onClick).semantics { contentDescription = label }, Alignment.Center) {
        Icon(icon, null, tint = if (enabled) c.text else c.textMuted, modifier = Modifier.size(20.dp))
    }
}

// =============================================================================================
// Sheets
// =============================================================================================

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Sheet(onClose: () -> Unit, content: @Composable () -> Unit) {
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(), containerColor = Kotoba.colors.surface) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Space.lg).padding(bottom = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            content()
        }
    }
}

/** Status buttons of the word / grammar sheets. */
@Composable
private fun StatusActions(
    status: WordStatus,
    busy: WordStatus?,
    addLabel: String,
    detailLabel: String,
    onAdd: (WordStatus) -> Unit,
    onChange: (WordStatus) -> Unit,
    onDetail: () -> Unit,
) {
    val c = Kotoba.colors
    if (status == WordStatus.NEW) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            KButton(addLabel, { onAdd(WordStatus.LEARNING) }, Modifier.weight(1f), icon = Icons.Filled.AddCircleOutline, loading = busy == WordStatus.LEARNING, enabled = busy == null)
            KButton(Zh.status(WordStatus.KNOWN), { onAdd(WordStatus.KNOWN) }, variant = ButtonVariant.Secondary, loading = busy == WordStatus.KNOWN, enabled = busy == null)
            KButton(Zh.status(WordStatus.IGNORED), { onAdd(WordStatus.IGNORED) }, variant = ButtonVariant.Ghost, loading = busy == WordStatus.IGNORED, enabled = busy == null)
        }
    } else {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            listOf(WordStatus.LEARNING, WordStatus.KNOWN, WordStatus.IGNORED).forEach { s ->
                StatusChip(s, selected = status == s, onClick = { onChange(s) }, md = true)
            }
            if (busy != null) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
            KButton(detailLabel, onDetail, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
        }
    }
}

@Composable
private fun TokenSheet(reader: Reader, pick: TokenPick, onClose: () -> Unit, onChanged: () -> Unit, onGrammar: (List<GrammarHit>) -> Unit, onSentence: () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val token = remember(pick) { runCatching { reader.token(pick.sentence, pick.key) }.getOrNull() }
    if (token == null) {
        onClose()
        return
    }
    val lemma = token.lemma?.ifEmpty { null } ?: token.text
    val reading = token.reading ?: toHiraganaText(token.text)
    var generate by remember(pick) { mutableStateOf(false) }
    var local by remember(pick) { mutableStateOf<Pair<WordStatus, Long?>?>(null) }
    var busy by remember(pick) { mutableStateOf<WordStatus?>(null) }
    var error by remember(pick) { mutableStateOf<String?>(null) }
    val intervals = remember { app.core.pollIntervals() }
    val lookup = rememberAsync(pick, generate) { app.core.lookupToken(reader, pick.sentence, pick.key, generate) }
    // Keep polling for as long as the gloss stays pending (Expo refetchInterval).
    PollWhile(lookup.data?.aiGlossPending == true, intervals.aiGlossMs.toLong()) { lookup.reload() }
    val status = local?.first ?: token.status
    val wordId = local?.second ?: token.wordId
    val grammarHere = remember(pick) { runCatching { reader.hitsAt(pick.sentence, pick.key, true) }.getOrDefault(emptyList()) }

    Sheet(onClose) {
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f)) {
                RubyWord(lemma, reading, fontSize = 30.sp, weight = FontWeight.SemiBold)
                if (token.text != lemma) Caption(token.text)
            }
            AudioButton(if (wordId != null) AudioTarget.Word(wordId, lemma, reading) else AudioTarget.Text(lemma, reading, null))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            Text(listOfNotNull(Zh.pos(token.pos), Zh.verbClass(token.verbClass), if (token.suru) "可接する" else null, if (token.proper) "专有名词" else null).joinToString(" · "), color = c.textSecondary, fontSize = 14.sp)
            LevelBadge(token.level, estimated = token.levelEstimated, showUnknown = true)
            StatusChip(status)
        }
        StatusActions(
            status, busy, Zh.Token.addToLibrary, Zh.Token.openDetail,
            onAdd = { target ->
                busy = target; error = null
                scope.launch {
                    try {
                        val jm = lookup.data?.entries?.firstOrNull()?.jmdictId
                        val w = app.core.addTokenWord(reader, pick.sentence, pick.key, target, jm)
                        local = w.status to w.id
                        onChanged()
                    } catch (e: Exception) {
                        error = errorMessage(e)
                    } finally {
                        busy = null
                    }
                }
            },
            onChange = { next ->
                val id = wordId ?: return@StatusActions
                if (next == status) return@StatusActions
                busy = next; error = null
                scope.launch {
                    try {
                        val w = app.core.setWordStatus(id, next)
                        local = w.status to w.id
                        onChanged()
                    } catch (e: Exception) {
                        error = errorMessage(e)
                    } finally {
                        busy = null
                    }
                }
            },
            onDetail = { wordId?.let { onClose(); app.nav.navigate("word/$it") } },
        )
        error?.let { Caption(it, color = c.danger) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            Text(Zh.Grammar.grammar, color = c.textSecondary, fontSize = 14.sp)
            grammarHere.forEach { h -> KChip(h.pattern, false, { onGrammar(listOf(h)) }, color = c.level(h.level)) }
            KButton(Zh.Grammar.panelTitle, onSentence, variant = ButtonVariant.Ghost, size = ButtonSize.Sm, icon = Icons.AutoMirrored.Outlined.List)
        }
        val data = lookup.data
        when {
            data == null && lookup.error != null -> Column(Modifier.fillMaxWidth().padding(vertical = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Body(errorMessage(lookup.error!!), color = c.danger)
                KButton(Zh.Common.retry, { lookup.reload() }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
            }
            data == null -> Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), Alignment.Center) { CircularProgressIndicator() }
            else -> {
                DictionaryInfo(data)
                val noChinese = data.aiGloss == null && !data.aiGlossPending && data.entries.none { e -> e.senses.any { it.zh.isNotEmpty() } || e.wiktionaryZh.isNotEmpty() }
                if (noChinese && token.proper && !generate) KButton(Zh.Token.generateAi, { generate = true }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
            }
        }
    }
}

/** A sentence with the hit segments underlined in [color]. */
@Composable
fun HighlightedSentence(segments: List<ReaderTextSegment>, color: Color, fontSize: Int = 16) {
    val c = Kotoba.colors
    Text(
        buildAnnotatedString {
            segments.forEach { s ->
                if (s.hit) withStyle(SpanStyle(color = color, fontWeight = FontWeight.SemiBold, textDecoration = TextDecoration.Underline)) { append(s.text) }
                else append(s.text)
            }
        },
        color = c.text, fontSize = fontSize.sp, lineHeight = (fontSize * 1.5).sp,
    )
}

/** Labelled grammar text: AI Chinese when available (English on demand), else English. */
@Composable
fun GrammarTextBlock(label: String, text: GrammarText, pending: Boolean, collapsible: Boolean = false) {
    val c = Kotoba.colors
    val main = text.zh ?: text.en ?: return
    var showEnglish by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(!collapsible) }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, Modifier.weight(1f), color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            if (text.zh != null) Caption(Zh.Grammar.aiTranslated) else if (pending) Caption(Zh.Grammar.translating)
        }
        Body(main, if (!expanded) Modifier.clickable { expanded = true } else Modifier, maxLines = if (expanded) Int.MAX_VALUE else 3)
        if (text.zh != null && text.en != null) {
            Caption(if (showEnglish) Zh.Grammar.hideEnglish else Zh.Grammar.showEnglish, Modifier.clickable { showEnglish = !showEnglish }, color = c.primary)
            if (showEnglish) Caption(text.en!!, color = c.textSecondary)
        }
    }
}

@Composable
private fun GrammarSheet(reader: Reader, pick: GrammarPick, onClose: () -> Unit, onChanged: () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var index by remember(pick) { mutableStateOf(0) }
    val hit = pick.hits.getOrNull(index.coerceAtMost(pick.hits.size - 1))
    if (hit == null) {
        onClose()
        return
    }
    var local by remember(pick, index) { mutableStateOf<Pair<WordStatus, Long>?>(null) }
    var busy by remember(pick, index) { mutableStateOf<WordStatus?>(null) }
    var error by remember(pick, index) { mutableStateOf<String?>(null) }
    val detail = rememberAsync(hit.grammarId) { app.core.grammarDetail(hit.grammarId) }
    val intervals = remember { app.core.pollIntervals() }
    PollWhile(detail.data?.point?.zhPending == true, intervals.grammarZhMs.toLong()) { detail.reload() }
    val status = local?.first ?: detail.data?.mine?.status ?: hit.status
    val userGrammarId = local?.second ?: detail.data?.mine?.id ?: hit.userGrammarId
    val sentenceSegments = remember(pick, hit) { pick.sentence?.let { runCatching { reader.grammarSentenceSegments(it, hit.grammarId) }.getOrNull() } ?: emptyList() }

    Sheet(onClose) {
        if (pick.hits.size > 1) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                pick.hits.forEachIndexed { i, h -> KChip(h.pattern, i == index, { index = i }) }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Heading(hit.pattern, Modifier.weight(1f), size = 24)
            LevelBadge(hit.level, large = true)
        }
        detail.data?.point?.romaji?.let { Caption(it) }
        StatusActions(
            status, busy, Zh.Grammar.add, Zh.Grammar.detail,
            onAdd = { target ->
                val si = pick.sentence
                busy = target; error = null
                scope.launch {
                    try {
                        val row = if (si != null) app.core.addReaderGrammar(reader, si, hit.grammarId, target)
                        else app.core.addGrammar(hit.grammarId, AddGrammar(null, null)).let {
                            if (target != WordStatus.LEARNING) app.core.setGrammarStatus(it.id, target) else it
                        }
                        local = row.status to row.id
                        onChanged()
                    } catch (e: Exception) {
                        error = errorMessage(e)
                    } finally {
                        busy = null
                    }
                }
            },
            onChange = { next ->
                val id = userGrammarId ?: return@StatusActions
                if (next == status) return@StatusActions
                busy = next; error = null
                scope.launch {
                    try {
                        val row = app.core.setGrammarStatus(id, next)
                        local = row.status to row.id
                        onChanged()
                    } catch (e: Exception) {
                        error = errorMessage(e)
                    } finally {
                        busy = null
                    }
                }
            },
            onDetail = { onClose(); app.nav.navigate("grammar/${hit.grammarId}") },
        )
        error?.let { Caption(it, color = c.danger) }
        if (sentenceSegments.isNotEmpty()) {
            Text(Zh.Grammar.thisSentence, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            HighlightedSentence(sentenceSegments, c.level(hit.level))
        }
        val point = detail.data?.point
        when {
            point == null && detail.error != null -> Column(Modifier.fillMaxWidth().padding(vertical = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Body(errorMessage(detail.error!!), color = c.danger)
                KButton(Zh.Common.retry, { detail.reload() }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
            }
            point == null -> Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), Alignment.Center) { CircularProgressIndicator() }
            else -> {
                GrammarTextBlock(Zh.Grammar.meaning, point.meaning, point.zhPending)
                GrammarTextBlock(Zh.Grammar.formation, point.formation, point.zhPending)
                GrammarTextBlock(Zh.Grammar.explanation, point.explanation, point.zhPending, collapsible = true)
                if (point.examples.isNotEmpty()) {
                    Text(Zh.Grammar.examples, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    point.examples.take(3).forEach { e ->
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            HighlightedSentence(sentenceSegments(e.ja, e.spans), c.level(point.level))
                            e.en?.let { Caption(it) }
                        }
                    }
                }
                Caption(Zh.Grammar.attribution)
            }
        }
    }
}

@Composable
private fun SentencePanel(reader: Reader, sentence: UInt, onClose: () -> Unit, onPick: (List<GrammarHit>) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val panel = remember(sentence) { runCatching { reader.sentencePanel(sentence) }.getOrNull() }
    if (panel == null) {
        onClose()
        return
    }
    var ask by remember(sentence) { mutableStateOf(false) }
    var attempt by remember(sentence) { mutableStateOf(0) }
    val intervals = remember { app.core.pollIntervals() }
    var result by remember(sentence) { mutableStateOf<SentenceExplanation?>(null) }
    var error by remember(sentence) { mutableStateOf<String?>(null) }
    LaunchedEffect(ask, attempt) {
        if (!ask || panel.explainTooLong) return@LaunchedEffect
        result = null; error = null
        try {
            while (true) {
                val r = app.core.explainSentence(panel.explainText)
                result = r
                if (r.status != AiStatus.PENDING) break
                delay(intervals.explainMs.toLong())
            }
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            error = errorMessage(e)
        }
    }

    Sheet(onClose) {
        Text(Zh.Grammar.panelTitle, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
        HighlightedSentence(panel.segments, c.primary, fontSize = 20)
        if (panel.hits.isNotEmpty()) {
            Column {
                panel.hits.forEach { h ->
                    Row(
                        Modifier.fillMaxWidth().clickable { onPick(listOf(h)) }.padding(vertical = 10.dp, horizontal = 4.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        LevelBadge(h.level)
                        Body(h.pattern, Modifier.weight(1f), weight = FontWeight.SemiBold)
                        StatusChip(h.status)
                    }
                    KDivider()
                }
            }
        } else {
            Column(Modifier.padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Body(Zh.Grammar.none, color = c.textSecondary)
                Caption(Zh.Grammar.noneHint)
            }
        }
        if (!ask) KButton(Zh.Grammar.aiExplain, { ask = true }, variant = ButtonVariant.Secondary, icon = Icons.Outlined.AutoAwesome, enabled = !panel.explainTooLong)
        if (panel.explainTooLong) Caption(Zh.Grammar.tooLong(panel.explainMaxLength.toInt()))
        if (ask && !panel.explainTooLong) {
            val data = result
            when {
                error != null || data?.status == AiStatus.FAILED -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Body("${Zh.Grammar.aiFailed}${(data?.error ?: error)?.let { "：$it" } ?: ""}", Modifier.weight(1f), color = c.danger)
                    KButton(Zh.Common.retry, { attempt++ }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                }
                data == null || data.status == AiStatus.PENDING -> Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                    Caption(Zh.Grammar.aiExplaining, Modifier.weight(1f))
                }
                else -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    data.translation?.let {
                        Text(Zh.Grammar.aiTranslation, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Body(it)
                    }
                    Text(Zh.Grammar.aiPoints, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    if (data.points.isEmpty()) Caption(Zh.Grammar.aiNoPoints)
                    data.points.forEach { p ->
                        Column(
                            Modifier.fillMaxWidth().clickable {
                                runCatching { reader.aiPointHit(sentence, p.grammarId, p.level, p.pattern) }.getOrNull()?.let { onPick(listOf(it)) }
                            }.padding(vertical = 8.dp, horizontal = 4.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                LevelBadge(p.level)
                                Body(p.pattern, weight = FontWeight.SemiBold)
                            }
                            Caption(p.note, color = c.textSecondary)
                        }
                        KDivider()
                    }
                    Caption(Zh.Grammar.aiTranslated)
                }
            }
        }
        Spacer(Modifier.height(4.dp))
    }
}
