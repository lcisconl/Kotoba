package app.kotoba.client.ui

import app.kotoba.core.CardState
import app.kotoba.core.CardType
import app.kotoba.core.CoreException
import app.kotoba.core.JlptLevel
import app.kotoba.core.JobStatus
import app.kotoba.core.JobType
import app.kotoba.core.MeaningSource
import app.kotoba.core.OcrMode
import app.kotoba.core.PosCategory
import app.kotoba.core.ReviewRating
import app.kotoba.core.SourceType
import app.kotoba.core.VerbClass
import app.kotoba.core.WordStatus
import kotlin.math.roundToInt

/** Simplified-Chinese UI strings (same copy as the Expo app's `src/i18n/zh.ts` and feature strings). */
object Zh {
    object Common {
        const val ok = "确定"
        const val cancel = "取消"
        const val confirm = "确认"
        const val save = "保存"
        const val saved = "已保存"
        const val delete = "删除"
        const val edit = "编辑"
        const val done = "完成"
        const val close = "关闭"
        const val retry = "重试"
        const val loading = "加载中…"
        const val loadMore = "加载更多"
        const val noMore = "没有更多了"
        const val search = "搜索"
        const val all = "全部"
        const val add = "添加"
        const val copy = "复制"
        const val copied = "已复制"
        const val share = "分享"
        const val unknown = "未知"
        const val offline = "当前离线"
        const val justNow = "刚刚"
        const val today = "今天"
        const val yesterday = "昨天"
        fun daysAgo(n: Long) = "$n 天前"
        fun hoursAgo(n: Long) = "$n 小时前"
        fun minutesAgo(n: Long) = "$n 分钟前"
        fun percent(ratio: Double) = "${(ratio * 100).roundToInt()}%"
    }

    object Audio {
        const val play = "播放"
        const val stop = "停止"
        const val loading = "加载音频…"
        fun credit(speaker: String) = "VOICEVOX:$speaker"
        const val fallback = "系统语音（离线）"
        const val failed = "无法播放音频"
    }

    object Tabs {
        const val reading = "阅读"
        const val library = "词库"
        const val review = "复习"
        const val me = "我的"
    }

    object Screens {
        const val importText = "导入文本"
        const val importImage = "导入图片"
        const val source = "阅读"
        const val word = "单词详情"
        const val grammar = "语法详情"
        const val levels = "等级进度"
        fun levelWords(level: String) = "$level 词汇"
        const val reviewSession = "复习"
        const val stats = "统计"
        const val settings = "设置"
        const val sessions = "登录设备"
        const val admin = "管理"
        const val about = "关于"
        const val work = "目录"
        const val importWork = "导入作品"
    }

    object Auth {
        const val serverUrl = "服务器地址"
        const val serverUrlPlaceholder = "例如 http://192.168.1.10:8080"
        const val serverUrlHint = "填写家里 NAS 上 Kotoba 服务器的地址"
        const val testConnection = "测试连接"
        const val username = "用户名"
        const val usernameHint = "3–32 位字母、数字或 _ . -"
        const val password = "密码"
        const val passwordHint = "至少 8 位"
        const val passwordConfirm = "确认密码"
        const val passwordMismatch = "两次输入的密码不一致"
        const val inviteCode = "邀请码"
        const val login = "登录"
        const val register = "注册"
        const val logout = "退出登录"
        const val logoutConfirm = "确定要退出登录吗？未同步的复习记录会先尝试同步。"
        const val toRegister = "没有账号？使用邀请码注册"
        const val toLogin = "已有账号？去登录"
        const val changePassword = "修改密码"
        const val oldPassword = "当前密码"
        const val newPassword = "新密码"
        const val passwordChanged = "密码已修改"
        const val sessionExpired = "登录已过期，请重新登录"
        const val currentDevice = "当前设备"
        const val revokeSession = "移除设备"
        const val revokeSessionConfirm = "移除后该设备需要重新登录。"
        fun lastSeen(whenText: String) = "最近活动：$whenText"
        const val subtitle = "日语阅读 · 生词本 · 间隔复习"
        const val checking = "正在连接…"
        fun serverOk(version: String) = "已连接到服务器$version"
        const val usernameInvalid = "用户名需为 3–32 位字母、数字或 _ . -"
        const val serverUrlInvalid = "服务器地址格式不正确"
        const val passwordTooShort = "密码至少 8 位"
        const val passwordTooLong = "密码最多 128 位"
        const val inviteHint = "向服务器管理员索取邀请码"
        const val wrongOld = "当前密码不正确"
        const val sameAsOld = "新密码不能与当前密码相同"
    }

