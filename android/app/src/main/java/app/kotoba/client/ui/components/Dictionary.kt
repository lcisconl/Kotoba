package app.kotoba.client.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.core.AudioTarget
import app.kotoba.core.DictEntry
import app.kotoba.core.DictSense
import app.kotoba.core.LookupResult

/** Play button for VOICEVOX audio (system TTS fallback), with the voice credit under it. */
@Composable
fun AudioButton(target: AudioTarget, modifier: Modifier = Modifier, size: Dp = 24.dp, showCredit: Boolean = true) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val playing by app.audio.playing.collectAsState()
    val credit by app.audio.credit.collectAsState()
    val key = app.audio.key(target)
    val busy = playing == key
    var played by remember(key) { mutableStateOf(false) }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            Modifier.size(size + 20.dp).clip(CircleShape).background(c.primaryMuted)
                .clickable { played = true; app.audio.play(target) { app.toast(it) } },
            Alignment.Center,
        ) {
            if (busy) CircularProgressIndicator(Modifier.size(size - 4.dp), color = c.primary, strokeWidth = 2.dp)
            else Icon(Icons.AutoMirrored.Filled.VolumeUp, Zh.Common.unknown.let { "播放发音" }, tint = c.primary, modifier = Modifier.size(size))
        }
        if (showCredit && played && credit != null) Caption(credit!!, Modifier.padding(top = 2.dp), align = TextAlign.Center)
    }
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = 14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, color = Kotoba.colors.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(bottom = 2.dp))
        content()
    }
}

@Composable
private fun SenseRow(index: Int, s: DictSense) {
    val c = Kotoba.colors
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Body("$index.", Modifier.defaultMinSize(minWidth = 20.dp), color = c.textMuted)
        Column(Modifier.weight(1f)) {
            Body(if (s.zh.isNotEmpty()) s.zh.joinToString("；") else s.en.joinToString("; "), color = if (s.zh.isNotEmpty()) c.text else c.textSecondary)
            if (s.zh.isNotEmpty() && s.en.isNotEmpty()) Caption(s.en.joinToString("; "), maxLines = 2)
            if (s.pos.isNotEmpty()) Caption(s.pos.joinToString(" · "))
        }
    }
}

@Composable
private fun OtherEntry(e: DictEntry) {
    val c = Kotoba.colors
    val head = e.kanji.firstOrNull() ?: e.kana.firstOrNull() ?: ""
    val reading = if (e.kanji.isNotEmpty()) e.kana.firstOrNull() ?: "" else ""
    val first = e.senses.firstOrNull { it.zh.isNotEmpty() } ?: e.senses.firstOrNull()
    val gloss = first?.let { if (it.zh.isNotEmpty()) it.zh.joinToString("；") else it.en.joinToString("; ") } ?: ""
    Column(Modifier.padding(vertical = 2.dp)) {
        Text(buildAnnotatedString {
            withStyle(SpanStyle(fontWeight = FontWeight.SemiBold, color = c.text)) { append(head) }
            if (reading.isNotEmpty()) withStyle(SpanStyle(color = c.textSecondary)) { append("【$reading】") }
        }, fontSize = 16.sp)
        Caption(gloss, color = c.textSecondary, maxLines = 2)
    }
}

/**
 * Dictionary data for a word (Expo `DictionaryInfo`): Chinese senses (JMdict English when a
 * sense has none), Wiktionary supplement, AI gloss, other entries, kanji, Tatoeba examples.
 */
