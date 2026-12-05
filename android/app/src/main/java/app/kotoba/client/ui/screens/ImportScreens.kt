package app.kotoba.client.ui.screens

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.CameraAlt
import androidx.compose.material.icons.outlined.DocumentScanner
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material.icons.outlined.RotateRight
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AnalyzeTextRequest
import app.kotoba.core.JobStatus
import app.kotoba.core.OcrMode
import app.kotoba.core.PreparedImage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

private const val ANALYZE_TEXT_MAX_LENGTH = 50_000
private val URL_RE = Regex("^https?://[^\\s/$.?#].[^\\s]*$", RegexOption.IGNORE_CASE)

/** Import pasted Japanese text or a web page; opens the reading view of the new source. */
@Composable
fun ImportTextScreen(urlMode: Boolean) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var url by rememberSaveable { mutableStateOf(urlMode) }
    var text by rememberSaveable { mutableStateOf("") }
    var address by rememberSaveable { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val trimmed = text.trim()
    val tooLong = text.length > ANALYZE_TEXT_MAX_LENGTH
    val canSubmit = if (url) URL_RE.matches(address.trim()) else trimmed.isNotEmpty() && !tooLong

    fun submit() {
        if (!canSubmit || busy) return
        busy = true
        error = null
        scope.launch {
            try {
                val analysis = if (url) app.core.analyzeUrl(address.trim()) else app.core.analyzeText(AnalyzeTextRequest(trimmed, null, true))
                val id = analysis.source?.id ?: error("server returned no source")
                app.nav.popBackStack()
                app.nav.navigate("source/$id")
            } catch (e: Exception) {
                error = errorMessage(e)
                busy = false
            }
        }
    }

    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.importText) }) { padding ->
        Column(
            Modifier.padding(padding).fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Segmented(listOf(false to Zh.Reading.importText, true to Zh.Reading.importUrl), url, { url = it }, Modifier.fillMaxWidth())
            if (!url) {
                KTextField(
                    text, { text = it }, Modifier.heightIn(min = 220.dp), placeholder = Zh.Reading.textPlaceholder,
                    singleLine = false, minLines = 9, maxLines = 18, error = if (tooLong) "最多 ${"%,d".format(ANALYZE_TEXT_MAX_LENGTH)} 字" else null,
                )
                Caption("${"%,d".format(text.length)} / ${"%,d".format(ANALYZE_TEXT_MAX_LENGTH)}", Modifier.fillMaxWidth(), align = TextAlign.End)
            } else {
                KTextField(
                    address, { address = it }, label = Zh.Reading.importUrl, placeholder = Zh.Reading.urlPlaceholder,
                    keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, onSubmit = { submit() },
                    error = if (address.isNotEmpty() && !URL_RE.matches(address.trim())) "请输入以 http:// 或 https:// 开头的网址" else null,
                )
                Caption("服务器会抓取网页并提取正文（例如 NHK NEWS WEB EASY）。")
            }
            error?.let { Body(it, color = c.danger) }
            KButton(if (busy) Zh.Reading.analyzing else Zh.Reading.analyze, { submit() }, Modifier.padding(top = 8.dp), icon = Icons.Outlined.AutoAwesome, loading = busy, enabled = canSubmit, fullWidth = true, size = ButtonSize.Lg)
        }
    }
}

private enum class Phase { Idle, Uploading, Queued, Running, Failed }

/**
 * Pick or take a photo, choose 普通/漫画, upload it for OCR and follow the job; opens the
 * reading view when it is done (Expo `app/import/image.tsx`).
 */
