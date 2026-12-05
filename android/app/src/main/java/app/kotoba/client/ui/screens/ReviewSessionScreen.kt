package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Undo
import androidx.compose.material.icons.automirrored.outlined.VolumeOff
import androidx.compose.material.icons.automirrored.outlined.VolumeUp
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material.icons.outlined.DoneAll
import androidx.compose.material.icons.outlined.TextFields
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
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
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Ruby
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AudioTarget
import app.kotoba.core.CardFace
import app.kotoba.core.CardType
import app.kotoba.core.FaceSentence
import app.kotoba.core.GrammarFace
import app.kotoba.core.ReaderTextSegment
import app.kotoba.core.ReviewRating
import app.kotoba.core.ReviewSession
import app.kotoba.core.ReviewSessionSnapshot
import app.kotoba.core.ReviewSessionStatus
import app.kotoba.core.SyncOutcome
import app.kotoba.core.UndoOutcome
import app.kotoba.core.WordFace
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private const val AUTOPLAY_PREF = "review.autoplay"

/** The review session: card faces, reveal, rating buttons with intervals, undo, summary. */
@Composable
fun ReviewSessionScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    var session by remember { mutableStateOf<ReviewSession?>(null) }
    var snap by remember { mutableStateOf<ReviewSessionSnapshot?>(null) }
    var error by remember { mutableStateOf<Throwable?>(null) }
    var revealed by remember { mutableStateOf(false) }
    var furigana by remember { mutableStateOf(false) }
    var autoplay by remember { mutableStateOf(true) }
    var busy by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { autoplay = app.core.getPref(AUTOPLAY_PREF) != "false" }
    LaunchedEffect(attempt) {
        error = null
        snap = null
        try {
            val s = app.core.startReview(app.core.reviewFilter())
            session = s
            snap = s.snapshot()
        } catch (e: Exception) {
            error = e
        }
    }
    DisposableEffect(Unit) { onDispose { app.model.syncNow() } }

    val current = snap?.card
    LaunchedEffect(current?.id, current?.reps, current?.state) { revealed = false }
    // Listening cards play on show; other word cards play when the answer is revealed.
    val face = snap?.face
    LaunchedEffect(current?.id, current?.reps, revealed, autoplay) {
        if (!autoplay || face !is CardFace.Word) return@LaunchedEffect
        val w = face.face
        val play = if (w.cardType == CardType.LISTENING) !revealed else revealed
        if (play) app.audio.play(AudioTarget.Word(w.wordId, w.lemma, w.reading))
    }

    fun rate(r: ReviewRating) {
        val s = session ?: return
        val card = snap?.card ?: return
        if (busy) return
        busy = true
        scope.launch {
            try {
                snap = s.rate(card.id, r)
            } catch (e: Exception) {
                app.toast("${Zh.Session.error}：${errorMessage(e)}")
            } finally {
                busy = false
            }
        }
    }

    fun undo() {
        val s = session ?: return
        scope.launch {
            try {
                val r = s.undo()
                snap = r.snapshot
                if (r.outcome == UndoOutcome.SYNCED) app.toast(Zh.Session.undoFailed)
                if (r.outcome == UndoOutcome.OK) revealed = false
            } catch (e: Exception) {
                app.toast(errorMessage(e))
            }
        }
    }

    val s = snap
    val done = s?.stats?.reviewed ?: 0
    val left = s?.remaining?.let { it.fresh + it.learning + it.review } ?: 0
    val active = s != null && s.status == ReviewSessionStatus.ACTIVE && face != null
    Scaffold(
        containerColor = c.background,
        topBar = {
            BackTopBar(if (active) "已完成 $done / 共 ${done + left}" else Zh.Screens.reviewSession) {
                if (active) {
                    IconButton({ furigana = !furigana }) {
                        Icon(if (furigana) Icons.Filled.TextFields else Icons.Outlined.TextFields, if (furigana) Zh.Session.furiganaOff else Zh.Session.furiganaOn, tint = if (furigana) c.primary else c.textSecondary)
                    }
                    IconButton({
                        autoplay = !autoplay
                        scope.launch { app.core.setPref(AUTOPLAY_PREF, autoplay.toString()) }
                    }) {
                        Icon(if (autoplay) Icons.AutoMirrored.Outlined.VolumeUp else Icons.AutoMirrored.Outlined.VolumeOff, if (autoplay) Zh.Session.autoplayOn else Zh.Session.autoplayOff, tint = if (autoplay) c.primary else c.textSecondary)
                    }
                    IconButton({ undo() }, enabled = s?.canUndo == true) { Icon(Icons.AutoMirrored.Outlined.Undo, Zh.Session.undo) }
                }
            }
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            when {
                error != null -> ErrorView(error!!, { attempt++ })
                s == null -> LoadingView(label = Zh.Session.loading)
                !active -> Summary(s, onContinue = { attempt++ })
                else -> Column(Modifier.fillMaxSize()) {
                    Row(Modifier.fillMaxWidth().padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally)) {
                        Text("${Zh.Session.remainingNew} ${s.remaining.fresh}", color = c.warning, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Text("${Zh.Session.remainingLearning} ${s.remaining.learning}", color = c.danger, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Text("${Zh.Session.remainingReview} ${s.remaining.review}", color = c.primary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    }
                    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Space.lg, vertical = 24.dp)) {
                        when (face) {
                            is CardFace.Word -> WordFaceView(face.face, revealed, furigana)
                            is CardFace.Grammar -> GrammarFaceView(face.face, revealed)
                            null -> {}
                        }
                    }
                    Column(
                        Modifier.fillMaxWidth().background(c.surface).padding(horizontal = 12.dp).padding(top = 12.dp, bottom = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        KDivider()
                        if (revealed) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                ReviewRating.entries.forEach { r ->
                                    val b = s.buttons.firstOrNull { it.rating == r }
                                    Column(
                                        Modifier.weight(1f).defaultMinSize(minHeight = 56.dp).clip(RoundedCornerShape(10.dp)).background(c.surfaceAlt)
                                            .border(1.5.dp, c.rating(r), RoundedCornerShape(10.dp)).clickable(enabled = !busy, role = Role.Button) { rate(r) }
                                            // Expo accessibilityLabel: "良好，下次复习：3天后" (the rating alone while previews load).
                                            .clearAndSetSemantics {
                                                contentDescription = b?.let { Zh.Session.rateHint(Zh.rating(r), it.label) } ?: Zh.rating(r)
                                                role = Role.Button
                                                if (busy) disabled()
                                                onClick { if (!busy) rate(r); true }
                                            }
                                            .padding(vertical = 6.dp),
                                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                                    ) {
                                        Caption(b?.label ?: " ")
                                        Text(Zh.rating(r), color = c.rating(r), fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                                    }
                                }
                            }
                        } else {
                            KButton(Zh.Session.showAnswer, { revealed = true }, size = ButtonSize.Lg, fullWidth = true)
                        }
                    }
                }
            }
        }
    }
}

