import type {
  CardType,
  JlptLevel,
  JobStatus,
  MeaningSource,
  OcrMode,
  PosCategory,
  ReviewRating,
  SourceType,
  VerbClass,
  WordStatus,
} from '@/api/types';

/**
 * Simplified-Chinese UI strings. Feature-specific strings that are not here may live in the
 * feature's own folder; shared vocabulary (labels for contract enums, common actions, errors)
 * belongs here.
 */
export const zh = {
  appName: 'Kotoba',

  common: {
    ok: '确定',
    cancel: '取消',
    confirm: '确认',
    save: '保存',
    saved: '已保存',
    saving: '保存中…',
    delete: '删除',
    edit: '编辑',
    done: '完成',
    close: '关闭',
    back: '返回',
    retry: '重试',
    refresh: '刷新',
    loading: '加载中…',
    loadMore: '加载更多',
    noMore: '没有更多了',
    search: '搜索',
    searchPlaceholder: '搜索…',
    filter: '筛选',
    sort: '排序',
    all: '全部',
    none: '无',
    add: '添加',
    added: '已添加',
    copy: '复制',
    copied: '已复制',
    paste: '粘贴',
    share: '分享',
    more: '更多',
    yes: '是',
    no: '否',
    unknown: '未知',
    optional: '可选',
    required: '必填',
    today: '今天',
    yesterday: '昨天',
    daysAgo: (n: number) => `${n} 天前`,
    hoursAgo: (n: number) => `${n} 小时前`,
    minutesAgo: (n: number) => `${n} 分钟前`,
    justNow: '刚刚',
    count: (n: number) => `${n} 个`,
    words: (n: number) => `${n} 个词`,
    chars: (n: number) => `${n} 字`,
    percent: (ratio: number) => `${Math.round(ratio * 100)}%`,
    offline: '当前离线',
    pending: '处理中…',
    generating: '生成中…',
  },

  tabs: {
    reading: '阅读',
    library: '词库',
    review: '复习',
    me: '我的',
  },

  screens: {
    login: '登录',
    importText: '导入文本',
    importImage: '导入图片',
    source: '阅读',
    word: '单词详情',
    grammar: '语法详情',
    levels: '等级进度',
    levelWords: (level: string) => `${level} 词汇`,
    reviewSession: '复习',
    stats: '统计',
    settings: '设置',
    sessions: '登录设备',
    admin: '管理',
    about: '关于',
  },

  auth: {
    serverUrl: '服务器地址',
    serverUrlPlaceholder: '例如 http://192.168.1.10:8080',
    serverUrlHint: '填写家里 NAS 上 Kotoba 服务器的地址',
    serverUrlInvalid: '服务器地址格式不正确',
    serverUnreachable: '无法连接服务器，请检查地址和网络',
    testConnection: '测试连接',
    connectionOk: '连接成功',
    username: '用户名',
    usernameHint: '3–32 位字母、数字或 _ . -',
    password: '密码',
    passwordHint: '至少 8 位',
    passwordConfirm: '确认密码',
    passwordMismatch: '两次输入的密码不一致',
    inviteCode: '邀请码',
    login: '登录',
    register: '注册',
    logout: '退出登录',
    logoutConfirm: '确定要退出登录吗？未同步的复习记录会先尝试同步。',
    toRegister: '没有账号？使用邀请码注册',
    toLogin: '已有账号？去登录',
    changePassword: '修改密码',
    oldPassword: '当前密码',
    newPassword: '新密码',
    passwordChanged: '密码已修改',
    sessionExpired: '登录已过期，请重新登录',
    currentDevice: '当前设备',
    revokeSession: '移除设备',
    revokeSessionConfirm: '移除后该设备需要重新登录。',
    lastSeen: (when: string) => `最近活动：${when}`,
  },

  pos: {
    noun: '名词',
    verb: '动词',
    i_adj: 'い形容词',
    na_adj: 'な形容词',
    adverb: '副词',
    other: '其他',
  } satisfies Record<PosCategory, string>,

  verbClass: {
    godan: '五段',
    ichidan: '一段',
    suru: 'サ变',
    kuru: 'カ变',
  } satisfies Record<Exclude<VerbClass, null>, string>,

  status: {
    new: '未学',
    learning: '学习中',
    known: '已掌握',
    ignored: '已忽略',
  } satisfies Record<WordStatus, string>,

  level: {
    N5: 'N5',
    N4: 'N4',
    N3: 'N3',
    N2: 'N2',
    N1: 'N1',
    beyond: '超纲',
  } satisfies Record<JlptLevel, string>,
  levelEstimatedPrefix: '约',
  levelUnknown: '未分级',
  myLevel: '我的水平',
  myLevelNone: '不设置',

  cardType: {
    recognition: '认读（日→中）',
    recall: '回忆（中→日）',
    listening: '听力（音→词）',
    grammar_usage: '语法用法（例句→意思）',
    grammar_cloze: '语法填空',
  } satisfies Record<CardType, string>,
  cardTypeShort: {
    recognition: '认读',
    recall: '回忆',
    listening: '听力',
    grammar_usage: '语法用法',
    grammar_cloze: '语法填空',
  } satisfies Record<CardType, string>,

  rating: {
    1: '重来',
    2: '困难',
    3: '良好',
    4: '简单',
  } satisfies Record<ReviewRating, string>,

  sourceType: {
    text: '文本',
    url: '网页',
    image: '图片',
    manual: '手动',
  } satisfies Record<SourceType, string>,

  ocrMode: {
    general: '普通',
    manga: '漫画',
  } satisfies Record<OcrMode, string>,

  jobStatus: {
    queued: '排队中',
    running: '识别中',
    done: '完成',
    failed: '失败',
  } satisfies Record<JobStatus, string>,

  meaningSource: {
    custom: '自定义',
    tomoshi: 'Tomoshi',
    wiktionary: 'Wiktionary',
    ai: 'AI 生成',
    none: '暂无释义',
  } satisfies Record<MeaningSource, string>,

  reading: {
    sources: '我的文章',
    sortRecent: '最近',
    sortDifficulty: '难度',
    importText: '粘贴文本',
    importUrl: '网页链接',
    importImage: '图片识别',
    title: '标题',
    titlePlaceholder: '可选，默认取正文开头',
    textPlaceholder: '在这里粘贴日语文本…',
    urlPlaceholder: 'https://…',
    analyze: '分析',
    analyzing: '分析中…',
    coverage: '覆盖率',
    coverageValue: (ratio: number) => `已掌握 ${Math.round(ratio * 100)}%`,
    suggestedLevel: '建议水平',
    tokenCount: (n: number) => `${n} 个词`,
    levelDistribution: '等级分布',
    furigana: '注音',
    furiganaOn: '显示注音',
    furiganaOff: '隐藏注音',
    textTab: '文本',
    imageTab: '图片',
    deleteSource: '删除文章',
    deleteSourceConfirm: '删除后无法恢复，已加入词库的单词不受影响。',
    emptySources: '还没有文章',
    emptySourcesHint: '粘贴一段日语文本、网页链接，或拍一张照片开始吧',
    longPressToSplit: '长按可拆分复合词',
  },

  token: {
    addToLibrary: '加入词库',
    inLibrary: '已在词库',
    changeStatus: '修改状态',
    meanings: '释义',
    aiGenerated: 'AI 生成',
    aiPending: 'AI 释义生成中…',
    generateAi: '生成 AI 释义',
    wiktionary: 'Wiktionary 补充',
    kanji: '汉字',
    examples: '例句',
    noMeaning: '暂无中文释义',
    play: '播放发音',
    openDetail: '查看详情',
    on: '音',
    kun: '训',
    strokes: (n: number) => `${n} 画`,
    grade: (n: number) => `${n} 年级`,
  },

  library: {
    title: '词库',
    searchPlaceholder: '搜索单词、读音或释义',
    sortRecent: '最近添加',
    sortDifficulty: '难度',
    sortKana: '假名顺序',
    filterLevel: '等级',
    filterTag: '标签',
    filterStatus: '状态',
    filterSource: '来源',
    empty: '词库还是空的',
    emptyHint: '在阅读中点击生词即可加入词库',
    reading: '读音',
    customMeaning: '自定义释义',
    mnemonic: '助记',
    tags: '标签',
    addTag: '添加标签',
    tagPlaceholder: '输入标签后回车',
    examples: '例句',
    translation: '翻译',
    translationPending: '翻译生成中…',
    retranslate: '重新翻译',
    editTranslation: '编辑翻译',
    deleteWord: '删除单词',
    deleteWordConfirm: '单词及其卡片、例句都会被删除。',
    deleteExample: '删除例句',
    cards: '卡片',
    levelProgress: '等级进度',
    levelTotal: (n: number) => `共 ${n} 词`,
    levelInLibrary: (n: number) => `词库 ${n}`,
    levelKnown: (n: number) => `已掌握 ${n}`,
    markLevelKnown: '全部标记为已掌握',
    markLevelKnownConfirm: (level: string) =>
      `将 ${level} 列表中的所有单词标记为已掌握（不会生成复习卡片）。`,
    markLevelKnownDone: (created: number, updated: number) =>
      `新增 ${created} 个，更新 ${updated} 个`,
    unlearnedOnly: '只看未学',
  },

  review: {
    title: '复习',
    start: '开始复习',
    due: '待复习',
    newCards: '新卡片',
    dueCount: (n: number) => `待复习 ${n}`,
    newCount: (n: number) => `新卡片 ${n}`,
    nothingDue: '今天的复习已完成',
    nothingDueHint: '去阅读里收集更多生词吧',
    showAnswer: '显示答案',
    again: '重来',
    hard: '困难',
    good: '良好',
    easy: '简单',
    progress: (done: number, total: number) => `${done} / ${total}`,
    sessionDone: '本轮复习完成',
    reviewedCount: (n: number) => `已复习 ${n} 张`,
    filters: '复习范围',
    cardTypes: '卡片类型',
    dailyNewLimit: '每日新卡上限',
    syncing: '同步中…',
    synced: '已同步',
    syncFailed: '同步失败，稍后会自动重试',
    pendingSync: (n: number) => `${n} 条记录待同步`,
    lastSync: (when: string) => `上次同步：${when}`,
    syncNow: '立即同步',
    stats: '统计',
    retention: '记忆保持率',
    totalWords: '总词数',
    learning: '学习中',
    known: '已掌握',
    reviewsPerDay: '每日复习',
    cloze: '例句填空',
    listenPrompt: '听发音，回想这个词',
  },

  audio: {
    play: '播放',
    stop: '停止',
    loading: '加载音频…',
    credit: (speaker: string) => `VOICEVOX:${speaker}`,
    fallback: '系统语音（离线）',
    failed: '无法播放音频',
    voice: '发音人',
  },

  me: {
    title: '我的',
    settings: '设置',
    sessions: '登录设备',
    export: '导出',
    exportCsv: '导出 CSV',
    exportAnki: '导出 Anki 牌组',
    exporting: '导出中…',
    admin: '管理后台',
    about: '关于 Kotoba',
    version: (v: string) => `版本 ${v}`,
    server: '服务器',
    role: { admin: '管理员', user: '用户' },
  },

  settings: {
    myLevel: '我的水平',
    myLevelHint: '阅读时低于此等级的生词只做淡色标记',
    voice: '发音人',
    dailyNewLimit: '每日新卡上限',
    furiganaDefault: '默认显示注音',
    defaultCardTypes: '默认卡片类型',
    defaultCardTypesHint: '加入词库时自动生成的卡片',
    clearAudioCache: '清除音频缓存',
    audioCacheCleared: '音频缓存已清除',
  },

  admin: {
    invites: '邀请码',
    createInvite: '生成邀请码',
    expiresInDays: '有效天数',
    maxUses: '可用次数',
    uses: (used: number, max: number) => `已使用 ${used}/${max}`,
    expiresAt: (when: string) => `到期：${when}`,
    users: '用户',
    disabled: '已停用',
    disable: '停用',
    enable: '启用',
    makeAdmin: '设为管理员',
    makeUser: '设为普通用户',
    quota: '配额',
    ocrPerDay: '每日 OCR 次数',
    storageMb: '存储空间 (MB)',
    wordCount: (n: number) => `${n} 词`,
    ocrToday: (n: number) => `今日 OCR ${n}`,
    jobs: '任务',
    stats: '统计',
    queue: '队列',
    diskMb: (n: number) => `磁盘占用 ${n} MB`,
  },

  about: {
    title: '关于',
    dataCredits: '数据来源与许可',
    voiceCredits: '语音合成',
    voiceCreditsHint: '发音由 VOICEVOX 合成，播放处会标注「VOICEVOX:角色名」。各角色的使用条款以 VOICEVOX 官网为准。',
    /** Data sources shown on the About page (name, holder, license, what Kotoba uses it for). */
    credits: [
      { name: 'JMdict / KANJIDIC2 / KRADFILE', holder: '© EDRDG', license: 'CC BY-SA 4.0', use: '日语词典、汉字信息与部件', url: 'https://www.edrdg.org/edrdg/licence.html' },
      { name: 'Tomoshi', holder: 'Y1Z', license: 'CC BY-SA 4.0', use: '中文释义', url: null },
      { name: 'Wiktionary（经 kaikki.org）', holder: 'Wiktionary 贡献者', license: 'CC BY-SA / GFDL', use: '中文释义补充', url: 'https://kaikki.org' },
      { name: 'Tatoeba', holder: 'Tatoeba 贡献者', license: 'CC BY 2.0 FR', use: '例句', url: 'https://tatoeba.org' },
      { name: 'JLPT 词汇表', holder: 'Jonathan Waller（yomitan-jlpt-vocab）', license: 'CC BY', use: 'JLPT 等级', url: 'https://www.tanos.co.uk/jlpt/' },
      { name: 'wordfreq', holder: 'Robyn Speer', license: 'CC BY-SA 4.0', use: '词频与难度估计', url: 'https://github.com/rspeer/wordfreq' },
      { name: 'Kanjium', holder: 'mifunetoshiro', license: 'CC BY-SA 4.0', use: '声调（アクセント）', url: 'https://github.com/mifunetoshiro/kanjium' },
      { name: 'hanabira.org 日语语法', holder: 'hanabira.org', license: 'CC BY 4.0', use: '语法点、语法等级与例句（中文说明由本地 AI 翻译）', url: 'https://hanabira.org' },
      { name: 'VOICEVOX', holder: 'Hiroshiba 及各角色权利人', license: '各角色使用条款', use: '语音合成', url: 'https://voicevox.hiroshiba.jp' },
    ] as readonly { name: string; holder: string; license: string; use: string; url: string | null }[],
  },

  sync: {
    title: '同步',
    syncing: '同步中…',
    synced: '已同步',
    offline: '离线：复习记录会在联网后同步',
    failed: '同步失败，稍后会自动重试',
    pending: (n: number) => `${n} 条复习记录待同步`,
    lastSync: (when: string) => `上次同步：${when}`,
    never: '尚未同步',
    syncNow: '立即同步',
    localOnlyWeb: '当前浏览器无法使用本地数据库，复习数据只保存在本页面中',
  },

  errors: {
    invalid_credentials: '用户名或密码错误',
    invite_invalid: '邀请码无效或已过期',
    username_taken: '用户名已被占用',
    token_expired: '登录已过期',
    refresh_invalid: '登录已失效，请重新登录',
    quota_exceeded: '已超出今日配额',
    not_found: '内容不存在或已被删除',
    validation: '输入内容不符合要求',
    ocr_failed: '文字识别失败',
    network: '网络连接失败，请检查服务器地址和网络',
    server_url_missing: '请先设置服务器地址',
    timeout: '请求超时',
    server: '服务器出错了',
    unknown: '出现未知错误',
    sharing_unavailable: '此设备不支持分享文件',
    db_unavailable: '本地数据库不可用',
    aborted: '已取消',
  },
} as const;

export type Strings = typeof zh;

// ---------------------------------------------------------------------------------------------
// Label helpers for contract enums
// ---------------------------------------------------------------------------------------------

export function posLabel(pos: PosCategory | null | undefined): string {
  return pos ? zh.pos[pos] : zh.pos.other;
}

export function verbClassLabel(vc: VerbClass): string | null {
  return vc ? zh.verbClass[vc] : null;
}

export function statusLabel(status: WordStatus): string {
  return zh.status[status];
}

/** "N2", "约N2" when estimated, "超纲" for beyond, "未分级" for null. */
export function levelLabel(level: JlptLevel | null | undefined, estimated = false): string {
  if (!level) return zh.levelUnknown;
  const base = zh.level[level];
  return estimated ? `${zh.levelEstimatedPrefix}${base}` : base;
}

export function cardTypeLabel(type: CardType, short = false): string {
  return short ? zh.cardTypeShort[type] : zh.cardType[type];
}

export function ratingLabel(rating: ReviewRating): string {
  return zh.rating[rating];
}