@Composable
fun ImportImageScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var picked by remember { mutableStateOf<PreparedImage?>(null) }
    var mode by rememberSaveable { mutableStateOf(OcrMode.GENERAL) }
    var title by rememberSaveable { mutableStateOf("") }
    var phase by remember { mutableStateOf(Phase.Idle) }
    var error by remember { mutableStateOf<String?>(null) }
    var preparing by remember { mutableStateOf(false) }
    val busy = phase == Phase.Uploading || phase == Phase.Queued || phase == Phase.Running
    val preview = remember(picked) {
        picked?.let { p ->
            val opts = BitmapFactory.Options().apply { inSampleSize = if (maxOf(p.width, p.height) > 1600u) 2 else 1 }
            BitmapFactory.decodeByteArray(p.bytes, 0, p.bytes.size, opts)?.asImageBitmap()
        }
    }

    fun load(uri: Uri) {
        preparing = true
        error = null
        scope.launch {
            try {
                val bytes = withContext(Dispatchers.IO) { context.contentResolver.openInputStream(uri)!!.use { it.readBytes() } }
                picked = app.core.prepareImage(bytes, uri.lastPathSegment)
                phase = Phase.Idle
            } catch (e: Exception) {
                error = errorMessage(e)
            } finally {
                preparing = false
            }
        }
    }

    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> uri?.let(::load) }
    var captureUri by remember { mutableStateOf<Uri?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> if (ok) captureUri?.let(::load) }

    fun upload() {
        val p = picked ?: return
        if (busy) return
        error = null
        phase = Phase.Uploading
        scope.launch {
            try {
                val accepted = app.core.analyzeImage(p, mode, title.trim().ifEmpty { null })
                phase = Phase.Queued
                var job = app.core.getJob(accepted.jobId)
                while (job.status == JobStatus.QUEUED || job.status == JobStatus.RUNNING) {
                    phase = if (job.status == JobStatus.RUNNING) Phase.Running else Phase.Queued
                    kotlinx.coroutines.delay(app.core.pollIntervals().jobMs.toLong())
                    job = app.core.getJob(accepted.jobId)
                }
                if (job.status == JobStatus.FAILED) {
                    phase = Phase.Failed
                    error = job.error?.let { "文字识别失败：$it" } ?: "文字识别失败"
                    return@launch
                }
                app.nav.popBackStack()
                app.nav.navigate("source/${accepted.sourceId}")
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                phase = Phase.Failed
                error = errorMessage(e)
            }
        }
    }

    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.importImage) }) { padding ->
        Column(
            Modifier.padding(padding).fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                KButton("从相册选择", { gallery.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }, Modifier.weight(1f), variant = ButtonVariant.Secondary, icon = Icons.Outlined.PhotoLibrary, enabled = !busy)
                KButton("拍照", {
                    val dir = File(context.cacheDir, "captures").apply { mkdirs() }
                    val file = File(dir, "photo-${System.currentTimeMillis()}.jpg")
                    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                    captureUri = uri
                    camera.launch(uri)
                }, Modifier.weight(1f), variant = ButtonVariant.Secondary, icon = Icons.Outlined.CameraAlt, enabled = !busy)
            }
            val p = picked
            if (p != null && preview != null) {
                SurfaceCard(padded = false) {
                    Image(preview, "已选择的图片", Modifier.fillMaxWidth().aspectRatio(p.width.toFloat() / maxOf(1u, p.height).toFloat()).heightIn(max = 420.dp), contentScale = ContentScale.Fit)
                    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Caption("${p.width} × ${p.height}", Modifier.weight(1f))
                        KButton("旋转", {
                            preparing = true
                            scope.launch {
                                try {
                                    picked = app.core.rotateImage(p.bytes, 90)
                                } catch (e: Exception) {
                                    error = errorMessage(e)
                                } finally {
                                    preparing = false
                                }
                            }
                        }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm, icon = Icons.Outlined.RotateRight, enabled = !busy && !preparing)
                    }
                }
            } else {
                SurfaceCard(Modifier.heightIn(min = 180.dp)) {
                    Box(Modifier.fillMaxWidth().heightIn(min = 148.dp), Alignment.Center) {
                        if (preparing) CircularProgressIndicator() else Body("选择或拍摄一张包含日语文字的图片", color = c.textMuted, align = TextAlign.Center)
                    }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("识别模式", color = c.textSecondary, fontSize = 14.sp)
                Segmented(listOf(OcrMode.GENERAL to Zh.ocrMode(OcrMode.GENERAL), OcrMode.MANGA to Zh.ocrMode(OcrMode.MANGA)), mode, { mode = it }, Modifier.fillMaxWidth())
                Caption(if (mode == OcrMode.MANGA) "漫画模式会先找出对话气泡，适合竖排、手写风格的文字。" else "普通模式适合书页、截图、标识等印刷文字（横排或竖排）。")
            }
            KTextField(title, { if (it.length <= 200) title = it }, label = Zh.Reading.title, placeholder = Zh.Reading.titlePlaceholder)
            val status = when (phase) {
                Phase.Uploading -> "上传中…"
                Phase.Queued -> "${Zh.jobStatus(JobStatus.QUEUED)}…"
                Phase.Running -> "${Zh.jobStatus(JobStatus.RUNNING)}…"
                else -> null
            }
            status?.let {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                    Body(it, color = c.textSecondary)
                }
            }
            error?.let { Body(it, color = c.danger) }
            KButton(if (phase == Phase.Failed) Zh.Common.retry else "开始识别", { upload() }, icon = Icons.Outlined.DocumentScanner, loading = busy, enabled = picked != null && !preparing, fullWidth = true, size = ButtonSize.Lg)
        }
    }
}