    object Health {
        const val db = "数据库"
        const val voicevox = "语音合成"
        const val llm = "AI 释义"
        const val ocr = "文字识别"
        const val ok = "正常"
        const val down = "不可用"
    }

    fun pos(p: PosCategory?): String = when (p) {
        PosCategory.NOUN -> "名词"
        PosCategory.VERB -> "动词"
        PosCategory.I_ADJ -> "い形容词"
        PosCategory.NA_ADJ -> "な形容词"
        PosCategory.ADVERB -> "副词"
        PosCategory.OTHER, null -> "其他"
    }

    fun verbClass(v: VerbClass?): String? = when (v) {
        VerbClass.GODAN -> "五段"
        VerbClass.ICHIDAN -> "一段"
        VerbClass.SURU -> "サ变"
        VerbClass.KURU -> "カ变"
        null -> null
    }

    fun status(s: WordStatus): String = when (s) {
        WordStatus.NEW -> "未学"
        WordStatus.LEARNING -> "学习中"
        WordStatus.KNOWN -> "已掌握"
        WordStatus.IGNORED -> "已忽略"
    }

    fun level(l: JlptLevel): String = if (l == JlptLevel.BEYOND) "超纲" else l.name

    /** "N2", "约N2" when estimated, "超纲" for beyond, "未分级" for null. */
    fun levelLabel(l: JlptLevel?, estimated: Boolean = false): String =
        if (l == null) "未分级" else (if (estimated) "约" else "") + level(l)

    fun cardType(t: CardType, short: Boolean = false): String = when (t) {
        CardType.RECOGNITION -> if (short) "认读" else "认读（日→中）"
        CardType.RECALL -> if (short) "回忆" else "回忆（中→日）"
        CardType.LISTENING -> if (short) "听力" else "听力（音→词）"
        CardType.GRAMMAR_USAGE -> if (short) "语法用法" else "语法用法（例句→意思）"
        CardType.GRAMMAR_CLOZE -> "语法填空"
    }

    fun rating(r: ReviewRating): String = when (r) {
        ReviewRating.AGAIN -> "重来"
        ReviewRating.HARD -> "困难"
        ReviewRating.GOOD -> "良好"
        ReviewRating.EASY -> "简单"
    }

    fun sourceType(t: SourceType): String = when (t) {
        SourceType.TEXT -> "文本"
        SourceType.URL -> "网页"
        SourceType.IMAGE -> "图片"
        SourceType.MANUAL -> "手动"
        else -> "其他"
    }

    fun ocrMode(m: OcrMode): String = when (m) {
        OcrMode.GENERAL -> "普通"
        OcrMode.MANGA -> "漫画"
    }

    fun jobStatus(s: JobStatus, admin: Boolean = false): String = when (s) {
        JobStatus.QUEUED -> "排队中"
        JobStatus.RUNNING -> if (admin) "运行中" else "识别中"
        JobStatus.DONE -> if (admin) "已完成" else "完成"
        JobStatus.FAILED -> "失败"
    }

    fun jobType(t: JobType): String = when (t) {
        JobType.OCR -> "OCR 识别"
        JobType.AI_GLOSS -> "AI 释义"
        JobType.TRANSLATE -> "例句翻译"
        else -> "任务"
    }

    fun meaningSource(s: MeaningSource): String = when (s) {
        MeaningSource.CUSTOM -> "自定义"
        MeaningSource.TOMOSHI -> "Tomoshi"
        MeaningSource.WIKTIONARY -> "Wiktionary"
        MeaningSource.AI -> "AI 生成"
        MeaningSource.NONE -> "暂无释义"
        else -> "其他"
    }

    fun cardState(s: CardState): String = when (s) {
        CardState.NEW -> "新卡片"
        CardState.LEARNING -> "学习中"
        CardState.REVIEW -> "复习中"
        CardState.RELEARNING -> "重新学习"
    }

    object Reading {
        const val sources = "我的文章"
        const val sortRecent = "最近"
        const val sortDifficulty = "难度"
        const val importText = "粘贴文本"
        const val importUrl = "网页链接"
        const val importImage = "图片识别"
        const val title = "标题"
        const val titlePlaceholder = "可选，默认取正文开头"
        const val textPlaceholder = "在这里粘贴日语文本…"
        const val urlPlaceholder = "https://…"
        const val analyze = "分析"
        const val analyzing = "分析中…"
        fun coverageValue(ratio: Double) = "已掌握 ${(ratio * 100).roundToInt()}%"
        const val suggestedLevel = "建议水平"
        fun tokenCount(n: Int) = "$n 个词"
        const val furiganaOn = "显示注音"
        const val furiganaOff = "隐藏注音"
        const val deleteSource = "删除文章"
        const val deleteSourceConfirm = "删除后无法恢复，已加入词库的单词不受影响。"
        const val emptySources = "还没有文章"
        const val emptySourcesHint = "粘贴一段日语文本、网页链接，或拍一张照片开始吧"
        const val importWork = "导入作品"
    }

