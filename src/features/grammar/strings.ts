import type { WordStatus } from '@/api/types';

/** Chinese UI strings for grammar (reader, grammar card, library, levels, review). */
export const gz = {
  grammar: '语法',
  aiTranslated: 'AI 翻译',
  showEnglish: '查看英文原文',
  hideEnglish: '收起英文原文',
  translating: '中文说明生成中，先显示英文',
  notDetectable: '这个语法点不会在文章里自动标出（规则不可靠或太常见），但可以照常学习和复习。',
  attribution: '语法数据：hanabira.org（CC BY 4.0）',

  status: {
    new: '未学',
    learning: '学习中',
    known: '已掌握',
    ignored: '已忽略',
  } satisfies Record<WordStatus, string>,

  reader: {
    toggleOn: '显示语法标记',
    toggleOff: '隐藏语法标记',
    sentenceMenu: '整句',
    panelTitle: '这句话的语法',
    none: '没有识别到语法点',
    noneHint: '可以试试「AI 解析语法」',
    aiExplain: 'AI 解析语法',
    aiExplaining: 'AI 正在分析这句话（本地模型，约 10–30 秒）…',
    aiFailed: 'AI 分析失败',
    aiTranslation: 'AI 译文',
    aiPoints: 'AI 找到的语法',
    aiNoPoints: 'AI 没有从语法表中找到其他语法点',
    tooLong: (max: number) => `句子太长（最多 ${max} 字）`,
    count: (n: number) => `${n} 个语法点`,
  },

  sheet: {
    add: '加入语法库',
    added: '已加入语法库',
    inLibrary: '在语法库中',
    detail: '查看详情',
    formation: '接续',
    meaning: '意思',
    explanation: '说明',
    examples: '例句',
    thisSentence: '本句',
  },

  card: {
    grammar: '语法',
    usagePrompt: '这句话中标出的语法是什么意思？',
    clozePrompt: '空白处应填入什么语法？',
    hint: (meaning: string) => `提示：${meaning}`,
    formation: '接续',
    note: '笔记',
    noSentence: '还没有例句',
  },

  library: {
    words: '单词',
    grammar: '语法',
    searchPlaceholder: '搜索语法（日文、中文或英文）',
    empty: '语法库还是空的',
    emptyHint: '阅读时打开「语法」标记，点下划线即可加入；也可以在等级页面浏览全部语法点',
    noMatch: '没有符合条件的语法',
    browseAll: '浏览全部语法',
    browseAllHint: '按 N5–N1 浏览语法点和掌握情况',
    filterAll: '全部',
  },

  detail: {
    title: '语法',
    myExamples: '我遇到的句子',
    publishedExamples: '例句',
    note: '笔记',
    notePlaceholder: '写点什么帮助记忆…',
    saveNote: '保存笔记',
    noteSaved: '笔记已保存',
    cards: '复习卡片',
    noCards: '没有复习卡片',
    remove: '从语法库移除',
    removeConfirm: '移除后，这个语法点的复习记录和例句也会删除。',
    removed: '已从语法库移除',
    markKnown: '标为已掌握',
    markLearning: '重新学习',
    ignore: '忽略',
    openSource: '查看原文',
    notFound: '找不到这个语法点',
  },

  levels: {
    words: '单词',
    grammar: '语法',
    progress: (inLibrary: number, known: number, total: number) => `已学 ${inLibrary} · 已掌握 ${known} / 共 ${total}`,
    markAllKnown: '整级语法标为已掌握',
    markAllConfirm: (level: string) => `把 ${level} 的全部语法点标为已掌握？已掌握的语法不会生成复习卡片。`,
    markedKnown: (n: number) => `已标记 ${n} 个语法点`,
    unlearnedOnly: '只看未学',
  },

  difficulty: {
    words: '词汇',
    grammar: '语法',
    overall: '建议水平',
    grammarCount: (n: number) => `${n} 处语法`,
  },

  settings: {
    dailyNewGrammar: '语法每日新卡',
    dailyNewGrammarHint: '单独计算，不占用单词的每日新卡数量',
    underline: '阅读时默认显示语法标记',
  },

  review: {
    subject: '内容',
    all: '全部',
    words: '只复习单词',
    grammar: '只复习语法',
  },
};