// =============================================================================================
// Card faces
// =============================================================================================

@Composable
private fun Prompt(text: String) {
    Caption(text, Modifier.fillMaxWidth(), align = TextAlign.Center)
}

@Composable
private fun SegmentsText(segments: List<ReaderTextSegment>, hitColor: Color, hitBg: Color?, size: Int) {
    val c = Kotoba.colors
    Text(
        buildAnnotatedString {
            segments.forEach { s ->
                if (s.hit) withStyle(SpanStyle(color = hitColor, fontWeight = FontWeight.SemiBold, background = hitBg ?: Color.Unspecified)) { append(s.text) }
                else append(s.text)
            }
        },
        color = c.text, fontSize = size.sp, lineHeight = (size * 1.55).sp,
    )
}

@Composable
private fun ExampleBlock(ex: FaceSentence, cloze: Boolean) {
    val c = Kotoba.colors
    Column(Modifier.fillMaxWidth().padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        KDivider()
        Caption(Zh.Session.example, Modifier.padding(top = 8.dp))
        if (cloze) SegmentsText(ex.clozeSegments, c.primary, null, 16)
        else SegmentsText(ex.segments, c.token.newText, c.token.newFaintBg, 16)
        when {
            ex.translation != null -> Caption(ex.translation!!, color = c.textSecondary)
            ex.translationPending -> Caption(Zh.Session.translationPending)
        }
        if (!cloze) ex.exampleId?.let { AudioButton(AudioTarget.Example(it, ex.text), size = 18.dp, showCredit = false) }
    }
}