    object Works {
        const val works = "我的作品"
        const val empty = "还没有作品"
        const val emptyHint = "导入整本小说或游戏剧本（.txt），会按章节自动拆分成小节"
        const val import = "导入作品"
        const val importing = "导入中…"
        const val pickFile = "选择 .txt 文件"
        const val changeFile = "更换文件"
        const val modeFile = "文件"
        const val modePaste = "粘贴文本"
        const val titlePlaceholder = "可选，默认取文件名"
        const val pastePlaceholder = "在这里粘贴整本小说或剧本…"
        const val importHint = "按「第N章」、序章、終章、プロローグ、# 标题等行自动分章，每节约 4000 字，导入后在后台逐节分析。支持 UTF-8、UTF-16（带 BOM）、Shift_JIS 编码；文件最大 12 MB，全文最多 200 万字。"
        const val asWork = "作为作品导入（自动分章）"
        const val tooLongHint = "文本超过单篇上限，可以作为作品导入，按章节拆分阅读"
        const val continueReading = "继续阅读"
        const val startReading = "开始阅读"
        const val lastRead = "上次读到"
        const val notReady = "待分析"
        const val toc = "目录"
        const val prev = "上一节"
        const val next = "下一节"
        const val theEnd = "已经是最后一节"
        const val deleteWork = "删除作品"
        const val deleteWorkConfirm = "会删除全部章节，无法恢复；已加入词库的单词不受影响。"
        fun chapters(n: Int) = "$n 章"
        fun parts(n: Int) = "$n 节"
        fun partOf(i: Int, n: Int) = "第 $i / $n 节"
        fun section(i: Int) = "第 $i 节"
        fun analysing(ready: Int, total: Int) = "后台分析中 $ready / $total"
        fun nextTitle(t: String) = "下一节：$t"
        fun chars(n: Int): String = if (n >= 10_000) {
            val w = Math.round(n / 1000.0) / 10.0
            (if (w == Math.floor(w)) w.toLong().toString() else w.toString()) + " 万字"
        } else "%,d 字".format(n)
    }

    object Token {
        const val addToLibrary = "加入词库"
        const val inLibrary = "已在词库"
        const val meanings = "释义"
        const val aiGenerated = "AI 生成"
        const val aiPending = "AI 释义生成中…"
        const val generateAi = "生成 AI 释义"
        const val kanji = "汉字"
        const val noMeaning = "暂无中文释义"
        const val openDetail = "查看详情"
        fun strokes(n: Int) = "$n 画"
    }

