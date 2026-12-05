package app.kotoba.client.ui.screens

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.material3.TextButton
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.kotoba.core.CoreException
import app.kotoba.core.ServerJob
import kotlin.math.roundToInt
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
import androidx.compose.material.icons.automirrored.outlined.MenuBook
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
import androidx.compose.runtime.saveable.Saver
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

/**
 * Saves pasted text in the instance state only while it is short: a long paste (a whole novel)
 * would overflow the saved-state Binder transaction when the app goes to the background.
 */
internal val BoundedTextSaver = Saver<String, String>(save = { it.takeIf { s -> s.length <= ANALYZE_TEXT_MAX_LENGTH } }, restore = { it })
private val URL_RE = Regex("^https?://[^\\s/$.?#].[^\\s]*$", RegexOption.IGNORE_CASE)

/** Import pasted Japanese text or a web page; opens the reading view of the new source. */
@Composable
fun ImportTextScreen(urlMode: Boolean) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var url by rememberSaveable { mutableStateOf(urlMode) }
    var text by rememberSaveable(stateSaver = BoundedTextSaver) { mutableStateOf("") }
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
                // Expo setQueryData(detail): the reader opens with this analysis, no second download.
                app.cache.put("reader:$id", app.core.readerFor(analysis))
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
                // Expo autoFocus + accessibilityLabel: the keyboard opens at once for pasting.
                val focus = remember { FocusRequester() }
                LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
                KTextField(
                    text, { text = it }, Modifier.heightIn(min = 220.dp).focusRequester(focus).semantics { contentDescription = Zh.Reading.importText }, placeholder = Zh.Reading.textPlaceholder,
                    singleLine = false, minLines = 9, maxLines = 18, error = if (tooLong) "最多 ${"%,d".format(ANALYZE_TEXT_MAX_LENGTH)} 字" else null,
                )
                Caption("${"%,d".format(text.length)} / ${"%,d".format(ANALYZE_TEXT_MAX_LENGTH)}", Modifier.fillMaxWidth(), align = TextAlign.End)
                if (tooLong) {
                    // A whole novel or script: import it as a work, split into chapters.
                    Caption(Zh.Works.tooLongHint, color = c.textSecondary)
                    KButton(
                        Zh.Works.asWork,
                        {
                            app.cache.put(WORK_DRAFT_KEY, text)
                            app.nav.popBackStack()
                            app.nav.navigate("import/work?paste=true")
                        },
                        variant = ButtonVariant.Secondary, icon = Icons.AutoMirrored.Outlined.MenuBook, fullWidth = true, enabled = !busy,
                    )
                }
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
    // What was picked and how it was edited, saved so the image can be re-prepared after the
    // activity / process is recreated (e.g. while the camera app was open).
    var pickedUri by rememberSaveable { mutableStateOf<String?>(null) }
    var pickedCrop by rememberSaveable { mutableStateOf<IntArray?>(null) }
    var pickedRotation by rememberSaveable { mutableStateOf(0) }
    /** A freshly picked image waiting in the crop step (Expo allowsEditing), with its uri. */
    var cropping by remember { mutableStateOf<Pair<PreparedImage, String>?>(null) }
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

    suspend fun prepare(uri: Uri): PreparedImage {
        val bytes = withContext(Dispatchers.IO) { context.contentResolver.openInputStream(uri)!!.use { it.readBytes() } }
        return app.core.prepareImage(bytes, uri.lastPathSegment)
    }

    /** Picked or captured: prepare it and open the crop step. */
    fun load(uri: Uri) {
        preparing = true
        error = null
        scope.launch {
            try {
                cropping = prepare(uri) to uri.toString()
            } catch (e: Exception) {
                error = errorMessage(e)
            } finally {
                preparing = false
            }
        }
    }

    // Recreated with a saved pick: prepare it again and re-apply the crop and rotations.
    LaunchedEffect(Unit) {
        val saved = pickedUri ?: return@LaunchedEffect
        if (picked != null) return@LaunchedEffect
        preparing = true
        try {
            var p = prepare(Uri.parse(saved))
            pickedCrop?.let { r -> p = app.core.cropImage(p.bytes, r[0].toUInt(), r[1].toUInt(), r[2].toUInt(), r[3].toUInt()) }
            if (pickedRotation % 360 != 0) p = app.core.rotateImage(p.bytes, pickedRotation % 360)
            picked = p
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            pickedUri = null
            error = errorMessage(e)
        } finally {
            preparing = false
        }
    }

    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> uri?.let(::load) }
    // Saveable: the camera app may outlive this activity (rotation, low memory).
    var captureUri by rememberSaveable { mutableStateOf<String?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> if (ok) captureUri?.let { load(Uri.parse(it)) } }

    fun upload() {
        val p = picked ?: return
        if (busy) return
        error = null
        phase = Phase.Uploading
        scope.launch {
            try {
                val accepted = app.core.analyzeImage(p, mode, title.trim().ifEmpty { null })
                phase = Phase.Queued
                // The new source is in the list right away (Expo invalidates qk.sources.all).
                app.model.libraryChanged()
                // Expo pollJob: tolerate up to 3 consecutive network errors.
                val interval = app.core.pollIntervals().jobMs.toLong()
                var networkFailures = 0
                var job: ServerJob
                while (true) {
                    try {
                        job = app.core.getJob(accepted.jobId)
                        networkFailures = 0
                        phase = when (job.status) {
                            JobStatus.RUNNING -> Phase.Running
                            JobStatus.QUEUED -> Phase.Queued
                            else -> phase
                        }
                        if (job.status == JobStatus.DONE || job.status == JobStatus.FAILED) break
                    } catch (e: CoreException.Network) {
                        if (networkFailures < 3) networkFailures++ else throw e
                    }
                    kotlinx.coroutines.delay(interval)
                }
                if (job.status == JobStatus.FAILED) {
                    phase = Phase.Failed
                    error = job.error?.let { "${Zh.Errors.forCode("ocr_failed")}：$it" } ?: Zh.Errors.forCode("ocr_failed")
                    return@launch
                }
                job.result?.let { app.cache.put("reader:${accepted.sourceId}", app.core.readerFor(it)) }
                app.model.libraryChanged()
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
                    captureUri = uri.toString()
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
                                    pickedRotation = (pickedRotation + 90) % 360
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
                        if (preparing) CircularProgressIndicator() else Body("选择或拍摄一张包含日语文字的图片，可以先裁剪到需要识别的部分", color = c.textMuted, align = TextAlign.Center)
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
    cropping?.let { (image, uri) ->
        CropDialog(
            image,
            onCancel = { cropping = null },
            onDone = { rect ->
                cropping = null
                preparing = true
                scope.launch {
                    try {
                        picked = if (rect == null) image else app.core.cropImage(image.bytes, rect[0].toUInt(), rect[1].toUInt(), rect[2].toUInt(), rect[3].toUInt())
                        pickedUri = uri
                        pickedCrop = rect
                        pickedRotation = 0
                        phase = Phase.Idle
                    } catch (e: Exception) {
                        error = errorMessage(e)
                    } finally {
                        preparing = false
                    }
                }
            },
        )
    }
}

private enum class CropHandle { TopLeft, TopRight, BottomLeft, BottomRight, Move }

/**
 * Crop step after picking or taking a photo (the Expo picker's `allowsEditing` editor): drag the
 * corners or the frame; [onDone] gets {x, y, width, height} in image pixels, or `null` for the
 * whole image.
 */
@Composable
private fun CropDialog(image: PreparedImage, onCancel: () -> Unit, onDone: (IntArray?) -> Unit) {
    val iw = image.width.toFloat().coerceAtLeast(1f)
    val ih = image.height.toFloat().coerceAtLeast(1f)
    val bitmap = remember(image) {
        val opts = BitmapFactory.Options().apply { inSampleSize = if (maxOf(image.width, image.height) > 1600u) 2 else 1 }
        BitmapFactory.decodeByteArray(image.bytes, 0, image.bytes.size, opts)?.asImageBitmap()
    }
    var rect by remember(image) { mutableStateOf(androidx.compose.ui.geometry.Rect(0f, 0f, iw, ih)) }
    Dialog(onCancel, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Column(Modifier.fillMaxSize().background(Color.Black).systemBarsPadding()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                TextButton(onCancel) { Text(Zh.Common.cancel, color = Color.White) }
                Spacer(Modifier.weight(1f))
                TextButton({ rect = androidx.compose.ui.geometry.Rect(0f, 0f, iw, ih) }) { Text("还原", color = Color.White) }
                TextButton({
                    val r = IntArray(4).apply {
                        this[0] = rect.left.roundToInt(); this[1] = rect.top.roundToInt()
                        this[2] = (rect.right.roundToInt() - this[0]); this[3] = (rect.bottom.roundToInt() - this[1])
                    }
                    val full = r[0] <= 0 && r[1] <= 0 && r[2] >= image.width.toInt() && r[3] >= image.height.toInt()
                    onDone(if (full) null else r)
                }) { Text(Zh.Common.done, color = Color.White, fontWeight = FontWeight.SemiBold) }
            }
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                val density = LocalDensity.current
                val maxW = with(density) { maxWidth.toPx() }
                val maxH = with(density) { maxHeight.toPx() }
                val scale = minOf(maxW / iw, maxH / ih)
                val minSide = with(density) { 48.dp.toPx() } / scale
                val grab = with(density) { 32.dp.toPx() }
                Box(Modifier.size(with(density) { (iw * scale).toDp() }, with(density) { (ih * scale).toDp() })) {
                    bitmap?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds) }
                    var handle by remember { mutableStateOf<CropHandle?>(null) }
                    Canvas(
                        Modifier.fillMaxSize().pointerInput(image, scale) {
                            detectDragGestures(
                                onDragStart = { p ->
                                    val r = rect
                                    val corners = listOf(
                                        CropHandle.TopLeft to Offset(r.left, r.top), CropHandle.TopRight to Offset(r.right, r.top),
                                        CropHandle.BottomLeft to Offset(r.left, r.bottom), CropHandle.BottomRight to Offset(r.right, r.bottom),
                                    )
                                    handle = corners.minByOrNull { (it.second * scale - p).getDistance() }?.takeIf { (it.second * scale - p).getDistance() <= grab }?.first
                                        ?: if (r.contains(p / scale)) CropHandle.Move else null
                                },
                                onDragEnd = { handle = null },
                                onDragCancel = { handle = null },
                            ) { change, drag ->
                                change.consume()
                                val d = drag / scale
                                val r = rect
                                rect = when (handle) {
                                    CropHandle.TopLeft -> r.copy(left = (r.left + d.x).coerceIn(0f, r.right - minSide), top = (r.top + d.y).coerceIn(0f, r.bottom - minSide))
                                    CropHandle.TopRight -> r.copy(right = (r.right + d.x).coerceIn(r.left + minSide, iw), top = (r.top + d.y).coerceIn(0f, r.bottom - minSide))
                                    CropHandle.BottomLeft -> r.copy(left = (r.left + d.x).coerceIn(0f, r.right - minSide), bottom = (r.bottom + d.y).coerceIn(r.top + minSide, ih))
                                    CropHandle.BottomRight -> r.copy(right = (r.right + d.x).coerceIn(r.left + minSide, iw), bottom = (r.bottom + d.y).coerceIn(r.top + minSide, ih))
                                    CropHandle.Move -> {
                                        val dx = d.x.coerceIn(-r.left, iw - r.right)
                                        val dy = d.y.coerceIn(-r.top, ih - r.bottom)
                                        r.translate(dx, dy)
                                    }
                                    null -> r
                                }
                            }
                        },
                    ) {
                        val r = androidx.compose.ui.geometry.Rect(rect.left * scale, rect.top * scale, rect.right * scale, rect.bottom * scale)
                        val shade = Color.Black.copy(alpha = 0.55f)
                        drawRect(shade, Offset.Zero, androidx.compose.ui.geometry.Size(size.width, r.top))
                        drawRect(shade, Offset(0f, r.bottom), androidx.compose.ui.geometry.Size(size.width, size.height - r.bottom))
                        drawRect(shade, Offset(0f, r.top), androidx.compose.ui.geometry.Size(r.left, r.height))
                        drawRect(shade, Offset(r.right, r.top), androidx.compose.ui.geometry.Size(size.width - r.right, r.height))
                        drawRect(Color.White, r.topLeft, r.size, style = Stroke(width = 1.5.dp.toPx()))
                        val h = 18.dp.toPx()
                        val w = 3.dp.toPx()
                        listOf(r.topLeft to Offset(1f, 1f), Offset(r.right, r.top) to Offset(-1f, 1f), Offset(r.left, r.bottom) to Offset(1f, -1f), r.bottomRight to Offset(-1f, -1f)).forEach { (pt, dir) ->
                            drawLine(Color.White, pt, Offset(pt.x + dir.x * h, pt.y), strokeWidth = w)
                            drawLine(Color.White, pt, Offset(pt.x, pt.y + dir.y * h), strokeWidth = w)
                        }
                    }
                }
            }
            Text("拖动边角裁剪到需要识别的部分", Modifier.fillMaxWidth().padding(16.dp), color = Color.White.copy(alpha = 0.7f), fontSize = 13.sp, textAlign = TextAlign.Center)
        }
    }
}