@Composable
fun DictionaryInfo(
    lookup: LookupResult,
    maxSenses: Int = 4,
    showKanji: Boolean = true,
    showExamples: Boolean = true,
    onUseExample: ((ja: String, zh: String) -> Unit)? = null,
) {
    val c = Kotoba.colors
    var expanded by remember { mutableStateOf(false) }
    val entry = lookup.entries.firstOrNull()
    val senses = entry?.senses ?: emptyList()
    val visible = if (expanded) senses else senses.take(maxSenses)
    val hasZh = senses.any { it.zh.isNotEmpty() } || (entry?.wiktionaryZh?.isNotEmpty() == true)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Section(Zh.Token.meanings) {
            visible.forEachIndexed { i, s -> SenseRow(i + 1, s) }
            if (senses.size > maxSenses) {
                Text(if (expanded) "收起" else "展开其余 ${senses.size - maxSenses} 条释义", color = c.primary, fontSize = 14.sp,
                    modifier = Modifier.clickable { expanded = !expanded }.padding(vertical = 8.dp))
            }
            if (entry != null && entry.wiktionaryZh.isNotEmpty()) {
                Column(Modifier.padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Caption("Wiktionary 补充")
                    entry.wiktionaryZh.forEach { w ->
                        Text(buildAnnotatedString {
                            if (w.pos.isNotEmpty()) withStyle(SpanStyle(color = c.textMuted, fontSize = 13.sp)) { append("${w.pos}  ") }
                            append(w.glosses.joinToString("；"))
                        }, color = c.text, fontSize = 16.sp)
                    }
                }
            }
            lookup.aiGloss?.let { ai ->
                Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(Modifier.padding(top = 2.dp).clip(RoundedCornerShape(4.dp)).background(c.warningMuted).padding(horizontal = 6.dp, vertical = 1.dp)) {
                        Caption(Zh.Token.aiGenerated, color = c.warning)
                    }
                    Body(ai.zh.joinToString("；"), Modifier.weight(1f))
                }
            }
            if (lookup.aiGlossPending) Caption(Zh.Token.aiPending, Modifier.padding(top = 6.dp), color = c.warning)
            if (entry == null && lookup.aiGloss == null && !lookup.aiGlossPending) Body(Zh.Lib.noDictEntry, color = c.textMuted)
            if (entry != null && !hasZh && lookup.aiGloss == null && !lookup.aiGlossPending) Caption(Zh.Token.noMeaning, Modifier.padding(top = 6.dp))
        }
        if (lookup.entries.size > 1) {
            Section(Zh.Lib.otherEntries) { lookup.entries.drop(1).take(5).forEach { OtherEntry(it) } }
        }
        if (showKanji && lookup.kanji.isNotEmpty()) {
            Section(Zh.Token.kanji) {
                lookup.kanji.forEach { k ->
                    Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Text(k.literal, fontSize = 36.sp, lineHeight = 44.sp, color = c.text, textAlign = TextAlign.Center, modifier = Modifier.defaultMinSize(minWidth = 44.dp))
                        Column(Modifier.weight(1f)) {
                            if (k.on.isNotEmpty()) Text(buildAnnotatedString {
                                withStyle(SpanStyle(color = c.textMuted, fontSize = 13.sp)) { append("${Zh.Lib.kanjiOn} ") }
                                append(k.on.joinToString("、"))
                            }, color = c.text, fontSize = 16.sp)
                            if (k.kun.isNotEmpty()) Text(buildAnnotatedString {
                                withStyle(SpanStyle(color = c.textMuted, fontSize = 13.sp)) { append("${Zh.Lib.kanjiKun} ") }
                                append(k.kun.joinToString("、"))
                            }, color = c.text, fontSize = 16.sp)
                            if (k.meanings.isNotEmpty()) Caption(k.meanings.take(5).joinToString(", "), color = c.textSecondary)
                            FlowRow(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                k.strokes?.let { Tag(Zh.Token.strokes(it)) }
                                k.grade?.let { Tag("$it 年级") }
                                k.jlptOld?.let { Tag("旧 JLPT $it 级") }
                                if (k.radicals.isNotEmpty()) Tag("${Zh.Lib.kanjiParts} ${k.radicals.joinToString(" ")}")
                            }
                        }
                    }
                    KDivider()
                }
            }
        }
        if (showExamples && lookup.examples.isNotEmpty()) {
            Section(Zh.Lib.tatoeba) {
                lookup.examples.forEach { ex ->
                    Column(Modifier.padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Body(ex.ja)
                        Caption(ex.zh, color = c.textSecondary)
                        if (onUseExample != null) {
                            Caption(Zh.Lib.addAsExample, Modifier.clickable { onUseExample(ex.ja, ex.zh) }.padding(vertical = 4.dp), color = c.primary)
                        }
                    }
                }
            }
        }
        Caption(
            listOfNotNull(
                Zh.Lib.dictCredit,
                if (showKanji && lookup.kanji.isNotEmpty()) Zh.Lib.kanjiCredit else null,
                if (showExamples && lookup.examples.isNotEmpty()) Zh.Lib.tatoebaCredit else null,
            ).joinToString("\n"),
            Modifier.padding(top = 16.dp),
        )
    }
}

/** Small grey tag. */
@Composable
fun Tag(text: String) {
    val c = Kotoba.colors
    Box(Modifier.clip(RoundedCornerShape(50)).background(c.surfaceAlt).padding(horizontal = 8.dp, vertical = 2.dp)) {
        Text(text, color = c.textSecondary, fontSize = 12.sp)
    }
}