    object Lib {
        const val searchPlaceholder = "搜索单词、读音或释义"
        const val sortRecent = "最近添加"
        const val sortDifficulty = "难度"
        const val sortKana = "假名顺序"
        const val filterLevel = "等级"
        const val filterTag = "标签"
        const val filterStatus = "状态"
        const val filterSource = "来源"
        const val empty = "词库还是空的"
        const val emptyHint = "在阅读中点击生词即可加入词库"
        const val reading = "读音"
        const val customMeaning = "自定义释义"
        const val mnemonic = "助记"
        const val tags = "标签"
        const val tagPlaceholder = "输入标签后回车"
        const val examples = "例句"
        const val translationPending = "翻译生成中…"
        const val retranslate = "重新翻译"
        const val editTranslation = "编辑翻译"
        const val deleteWord = "删除单词"
        const val deleteWordConfirm = "单词及其卡片、例句都会被删除。"
        const val deleteExample = "删除例句"
        const val cards = "卡片"
        const val levelProgress = "等级进度"
        const val markLevelKnown = "全部标记为已掌握"
        fun markLevelKnownConfirm(level: String) = "将 $level 列表中的所有单词标记为已掌握（不会生成复习卡片）。"
        fun markLevelKnownDone(created: Int, updated: Int) = "新增 $created 个，更新 $updated 个"
        const val allPos = "全部"
        const val filters = "筛选与排序"
        const val clearFilters = "清除筛选"
        const val sortBy = "排序方式"
        const val anyLevel = "全部等级"
        const val anyStatus = "全部状态"
        const val anyTag = "全部标签"
        const val anySource = "全部来源"
        const val noTags = "还没有标签"
        fun resultCount(n: Int) = "已加载 $n 个"
        const val noResults = "没有符合条件的单词"
        const val noResultsHint = "换个关键词或清除筛选试试"
        const val offlineList = "离线：显示本机缓存的单词"
        const val offlineDetail = "离线：显示本机缓存，暂时无法编辑"
        const val levelProgressEntry = "等级进度"
        const val levelProgressHint = "N5–N1 词汇掌握情况"
        fun statusCounts(learning: Int, known: Int) = "学习中 $learning · 已掌握 $known"
        const val meaning = "释义"
        const val meaningPending = "释义生成中…"
        const val status = "状态"
        const val pos = "词性"
        const val verbClass = "动词类型"
        const val pitch = "声调"
        const val readingRequired = "读音不能为空"
        const val readingInvalid = "读音只能包含假名"
        const val customMeaningPlaceholder = "用自己的话写下释义（会显示在卡片上）"
        const val mnemonicPlaceholder = "帮助记忆的联想、拆字等"
        const val saveChanges = "保存修改"
        const val discardChanges = "放弃修改"
        const val noExamples = "还没有例句"
        const val noExamplesHint = "在阅读中点击单词并加入词库时，会自动保存所在句子"
        const val translationNone = "暂无翻译"
        const val translationAi = "AI 翻译"
        const val translationCustom = "我的翻译"
        const val translationPlaceholder = "输入中文翻译"
        const val deleteExampleConfirm = "确定删除这条例句吗？"
        const val fromSource = "查看原文"
        fun cardDue(whenText: String) = "下次复习：$whenText"
        const val cardDueNow = "已到期"
        fun cardReps(reps: Int, lapses: Int) = "复习 $reps 次 · 遗忘 $lapses 次"
        const val cardSuspended = "已暂停"
        const val noCards = "没有复习卡片（已掌握或忽略的单词不会出现在复习中）"
        const val dictionary = "词典"
        const val common = "常用"
        const val noDictEntry = "词典中没有找到这个词"
        const val otherEntries = "其他词条"
        const val aiGloss = "AI 释义"
        const val kanjiOn = "音读"
        const val kanjiKun = "训读"
        const val kanjiParts = "部件"
        fun kanjiFreq(n: Int) = "常用度 #$n"
        const val tatoeba = "Tatoeba 例句"
        const val addAsExample = "加入我的例句"
        const val addedAsExample = "已加入例句"
        const val dictCredit = "释义：JMdict（© EDRDG, CC BY-SA 4.0）、Tomoshi（Y1Z, CC BY-SA 4.0）、Wiktionary（CC BY-SA）"
        const val kanjiCredit = "汉字：KANJIDIC2 / KRADFILE（© EDRDG, CC BY-SA 4.0）"
        const val tatoebaCredit = "例句：Tatoeba（CC BY 2.0 FR）"
        const val wordDeleted = "单词已删除"
        const val levelsIntro = "按 JLPT 等级查看词汇掌握情况，可以从列表里挑选生词加入词库。"
        const val myLevelMark = "我的水平"
        fun levelBar(inLibrary: Int, known: Int, total: Int) = "共 $total 词，词库 $inLibrary，已掌握 $known"
        const val browseLevel = "浏览词汇"
        const val unlearned = "只看未学"
        const val allWords = "全部"
        const val inLibrary = "已在词库"
        const val addWord = "加入词库"
        const val adding = "加入中…"
        const val addFailed = "加入失败"
        const val levelEmptyUnlearned = "这一级的单词都已经在词库里了"
        const val levelEmpty = "这一级没有单词"
        fun freqRank(n: Int) = "词频 #$n"
        fun markLevelKnownTitle(level: String) = "将 $level 全部标记为已掌握？"
        const val markLevelKnownDoneTitle = "已标记为已掌握"
        fun addedToast(lemma: String) = "已将「$lemma」加入词库"
    }