@Composable
private fun WordFaceView(f: WordFace, revealed: Boolean, showFurigana: Boolean) {
    val c = Kotoba.colors
    val audio = AudioTarget.Word(f.wordId, f.lemma, f.reading)
    val wordBlock: @Composable (Boolean) -> Unit = { furi ->
        Box(Modifier.fillMaxWidth(), Alignment.Center) { Ruby(f.ruby, showFurigana = furi, reserve = true, fontSize = 40.sp, weight = FontWeight.SemiBold) }
    }
    val meaningBlock: @Composable () -> Unit = {
        Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Heading(f.meaning.ifEmpty { if (f.meaningPending) Zh.Session.aiPending else Zh.Session.noMeaning }, align = TextAlign.Center)
            Caption(listOfNotNull(Zh.pos(f.pos), Zh.verbClass(f.verbClass)).joinToString(" · "), align = TextAlign.Center)
        }
    }
    val extras: @Composable () -> Unit = {
        f.mnemonic?.let {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Caption(Zh.Session.mnemonic)
                Body(it)
            }
        }
    }
    val playButton: @Composable (Int) -> Unit = { size -> Box(Modifier.fillMaxWidth(), Alignment.Center) { AudioButton(audio, size = size.dp) } }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
            LevelBadge(f.level, estimated = f.levelEstimated)
            if (f.isNew) Caption(Zh.Session.newCard, color = c.warning)
        }
        when (f.cardType) {
            CardType.RECALL -> {
                Prompt(Zh.Session.recallPrompt)
                meaningBlock()
                if (revealed) {
                    wordBlock(true)
                    playButton(24)
                    f.example?.let { ExampleBlock(it, false) }
                    extras()
                } else f.example?.let { ExampleBlock(it, true) }
            }
            CardType.LISTENING -> {
                Prompt(Zh.Session.listeningPrompt)
                playButton(32)
                if (revealed) {
                    wordBlock(true)
                    meaningBlock()
                    f.example?.let { ExampleBlock(it, false) }
                    extras()
                }
            }
            else -> {
                Prompt(Zh.Session.recognitionPrompt)
                wordBlock(revealed || showFurigana)
                if (revealed) {
                    playButton(24)
                    meaningBlock()
                    f.example?.let { ExampleBlock(it, false) }
                    extras()
                }
            }
        }
    }
}

@Composable
private fun GrammarFaceView(f: GrammarFace, revealed: Boolean) {
    val c = Kotoba.colors
    val sentence = f.sentence
    val sentenceBlock: @Composable (Boolean) -> Unit = { blank ->
        if (sentence != null) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    buildAnnotatedString {
                        (if (blank) sentence.clozeSegments else sentence.segments).forEach { s ->
                            if (s.hit) withStyle(SpanStyle(color = if (blank) c.primary else c.token.newText, background = if (blank) Color.Unspecified else c.token.newBg)) { append(s.text) }
                            else append(s.text)
                        }
                    },
                    // Expo AppText variant "title": 28 bold, line height 34.
                    color = c.text, fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center,
                )
                if (!blank) AudioButton(AudioTarget.Text(sentence.text.take(200), null, null), size = 18.dp, showCredit = false)
            }
        } else Body(Zh.Grammar.noSentence, Modifier.fillMaxWidth(), color = c.textMuted, align = TextAlign.Center)
    }
    val translation: @Composable () -> Unit = {
        when {
            sentence?.translation != null -> Body(sentence.translation!!, Modifier.fillMaxWidth(), color = c.textSecondary, align = TextAlign.Center)
            sentence?.translationPending == true -> Caption(Zh.Session.translationPending, Modifier.fillMaxWidth(), align = TextAlign.Center)
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
            LevelBadge(f.level)
            Caption(Zh.Grammar.grammar)
            if (f.isNew) Caption(Zh.Session.newCard, color = c.warning)
        }
        Prompt(if (f.cloze) Zh.Grammar.clozePrompt else Zh.Grammar.usagePrompt)
        if (f.cloze && !revealed) {
            sentenceBlock(true)
            if (f.meaning.isNotEmpty()) Body(Zh.Grammar.hint(f.meaning), Modifier.fillMaxWidth(), color = c.textSecondary, align = TextAlign.Center)
            translation()
        } else {
            sentenceBlock(false)
            if (revealed) {
                translation()
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    KDivider()
                    Heading(f.pattern, Modifier.fillMaxWidth().padding(top = 8.dp), align = TextAlign.Center)
                    if (f.meaning.isNotEmpty()) Body(f.meaning, Modifier.fillMaxWidth(), align = TextAlign.Center)
                    if (f.formation.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Caption(Zh.Grammar.formation)
                        Caption(f.formation, Modifier.weight(1f), color = c.textSecondary)
                    }
                    f.note?.let {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Caption(Zh.Grammar.note)
                            Caption(it, Modifier.weight(1f), color = c.text)
                        }
                    }
                    if (f.aiTranslated) Caption(Zh.Grammar.aiTranslated, Modifier.fillMaxWidth(), align = TextAlign.Center)
                }
            }
        }
    }
}