    object Grammar {
        const val grammar = "语法"
        const val aiTranslated = "AI 翻译"
        const val showEnglish = "查看英文原文"
        const val hideEnglish = "收起英文原文"
        const val translating = "中文说明生成中，先显示英文"
        const val notDetectable = "这个语法点不会在文章里自动标出（规则不可靠或太常见），但可以照常学习和复习。"
        const val attribution = "语法数据：hanabira.org（CC BY 4.0）"
        const val toggleOn = "显示语法标记"
        const val toggleOff = "隐藏语法标记"
        const val panelTitle = "这句话的语法"
        const val none = "没有识别到语法点"
        const val noneHint = "可以试试「AI 解析语法」"
        const val aiExplain = "AI 解析语法"
        const val aiExplaining = "AI 正在分析这句话（本地模型，约 10–30 秒）…"
        const val aiFailed = "AI 分析失败"
        const val aiTranslation = "AI 译文"
        const val aiPoints = "AI 找到的语法"
        const val aiNoPoints = "AI 没有从语法表中找到其他语法点"
        fun tooLong(max: Int) = "句子太长（最多 $max 字）"
        fun count(n: Int) = "$n 个语法点"
        const val add = "加入语法库"
        const val added = "已加入语法库"
        const val inLibrary = "在语法库中"
        const val detail = "查看详情"
        const val formation = "接续"
        const val meaning = "意思"
        const val explanation = "说明"
        const val examples = "例句"
        const val thisSentence = "本句"
        const val usagePrompt = "这句话中标出的语法是什么意思？"
        const val clozePrompt = "空白处应填入什么语法？"
        fun hint(meaning: String) = "提示：$meaning"
        const val note = "笔记"
        const val noSentence = "还没有例句"
        const val libWords = "单词"
        const val libGrammar = "语法"
        const val searchPlaceholder = "搜索语法（日文、中文或英文）"
        const val empty = "语法库还是空的"
        const val emptyHint = "阅读时打开「语法」标记，点下划线即可加入；也可以在等级页面浏览全部语法点"
        const val noMatch = "没有符合条件的语法"
        const val browseAll = "浏览全部语法"
        const val browseAllHint = "按 N5–N1 浏览语法点和掌握情况"
        const val myExamples = "我遇到的句子"
        const val publishedExamples = "例句"
        const val notePlaceholder = "写点什么帮助记忆…"
        const val saveNote = "保存笔记"
        const val noteSaved = "笔记已保存"
        const val cards = "复习卡片"
        const val noCards = "没有复习卡片"
        const val remove = "从语法库移除"
        const val removeConfirm = "移除后，这个语法点的复习记录和例句也会删除。"
        const val removed = "已从语法库移除"
        const val markKnown = "标为已掌握"
        const val markLearning = "重新学习"
        const val ignore = "忽略"
        const val notFound = "找不到这个语法点"
        fun levelsProgress(inLibrary: Int, known: Int, total: Int) = "已学 $inLibrary · 已掌握 $known / 共 $total"
        const val markAllKnown = "整级语法标为已掌握"
        fun markAllConfirm(level: String) = "把 $level 的全部语法点标为已掌握？已掌握的语法不会生成复习卡片。"
        fun markedKnown(n: Int) = "已标记 $n 个语法点"
        const val diffWords = "词汇"
        const val diffGrammar = "语法"
        const val diffOverall = "建议水平"
        fun grammarCount(n: Int) = "$n 处语法"
        const val dailyNewGrammar = "语法每日新卡"
        const val dailyNewGrammarHint = "单独计算，不占用单词的每日新卡数量"
        const val underline = "阅读时默认显示语法标记"
        const val subject = "内容"
        const val subjectAll = "全部"
        const val subjectWords = "只复习单词"
        const val subjectGrammar = "只复习语法"
    }

    object ReviewHome {
        const val start = "开始复习"
        const val todo = "今日待办"
        const val dueLabel = "待复习"
        const val newLabel = "新卡片"
        fun newIntroduced(n: Int, limit: Int) = "今日已学新卡 $n/$limit"
        fun reviewedToday(n: Int) = "今天已复习 $n 张"
        const val allDone = "今天的复习已完成"
        const val allDoneFiltered = "当前筛选范围内没有要复习的卡片"
        const val nothingDueHint = "去阅读里收集更多生词吧"
        const val filtered = "已筛选"
        const val clearFilters = "清除筛选"
        const val showFilters = "展开"
        const val hideFilters = "收起"
        const val noFilters = "全部卡片"
        const val filters = "复习范围"
        const val stats = "复习统计"
        const val statsHint = "每日复习量、记忆保持率"
        const val noCards = "还没有复习卡片"
        const val noCardsHint = "在阅读中点击生词加入词库，就会生成复习卡片"
        const val syncSection = "同步"
        const val moreSection = "更多"
        const val cardTypes = "卡片类型"
        const val allTypes = "全部类型"
        const val pos = "词性"
        const val level = "等级"
        const val tag = "标签"
        const val source = "来源"
        const val noSources = "还没有文章"
        fun sourceFallback(id: Long) = "文章 #$id"
    }