// =============================================================================================
// Summary
// =============================================================================================

@Composable
private fun Summary(s: ReviewSessionSnapshot, onContinue: () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val stats = s.stats
    var sync by remember { mutableStateOf<SyncOutcome?>(null) }
    var syncing by remember { mutableStateOf(false) }
    LaunchedEffect(stats.reviewed) {
        if (stats.reviewed == 0) return@LaunchedEffect
        syncing = true
        sync = app.core.syncNow(false)
        syncing = false
    }
    if (stats.reviewed == 0) {
        EmptyState(Zh.Summary.nothing, hint = Zh.Summary.nothingHint, icon = Icons.Outlined.DoneAll, action = { KButton(Zh.Summary.done, { app.nav.popBackStack() }) })
        return
    }
    val accuracy = (stats.reviewed - stats.again).toDouble() / stats.reviewed
    val minutes = (System.currentTimeMillis() - stats.startedAt) / 60_000.0
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(Zh.Summary.title, Modifier.fillMaxWidth(), color = c.text, fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp), maxItemsInEachRow = 2) {
            Tile(Zh.Summary.reviewed, stats.reviewed.toString(), Modifier.weight(1f))
            Tile(Zh.Summary.accuracy, "${(accuracy * 100).roundToInt()}%", Modifier.weight(1f))
            Tile(Zh.Summary.newLearned, stats.newLearned.toString(), Modifier.weight(1f))
            Tile(Zh.Summary.time, Zh.Summary.minutes(minutes), Modifier.weight(1f))
        }
        SurfaceCard {
            Text(Zh.Summary.ratings, color = c.textSecondary, fontSize = 14.sp)
            val counts = listOf(stats.ratings.again, stats.ratings.hard, stats.ratings.good, stats.ratings.easy)
            ReviewRating.entries.forEachIndexed { i, r ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(Zh.rating(r), Modifier.width(40.dp), color = c.rating(r), fontSize = 16.sp)
                    Box(Modifier.weight(1f).height(10.dp).clip(RoundedCornerShape(5.dp)).background(c.surfaceAlt)) {
                        Box(Modifier.fillMaxWidth(counts[i].toFloat() / stats.reviewed).fillMaxHeight().background(c.rating(r)))
                    }
                    Caption(counts[i].toString(), Modifier.width(28.dp), color = c.textSecondary, align = TextAlign.End)
                }
            }
        }
        if (s.laterDue > 0) Body(Zh.Summary.laterDue(s.laterDue), Modifier.fillMaxWidth(), color = c.textSecondary, align = TextAlign.Center)
        val syncText = when {
            syncing -> Zh.Summary.syncing
            sync is SyncOutcome.Ok -> Zh.Summary.synced
            sync is SyncOutcome.Error -> if ((sync as SyncOutcome.Error).offline) Zh.Summary.offline else Zh.Summary.syncFailed
            else -> null
        }
        syncText?.let { Caption(it, Modifier.fillMaxWidth(), align = TextAlign.Center) }
        KButton(Zh.Summary.done, { app.nav.popBackStack() }, size = ButtonSize.Lg, fullWidth = true)
        KButton(Zh.Summary.continueReview, onContinue, variant = ButtonVariant.Secondary, fullWidth = true)
        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun Tile(label: String, value: String, modifier: Modifier) {
    SurfaceCard(modifier) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Heading(value)
            Caption(label, color = Kotoba.colors.textSecondary)
        }
    }
}