    object Sync {
        const val syncing = "同步中…"
        const val offline = "离线：复习记录会在联网后同步"
        const val failed = "同步失败，稍后会自动重试"
        fun pending(n: Int) = "$n 条复习记录待同步"
        const val allSynced = "复习记录已全部同步"
        fun lastSync(whenText: String) = "上次同步：$whenText"
        const val never = "尚未同步"
        const val syncNow = "立即同步"
    }

    object Session {
        fun rateHint(label: String, interval: String) = "$label，下次复习：${interval}后"
        const val loading = "正在准备卡片…"
        const val newCard = "新卡片"
        const val showAnswer = "显示答案"
        const val undo = "撤销上一张"
        const val undone = "已撤销"
        const val undoFailed = "这条记录已同步，无法撤销"
        const val furiganaOn = "显示注音"
        const val furiganaOff = "隐藏注音"
        const val autoplayOn = "自动播放发音：开"
        const val autoplayOff = "自动播放发音：关"
        const val remainingNew = "新"
        const val remainingLearning = "学习"
        const val remainingReview = "复习"
        const val recognitionPrompt = "这个词是什么意思？"
        const val recallPrompt = "用日语怎么说？"
        const val listeningPrompt = "听发音，回想这个词"
        const val mnemonic = "助记"
        const val example = "例句"
        const val translationPending = "翻译生成中…"
        const val aiPending = "AI 释义生成中…"
        const val noMeaning = "暂无中文释义"
        const val error = "评分保存失败"
    }

    object Summary {
        const val title = "本轮复习完成"
        const val nothing = "没有需要复习的卡片"
        const val nothingHint = "今天的任务都完成了，去阅读里收集更多生词吧"
        const val reviewed = "已复习"
        const val accuracy = "正确率"
        const val newLearned = "新学"
        const val time = "用时"
        const val ratings = "评分分布"
        fun laterDue(n: Int) = "$n 张卡片稍后到期，届时可继续复习"
        const val syncing = "正在同步复习记录…"
        const val synced = "复习记录已同步"
        const val offline = "当前离线，复习记录会在联网后自动同步"
        const val syncFailed = "同步失败，稍后会自动重试"
        const val done = "完成"
        const val continueReview = "继续复习"
        fun moreAvailable(n: Int) = "还有 $n 张卡片可以复习"
        fun minutes(m: Double) = if (m < 1) "不到 1 分钟" else "${m.roundToInt()} 分钟"
    }

    object Stats {
        fun range(days: Int) = "近 $days 天"
        const val retention = "记忆保持率"
        const val retentionHint = "复习阶段卡片中，非「重来」的比例"
        const val totalWords = "词库总数"
        const val learning = "学习中"
        const val known = "已掌握"
        const val periodReviews = "复习次数"
        const val perDay = "日均复习"
        const val againRate = "重来率"
        const val studyDays = "学习天数"
        const val streak = "连续学习"
        fun streakValue(n: Int) = "$n 天"
        const val dailyReviews = "每日复习"
        const val dailyNew = "每日新卡"
        const val seriesPassed = "记住"
        const val seriesAgain = "重来"
        const val table = "按日明细"
        const val tableShow = "查看按日明细"
        const val tableHide = "收起明细"
        const val tableDate = "日期"
        const val tableReviews = "复习"
        const val tableAgain = "重来"
        const val tableNew = "新卡"
        const val offline = "当前离线：只显示本设备记录的复习数据"
        const val noData = "这段时间还没有复习记录"
    }

    object Me {
        const val account = "账号"
        const val learning = "学习"
        const val data = "数据"
        const val other = "其他"
        const val stats = "学习统计"
        const val levels = "等级进度"
        const val settings = "设置"
        const val settingsHint = "我的水平、发音人、每日新卡和卡片类型"
        const val sessions = "登录设备"
        const val sessionsHint = "查看并移除已登录的设备"
        const val changePasswordHint = "修改后其他设备可能需要重新登录"
        const val exportCsv = "导出 CSV"
        const val exportCsvHint = "单词、读音、释义、例句和标签（Excel 可直接打开）"
        const val exportAnki = "导出 Anki 牌组"
        const val exportAnkiHint = "含认读 / 回忆两种卡片的 .apkg 牌组"
        const val exporting = "导出中…"
        const val exportFailed = "导出失败"
        const val admin = "管理后台"
        const val adminHint = "邀请码、用户、任务和服务器状态"
        const val about = "关于 Kotoba"
        const val aboutHint = "版本与数据来源许可"
        fun version(v: String) = "版本 $v"
        const val server = "服务器"
        fun role(admin: Boolean) = if (admin) "管理员" else "用户"
        fun syncPending(n: Int) = "$n 条复习记录待同步"
        const val syncUpToDate = "复习记录已全部同步"
    }

    object Settings {
        const val reading = "阅读"
        const val review = "复习"
        const val audio = "发音"
        const val storage = "存储"
        const val myLevel = "我的水平"
        const val myLevelUnset = "未设置"
        const val myLevelUnsetHint = "未设置时，所有生词都会高亮"
        fun myLevelCurrent(level: String) = "$level 以下的生词只做淡色标记，$level 及以上的生词会高亮"
        const val furiganaDefault = "默认显示注音"
        const val furiganaHint = "打开文章和复习卡片时默认显示假名注音"
        const val dailyNewLimit = "每日新卡上限"
        const val dailyNewLimitHint = "每天最多引入的新卡片数量（0 表示暂停新卡）"
        fun cardsValue(n: Int) = "$n 张"
        const val defaultCardTypes = "默认卡片类型"
        const val defaultCardTypesHint = "加入词库时自动生成的卡片"
        const val cardTypesAtLeastOne = "至少保留一种卡片类型"
        const val voice = "发音人"
        const val voicePreview = "试听"
        const val voicePreviewFailed = "试听失败，请检查服务器连接"
        const val voiceSample = "こんにちは。今日も一緒に日本語を勉強しましょう。"
        const val voiceNotLoaded = "发音人列表尚未加载"
        const val voiceSearchPlaceholder = "搜索角色或风格"
        const val audioCache = "音频缓存"
        fun cacheSize(size: String) = "已缓存 $size"
        const val clearCache = "清除音频缓存"
        const val cacheCleared = "音频缓存已清除"
        const val saveFailed = "设置保存失败"
    }

    object Sessions {
        const val empty = "没有登录中的设备"
        fun createdAt(whenText: String) = "登录于 $whenText"
        const val revokeOthers = "移除其他所有设备"
        fun revokeOthersConfirm(n: Int) = "将移除其他 $n 台设备，它们需要重新登录。"
        const val revokeCurrentHint = "本设备可在「我的」页面退出登录"
        const val revoked = "已移除"
    }

    object Admin {
        const val forbidden = "需要管理员权限"
        const val overview = "概况"
        const val users = "用户"
        const val words = "单词"
        const val sources = "文章"
        const val disk = "磁盘占用"
        const val queue = "队列"
        const val queueEmpty = "队列为空"
        const val services = "服务状态"
        const val invites = "邀请码"
        const val createInvite = "生成邀请码"
        const val expiresInDays = "有效天数"
        const val maxUses = "可用次数"
        fun uses(used: Int, max: Int) = "已使用 $used/$max"
        fun expiresAt(whenText: String) = "到期：$whenText"
        const val inviteCreated = "邀请码已生成并复制"
        const val inviteExpired = "已过期"
        const val inviteUsedUp = "已用完"
        fun inviteDeleteConfirm(code: String) = "删除邀请码 $code？已注册的用户不受影响。"
        const val invitesEmpty = "还没有邀请码"
        fun days(n: Int) = "$n 天"
        fun times(n: Int) = "$n 次"
        const val disabled = "已停用"
        const val disable = "停用"
        const val enable = "启用"
        const val makeAdmin = "设为管理员"
        const val makeUser = "设为普通用户"
        const val you = "我"
        fun createdAt(whenText: String) = "注册于 $whenText"
        fun wordCount(n: Int) = "$n 词"
        fun storageQuota(mb: Int) = "存储 $mb MB"
        fun ocrQuota(used: Int, max: Int) = "今日 OCR $used/$max"
        const val editQuota = "修改配额"
        const val ocrPerDay = "每日 OCR 次数"
        const val storageMb = "存储空间 (MB)"
        const val quotaInvalid = "请输入非负整数"
        fun disableConfirm(name: String) = "停用 $name？该用户将无法登录和同步。"
        fun enableConfirm(name: String) = "重新启用 $name？"
        fun makeAdminConfirm(name: String) = "将 $name 设为管理员？管理员可以管理所有用户和邀请码。"
        fun makeUserConfirm(name: String) = "取消 $name 的管理员权限？"
        const val selfLocked = "不能修改自己的角色或停用自己"
        const val jobs = "任务"
        const val jobsEmpty = "没有任务"
        fun jobUpdated(whenText: String) = "更新于 $whenText"
    }

    object About {
        const val tagline = "为中文母语者打造的日语阅读与生词复习工具"
        const val dataCredits = "数据来源与许可"
        const val voiceCredits = "语音合成"
        const val voiceCreditsHint = "发音由 VOICEVOX 合成，播放处会标注「VOICEVOX:角色名」。各角色的使用条款以 VOICEVOX 官网为准。"
        const val license = "许可"
        const val usage = "用途"
        const val voiceCharacters = "本服务器提供的 VOICEVOX 角色"
        const val shareAlike = "依据各数据的许可条款，Kotoba 对这些数据的改编（如中文释义、等级与难度估计）同样以相同许可提供。"
        const val server = "服务器"

        data class Credit(val name: String, val holder: String, val license: String, val use: String, val url: String?)

        val credits = listOf(
            Credit("JMdict / KANJIDIC2 / KRADFILE", "© EDRDG", "CC BY-SA 4.0", "日语词典、汉字信息与部件", "https://www.edrdg.org/edrdg/licence.html"),
            Credit("Tomoshi", "Y1Z", "CC BY-SA 4.0", "中文释义", null),
            Credit("Wiktionary（经 kaikki.org）", "Wiktionary 贡献者", "CC BY-SA / GFDL", "中文释义补充", "https://kaikki.org"),
            Credit("Tatoeba", "Tatoeba 贡献者", "CC BY 2.0 FR", "例句", "https://tatoeba.org"),
            Credit("JLPT 词汇表", "Jonathan Waller（yomitan-jlpt-vocab）", "CC BY", "JLPT 等级", "https://www.tanos.co.uk/jlpt/"),
            Credit("wordfreq", "Robyn Speer", "CC BY-SA 4.0", "词频与难度估计", "https://github.com/rspeer/wordfreq"),
            Credit("Kanjium", "mifunetoshiro", "CC BY-SA 4.0", "声调（アクセント）", "https://github.com/mifunetoshiro/kanjium"),
            Credit("hanabira.org 日语语法", "hanabira.org", "CC BY 4.0", "语法点、语法等级与例句（中文说明由本地 AI 翻译）", "https://hanabira.org"),
            Credit("VOICEVOX", "Hiroshiba 及各角色权利人", "各角色使用条款", "语音合成", "https://voicevox.hiroshiba.jp"),
        )
    }

    object Errors {
        private val codes = mapOf(
            "invalid_credentials" to "用户名或密码错误",
            "invite_invalid" to "邀请码无效或已过期",
            "username_taken" to "用户名已被占用",
            "token_expired" to "登录已过期",
            "refresh_invalid" to "登录已失效，请重新登录",
            "quota_exceeded" to "已超出今日配额",
            "not_found" to "内容不存在或已被删除",
            "validation" to "输入内容不符合要求",
            "ocr_failed" to "文字识别失败",
            "network" to "网络连接失败，请检查服务器地址和网络",
            "server_url_missing" to "请先设置服务器地址",
            "timeout" to "请求超时",
            "server" to "服务器出错了",
            "empty_text" to "文本不能为空",
            "work_file_too_large" to "文件不能超过 12 MB",
            "work_text_too_long" to "作品最多 2,000,000 字",
            "unknown" to "出现未知错误",
        )
        const val network = "网络连接失败，请检查服务器地址和网络"
        const val server = "服务器出错了"
        const val unknown = "出现未知错误"

        fun forCode(code: String?): String? = code?.let { codes[it] }
    }
}

/**
 * User-facing text of any error from the core, same rules as the Expo `errorMessage`
 * (src/api/errors.ts): a validation error shows its detail; a known code shows only its text;
 * otherwise the problem detail, then the title, else 未知错误.
 */
fun errorMessage(e: Throwable): String = when (e) {
    is CoreException.Network -> if (e.reason == "timeout") Zh.Errors.forCode("timeout")!! else Zh.Errors.network
    // Expo: a failed refresh is ApiError("refresh_invalid").
    is CoreException.Unauthorized -> Zh.Errors.forCode("refresh_invalid")!!
    is CoreException.Server -> {
        val code = e.code ?: "unknown"
        val detail = e.detail?.takeIf { it.isNotEmpty() }
        val known = Zh.Errors.forCode(code)
        when {
            code == "validation" && detail != null -> detail
            known != null -> known
            detail != null -> detail
            e.title.isNotEmpty() -> e.title
            else -> Zh.Errors.unknown
        }
    }
    is CoreException.InvalidInput ->
        if (e.reason == "invalid_server_url") Zh.Auth.serverUrlInvalid else Zh.Errors.forCode(e.reason) ?: Zh.Errors.unknown
    else -> Zh.Errors.unknown
}

fun isNetworkError(e: Throwable): Boolean = e is CoreException.Network
