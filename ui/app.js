import { ICONS } from "./icons.js";

let API_BASE =
  (window.location.protocol === "http:" || window.location.protocol === "https:") &&
  window.location.hostname !== "tauri.localhost" &&
  !window.__TAURI_INTERNALS__
    ? ""
    : "http://127.0.0.1:18787";

let latestUpdateInfo = null;

const TRANSLATIONS = {
  ar: {
    appTitle: "AuraBridge",
    appSubtitle: "جسر Gemini و OpenAI و Anthropic",
    btnPartnerCredit: "$175 رصيد مجاني + $25 يومياً",
    online: "متصل على 18787",
    offline: "غير متصل",
    themeDark: "داكن",
    themeLight: "فاتح",
    btnLang: "English",
    btnRestart: "إعادة تحميل الجسر",
    btnProbeModels: "فحص النماذج حياً",
    btnRefreshNow: "تحديث البيانات",
    btnViewAgentStats: "عرض إحصائيات كل وكيل",
    btnResetStats: "تصفير الإحصائيات",
    btnClearLogs: "مسح السجل",
    btnRetry: "إعادة المحاولة",
    btnShow: "إظهار",
    btnHide: "إخفاء",
    btnCopy: "نسخ",
    btnRerunProbe: "إعادة الفحص",
    orbReady: "جاهز",
    orbProbing: "يفحص...",
    orbOffline: "متوقف",
    tabUsage: "المؤشرات العامة",
    tabAccount: "حساب المنصة والمفاتيح",
    tabProviders: "المزودون والتبديل",
    tabOptimizer: "السياق والمفتاح المحلي",
    tabApps: "التطبيقات المرتبطة",
    tabAgents: "إحصائيات الوكلاء",
    tabLogs: "سجل الطلبات المباشر",
    tabShield: "الدرع والتشخيص",
    dockUsage: "المؤشرات",
    dockAccount: "الحساب",
    dockProviders: "المزودون",
    dockOptimizer: "السياق",
    dockApps: "التطبيقات",
    dockLogs: "السجل",
    offlineBannerText: "تعذر الاتصال بخادم الجسر المحلي على المنفذ 18787. تأكد من تشغيل الخدمة ثم أعد المحاولة.",
    heroTitle: "جسر النماذج الشامل عالي التوافر",
    heroSubtitle: "ترجمة فورية بين Gemini Native و Anthropic Messages و OpenAI Responses/Chat مع تبديل تلقائي بين المزودين، مفتاح جسر محلي معزول، ومُحسّن السياق الذكي.",
    overviewLivePlatformTitle: "الرصيد الفعلي من المنصة (AgentRouter / New-API)",
    btnDailyCheckin: "تسجيل الدخول اليومي",
    btnManageAccount: "إدارة الحساب والمفاتيح",
    lblCurrentBalance: "الرصيد الحالي",
    lblConsumption: "الاستهلاك الفعلي",
    lblPlatformReqs: "طلبات المنصة",
    lblDefaultGroup: "المجموعة الافتراضية",
    statTotalRequests: "إجمالي الطلبات",
    statTotalTokens: "إجمالي التوكنات",
    statOptimizerSaved: "الموفّر بالكاش والمحسّن",
    statShieldSaves: "إنقاذ الدرع والتبديل",
    sectionModelUsage: "توزيع استهلاك النماذج",
    sectionModelUsageSub: "الاستهلاك الفعلي المسجل لكل فئة نموذج",
    tierOpus: "Opus Tier (الرئيسي)",
    tierSonnet: "Sonnet Tier (المتوازن)",
    tierHaiku: "Haiku Tier (الوكلاء والمهام الخفيفة)",
    tokensWord: "التوكنات",
    sectionAccountTitle: "ربط حساب المنصة (AgentRouter / New-API)",
    sectionAccountSub: "معرفة الرصيد والاستهلاك الحقيقي، مزامنة النماذج المتاحة، إنشاء وضبط مفاتيح API، وجدولة تسجيل الدخول اليومي",
    btnSyncPlatform: "تحديث بيانات الحساب",
    lblDailyCheckinStatus: "حالة الرصيد اليومي",
    platCredsTitle: "إعدادات System Access Token",
    platCredsSub: "من لوحة المنصة ← Security Settings ← Generate Token",
    btnOpenConsole: "فتح لوحة المنصة",
    lblPlatformUrl: "عنوان المنصة (Base URL)",
    lblPlatformUserId: "معرّف المستخدم (New-Api-User ID)",
    lblSystemToken: "System Access Token (اتركه فارغاً للإبقاء على الحالي)",
    lblAutoDailyCheckin: "تسجيل دخول يومي تلقائي للرصيد (كل 24 ساعة)",
    lblAutoDailyCheckinDesc: "يستدعي API الرسمي /api/user/checkin و /api/user/self ويُنبّهك فوراً إن تطلب الموقع تحقق متصفح",
    lblAutoSyncModels: "مزامنة النماذج المتاحة تلقائياً",
    lblAutoSyncModelsDesc: "جلب قائمة النماذج الحية مثل gemini-4-neon و deepseek-v4.1-flash وتحديث كتالوج الجسر",
    btnSavePlatform: "حفظ واختبار ربط الحساب",
    platModelsTitle: "النماذج المتاحة فعلياً في حسابك",
    btnRefreshModels: "تحديث",
    btnAutoMap: "توزيع تلقائي للفئات",
    platModelsEmpty: "اربط System Access Token ثم اضغط «تحديث» لعرض النماذج المتاحة في حسابك مباشرة.",
    platTokensTitle: "إدارة مفاتيح API على المنصة وضبط نماذجها",
    platTokensSub: "إنشاء مفاتيح جديدة، تقييد/تحديث النماذج المسموحة لكل مفتاح، أو ربط أي مفتاح مباشرة بمزود الجسر",
    btnRefreshTokens: "جلب المفاتيح",
    btnNewPlatformToken: "إنشاء مفتاح جديد",
    lblCreateNewToken: "إنشاء مفتاح API جديد على المنصة",
    lblTokenName: "اسم المفتاح",
    lblTokenGroup: "المجموعة (Group)",
    lblTokenQuota: "الحد الأقصى للرصيد ($ USD)",
    lblUnlimitedQuota: "رصيد غير محدود (Unlimited)",
    lblRestrictModels: "تحديد نماذج معينة لهذا المفتاح (Model Limits)",
    lblPickAllowedModels: "اختر النماذج المسموحة للمفتاح",
    btnSavePlatformToken: "حفظ المفتاح على المنصة",
    colTokenName: "الاسم",
    colTokenKey: "المفتاح",
    colTokenQuota: "المتبقي / المستهلك",
    colTokenModels: "النماذج المسموحة",
    colTokenActions: "إجراءات",
    platTokensEmpty: "اضغط «جلب المفاتيح» لعرض مفاتيح حسابك.",
    platLogsTitle: "سجل الاستهلاك الفعلي من المنصة (/api/log/self)",
    platLogsSub: "آخر 25 عملية محاسبة مسجلة مباشرة في حسابك",
    colCostUsd: "التكلفة ($)",
    platLogsEmpty: "اضغط «تحديث البيانات» لجلب سجل الفوترة الفعلي من المنصة.",
    sectionProvidersTitle: "تعدد المزودين والتبديل التلقائي (Failover Pool)",
    sectionProvidersSub: "اربط AgentRouter مع Google Gemini و OpenRouter و DeepSeek و OpenAI و Anthropic و Ollama للتبديل التلقائي بدون توقف",
    btnResetCircuits: "إعادة تفعيل الجميع",
    btnAddProvider: "إضافة مزود جديد",
    editorAddProviderTitle: "إضافة أو تعديل مزود في سلسلة التبديل",
    editorPresetsHint: "اختر قالباً جاهزاً لتعبئة العنوان والبروتوكول والنماذج تلقائياً:",
    btnNewBlank: "نموذج جديد",
    lblProvName: "اسم المزود",
    lblProvProtocol: "بروتوكول الاتصال (Architecture)",
    lblProvKind: "نوع المزود",
    lblProvPriority: "الأولوية (1 = الأعلى، 2 = احتياطي أول...)",
    lblUpstreamUrl: "عنوان المزود (Base URL)",
    lblApiKey: "مفتاح المزود السري (يُحفظ داخلياً ولا يُشارك مع التطبيقات)",
    lblOpusModel: "نموذج فئة Opus (المهام الهندسية المعقدة)",
    lblSonnetModel: "نموذج فئة Sonnet (المهام المتوازنة)",
    lblHaikuModel: "نموذج فئة Haiku (الوكلاء والمهام الخفيفة)",
    lblProvCooldown: "مدة التهدئة عند التعطل (ثانية)",
    btnSaveProviderEntry: "حفظ المزود في سلسلة التبديل",
    globalReasoningTitle: "إعدادات التفكير العامة (Gemini ThinkingConfig + OpenAI Reasoning)",
    lblReasoningEffort: "مستوى التفكير الافتراضي",
    lblReasoningSummary: "ملخص التفكير (Include Thoughts)",
    btnSaveReasoning: "حفظ إعدادات التفكير",
    sectionOptTitle: "ضبط السياق وتقليل التوكن + خزنة المفتاح المحلي",
    sectionOptSub: "آليات ذكية لضغط السياق دون كسر الأدوات، مع مفتاح جسر محلي معزول يحمي مفاتيحك الحقيقية بالكامل",
    localVaultTitle: "مفتاح الجسر المحلي المعزول (Local Bridge Key)",
    localVaultSub: "تتصل التطبيقات بهذا المفتاح فقط — مفاتيحك الحقيقية تبقى داخل الجسر ولا تُكتب في ملفات التطبيقات أبداً",
    lblRequireLocalAuth: "فرض المصادقة بالمفتاح المحلي (موصى به)",
    lblRequireLocalAuthDesc: "يرفض أي طلب محلي لا يحمل مفتاح AuraBridge المحلي الخاص بك",
    lblPrimaryLocalKey: "المفتاح المحلي الرئيسي للتطبيقات",
    btnRotateKey: "تدوير",
    btnSyncAllApps: "تحديث ومزامنة جميع التطبيقات بالمفتاح المحلي",
    lblExtraLocalKeys: "مفاتيح محلية إضافية لكل تطبيق (اختياري)",
    btnCreateKey: "إنشاء",
    ctxOptTitle: "مُحسّن السياق وتقليل استهلاك التوكن",
    lblOptPreset: "وضع التحسين السريع (Presets)",
    presetOff: "إيقاف (Off)",
    presetBalanced: "متوازن (Balanced)",
    presetAggressive: "مكثّف (Aggressive)",
    optDedupTitle: "إزالة مخرجات الأدوات المكررة (SHA-256 Dedup)",
    optDedupDesc: "يُبقي أحدث قراءة لأي ملف متطابق ويستبدل النسخ القديمة بإشارة خفيفة (توفير ضخم بلا فقدان)",
    optPruneTitle: "تقليم مخرجات الأدوات القديمة (Head + Tail)",
    optPruneDesc: "يحمي أحدث الدورات بالكامل ويقلّم سجلات البناء والبحث القديمة مع إبقاء البداية والنهاية",
    optSlimTitle: "تنحيف مخططات أدوات MCP (Schema Slimming)",
    optSlimDesc: "يزيل الشروحات الطويلة والأمثلة الزائدة المتكررة في كل طلب",
    optTrimTitle: "ضغط المسافات والأسطر الفارغة الزائدة",
    optTrimDesc: "ينظف الفراغات خارج كتل الأكواد دون المساس بالتنسيق البرمجي",
    optSmartThinkTitle: "موازنة التفكير التلقائية (Smart Thinking Budget)",
    optSmartThinkDesc: "يخفض ميزانية التفكير تلقائياً للأسئلة القصيرة والعناوين غير الهندسية",
    lblKeepTurns: "عدد الدورات الأخيرة المحمية",
    lblOldToolChars: "أقصى طول لمخرج أداة قديم (حرف)",
    lblMaxContextTokens: "سقف السياق للضغط التلقائي (0 = مفتوح)",
    lblMaxToolDesc: "أقصى طول لوصف الأداة (حرف)",
    btnSaveOptimizer: "حفظ إعدادات ضبط السياق",
    sectionAppsTitle: "التطبيقات المكتشفة والمزامنة الآمنة بالمفتاح المحلي",
    sectionAppsSub: "جميع التطبيقات ترتبط بمفتاح الجسر المحلي فقط (ab-local-...) بينما يدير الجسر التبديل بين المزودين داخلياً",
    appClaudeCodeTitle: "Claude Code CLI",
    appClaudeCodeDesc: "الطرفية وتكامل المطورين",
    appGeminiCliTitle: "Google Gemini CLI",
    appGeminiCliDesc: "عميل Gemini الرسمي (/v1beta/models)",
    appDshTitle: "DeepSeek Harness",
    appDshDesc: "عميل سطح المكتب (dsh / pi-ai)",
    appClaudeDesktopTitle: "Claude Desktop",
    appClaudeDesktopDesc: "تطبيق سطح المكتب (Claude-3p)",
    lblConfigPath: "ملف الإعدادات",
    lblKeyIsolation: "عزل المفتاح",
    lblCapabilities: "القدرات المفعّلة",
    lblProtocol: "البروتوكول",
    lblGateway: "البوابة المباشرة",
    lblDirectMode: "الوضع المباشر",
    directGatewayOk: "مربوط مباشرة بالجسر",
    btnApplyCode: "مزامنة Claude Code بالمفتاح المحلي",
    btnApplyGemini: "مزامنة Gemini CLI بالمفتاح المحلي",
    btnApplyDsh: "مزامنة DeepSeek Harness",
    btnApplyDesktop: "تطبيق الإعدادات على Claude Desktop",
    universalConnectTitle: "الربط السريع لأي تطبيق آخر (Cursor • Cline • Roo • OpenAI / Gemini / Anthropic SDK)",
    universalConnectSub: "استخدم الروابط التالية مع المفتاح المحلي المعزول ليحصل تطبيقك على التبديل التلقائي وضغط السياق",
    btnCopyLocalKey: "نسخ المفتاح المحلي",
    sectionAgentsTitle: "إحصائيات كل وكيل وعميل بالتفصيل",
    sectionAgentsSub: "تتبع استهلاك التوكنات، نسبة الكاش، متوسط زمن الاستجابة، والنماذج المستخدمة لكل وكيل على حدة",
    agentsEmptyTitle: "لم يُسجّل نشاط للوكلاء بعد",
    agentsEmptySub: "عند تشغيل أي طلب عبر Claude Code أو Gemini CLI أو DeepSeek Harness أو Cursor ستظهر بطاقة إحصائيات تفصيلية لكل وكيل هنا.",
    agentComparisonTitle: "جدول المقارنة التفصيلي بين الوكلاء",
    colAgent: "الوكيل / التطبيق",
    colReqs: "الطلبات",
    colErrs: "الأخطاء",
    colInTokens: "دخول",
    colOutTokens: "خروج",
    colCacheHit: "توفير الكاش",
    colAvgLatency: "متوسط الزمن",
    colLastSeen: "آخر نشاط",
    sectionRecentLogs: "سجل الطلبات المباشر",
    sectionRecentLogsSub: "مراقبة المزود والبروتوكول والنماذج والتوكنات الموفّرة لكل طلب لحظة بلحظة",
    filterAllClients: "كل الوكلاء",
    filterAllModels: "كل النماذج",
    logsEmptyTitle: "لا توجد طلبات مسجلة تطابق التصفية",
    logsEmptySub: "عند استخدام Claude Code أو Gemini CLI أو DeepSeek Harness أو تشغيل فحص النماذج المباشر ستظهر السجلات الدقيقة هنا.",
    colTime: "الوقت",
    colClient: "الوكيل",
    colProvider: "المزود / البروتوكول",
    colModel: "النموذج",
    colStatus: "الحالة",
    colTokens: "دخول / خروج / كاش / موفّر",
    colLatency: "الزمن",
    sectionShieldTitle: "درع الحماية ومصفوفة القدرات",
    sectionShieldSub: "ضبط إعادة المحاولة التلقائية وحالة دعم Gemini و OpenAI و Anthropic",
    shieldTuningTitle: "ضبط معايير درع Pre-Commit SSE",
    lblMaxRetries: "أقصى عدد محاولات (Retries)",
    lblHeadroom: "هامش توكنات التفكير (Headroom)",
    lblRetryDelay: "تأخير المحاولة الأساسي (ms)",
    lblConcurrency: "أقصى طلبات ثقيلة متزامنة",
    btnSaveShield: "حفظ معايير الدرع",
    capMatrixTitle: "مصفوفة دعم البروتوكولات والقدرات",
    matGeminiNative: "معمارية Google Gemini (v1beta + ThoughtSignature)",
    matMultiFailover: "التبديل التلقائي بين عدة مزودين (Failover)",
    matLocalKey: "عزل المفتاح المحلي (Local Bridge Auth)",
    matVision: "الصور واللقطات و PDF والصوت (Gemini)",
    matThinking: "مستويات التفكير (ThinkingConfig + Reasoning)",
    matContextOpt: "ضغط السياق وتقليل استهلاك التوكن",
    matSupported: "مدعوم بالكامل",
    probeModalTitle: "نتيجة الفحص الحي للنماذج",
    probeModalSub: "اختبار فعلي مباشر لكل نموذج ببروتوكوله الفعلي (Gemini / Chat / Responses / Anthropic)",
    statusConnected: "مفعّل ومتصل",
    statusPending: "بحاجة للمزامنة",
    statusNotFound: "غير مثبت",
    toastDesktopApplied: "تم تطبيق الإعدادات على Claude Desktop بالمفتاح المحلي المعزول.",
    toastCodeApplied: "تمت مزامنة Claude Code بالمفتاح المحلي المعزول.",
    toastGeminiApplied: "تمت مزامنة Google Gemini CLI بالمفتاح المحلي المعزول.",
    toastDshApplied: "تم تحديث DeepSeek Harness بالمفتاح المحلي وبروتوكول الجسر.",
    toastShieldSaved: "تم حفظ معايير درع الحماية.",
    toastCleared: "تم تصفير السجلات والإحصائيات.",
    toastRestarted: "تم إعادة تحميل إعدادات الجسر.",
    btnCheckUpdate: "تحديثات",
    btnInstallUpdate: "تحديث وتثبيت الآن",
    updatesCardTitle: "الإصدار والتحديث التلقائي عبر GitHub",
    lblCurrentVersion: "الإصدار المثبت حالياً",
    lblLatestVersion: "أحدث إصدار على GitHub",
    lblGithubRepo: "المستودع مفتوح المصدر",
    btnCheckUpdatesFull: "التحقق من التحديثات الآن",
    updateUpToDate: "أنت تستخدم أحدث إصدار بالفعل.",
    updateChecking: "جاري التحقق من تحديثات GitHub...",
    updateInstalling: "جاري تنزيل التحديث وتثبيته...",
  },
  en: {
    appTitle: "AuraBridge",
    appSubtitle: "Universal Gemini • OpenAI • Anthropic Bridge",
    btnPartnerCredit: "$175 Free Credit + $25/Day",
    online: "Online on 18787",
    offline: "Offline",
    themeDark: "Dark",
    themeLight: "Light",
    btnLang: "العربية",
    btnRestart: "Reload Bridge",
    btnProbeModels: "Live Probe Models",
    btnRefreshNow: "Refresh Now",
    btnViewAgentStats: "View Per-Agent Stats",
    btnResetStats: "Reset Stats",
    btnClearLogs: "Clear Logs",
    btnRetry: "Retry Connection",
    btnShow: "Show",
    btnHide: "Hide",
    btnCopy: "Copy",
    btnRerunProbe: "Re-run Probe",
    orbReady: "Ready",
    orbProbing: "Probing...",
    orbOffline: "Offline",
    tabUsage: "Overview & Models",
    tabAccount: "Platform Account & Keys",
    tabProviders: "Providers & Failover",
    tabOptimizer: "Context & Local Key",
    tabApps: "Connected Apps",
    tabAgents: "Agent Analytics",
    tabLogs: "Live Request Logs",
    tabShield: "Shield & Matrix",
    dockUsage: "Overview",
    dockAccount: "Account",
    dockProviders: "Providers",
    dockOptimizer: "Optimizer",
    dockApps: "Apps",
    dockLogs: "Logs",
    offlineBannerText: "Cannot reach local bridge on port 18787. Verify the daemon is running and retry.",
    heroTitle: "Universal High-Availability AI Bridge",
    heroSubtitle: "Lossless translation across Gemini Native, Anthropic Messages, and OpenAI Responses/Chat with automatic multi-provider failover, isolated local bridge keys, and smart context compression.",
    overviewLivePlatformTitle: "Live Platform Balance (AgentRouter / New-API)",
    btnDailyCheckin: "Daily Check-In",
    btnManageAccount: "Manage Account & Keys",
    lblCurrentBalance: "Current Balance",
    lblConsumption: "Total Consumption",
    lblPlatformReqs: "Platform Requests",
    lblDefaultGroup: "Default Group",
    statTotalRequests: "Total Requests",
    statTotalTokens: "Total Tokens",
    statOptimizerSaved: "Cache + Optimizer Saved",
    statShieldSaves: "Shield & Failover Saves",
    sectionModelUsage: "Model Consumption Breakdown",
    sectionModelUsageSub: "Recorded live usage per model tier",
    tierOpus: "Opus Tier (Primary)",
    tierSonnet: "Sonnet Tier (Balanced)",
    tierHaiku: "Haiku Tier (Subagents & Fast)",
    tokensWord: "Tokens",
    sectionAccountTitle: "Platform Account Management (AgentRouter / New-API)",
    sectionAccountSub: "Live balance & spending, real-time model discovery, API key creation/model scoping, and scheduled daily check-in",
    btnSyncPlatform: "Refresh Account",
    lblDailyCheckinStatus: "Daily Bonus Status",
    platCredsTitle: "System Access Token Credentials",
    platCredsSub: "Dashboard → Security Settings → Generate Token",
    btnOpenConsole: "Open Dashboard",
    lblPlatformUrl: "Platform Base URL",
    lblPlatformUserId: "User ID (New-Api-User header)",
    lblSystemToken: "System Access Token (leave blank to keep current)",
    lblAutoDailyCheckin: "Auto Daily Check-In (every 24h)",
    lblAutoDailyCheckinDesc: "Calls official /api/user/checkin & /api/user/self and alerts you if browser verification is needed",
    lblAutoSyncModels: "Auto-Sync Available Models",
    lblAutoSyncModelsDesc: "Fetches live models like gemini-4-neon & deepseek-v4.1-flash into your bridge catalog",
    btnSavePlatform: "Save & Connect Account",
    platModelsTitle: "Live Available Models on Account",
    btnRefreshModels: "Refresh",
    btnAutoMap: "Auto-Map Tiers",
    platModelsEmpty: "Configure your System Access Token and click Refresh to fetch live account models.",
    platTokensTitle: "Platform API Keys & Model Restrictions",
    platTokensSub: "Create new API keys, edit allowed models per key, or bind any key directly to the bridge provider",
    btnRefreshTokens: "Load Keys",
    btnNewPlatformToken: "Create New Key",
    lblCreateNewToken: "Create New Platform API Key",
    lblTokenName: "Key Name",
    lblTokenGroup: "Group",
    lblTokenQuota: "Quota Limit ($ USD)",
    lblUnlimitedQuota: "Unlimited Quota",
    lblRestrictModels: "Restrict Allowed Models (Model Limits)",
    lblPickAllowedModels: "Select Allowed Models",
    btnSavePlatformToken: "Save Key on Platform",
    colTokenName: "Name",
    colTokenKey: "Key",
    colTokenQuota: "Remain / Used",
    colTokenModels: "Allowed Models",
    colTokenActions: "Actions",
    platTokensEmpty: "Click Load Keys to list your account API keys.",
    platLogsTitle: "Live Platform Usage Logs (/api/log/self)",
    platLogsSub: "Latest 25 billing entries directly from your account",
    colCostUsd: "Cost ($)",
    platLogsEmpty: "Click Refresh Now to load live billing logs from the platform.",
    sectionProvidersTitle: "Multi-Provider Pool & Seamless Failover",
    sectionProvidersSub: "Combine AgentRouter with Google Gemini, OpenRouter, DeepSeek, OpenAI, Anthropic, and Ollama for zero-downtime routing",
    btnResetCircuits: "Reset All Circuits",
    btnAddProvider: "Add Provider",
    editorAddProviderTitle: "Add or Edit Failover Provider",
    editorPresetsHint: "Pick a preset to pre-fill URL, protocol, and tier models:",
    btnNewBlank: "New Form",
    lblProvName: "Provider Name",
    lblProvProtocol: "Protocol Architecture",
    lblProvKind: "Provider Kind",
    lblProvPriority: "Priority (1 = Primary, 2 = First Backup...)",
    lblUpstreamUrl: "Provider Base URL",
    lblApiKey: "Provider Secret API Key (kept internal, never exposed to apps)",
    lblOpusModel: "Opus Tier Model",
    lblSonnetModel: "Sonnet Tier Model",
    lblHaikuModel: "Haiku Tier Model",
    lblProvCooldown: "Failure Cooldown (seconds)",
    btnSaveProviderEntry: "Save Provider to Pool",
    globalReasoningTitle: "Global Reasoning Settings (Gemini ThinkingConfig + OpenAI Reasoning)",
    lblReasoningEffort: "Default Reasoning Effort",
    lblReasoningSummary: "Reasoning Summary / Thoughts",
    btnSaveReasoning: "Save Reasoning Settings",
    sectionOptTitle: "Context Optimizer & Isolated Local Bridge Key",
    sectionOptSub: "Lossless tool-aware context compression + generated local keys so your real provider secrets never touch app configs",
    localVaultTitle: "Isolated Local Bridge Key Vault",
    localVaultSub: "Connected apps authenticate only with this local key — real upstream API keys stay inside AuraBridge",
    lblRequireLocalAuth: "Require Local Bridge Key Authentication (Recommended)",
    lblRequireLocalAuthDesc: "Rejects local inference calls without a valid AuraBridge local key",
    lblPrimaryLocalKey: "Primary Local Bridge Key",
    btnRotateKey: "Rotate",
    btnSyncAllApps: "Sync All Detected Apps with Local Key",
    lblExtraLocalKeys: "Extra Per-App Local Keys (Optional)",
    btnCreateKey: "Create",
    ctxOptTitle: "Context Optimizer & Token Saver",
    lblOptPreset: "Optimization Preset",
    presetOff: "Off",
    presetBalanced: "Balanced",
    presetAggressive: "Aggressive",
    optDedupTitle: "Duplicate Tool-Output Deduplication (SHA-256)",
    optDedupDesc: "Keeps the newest copy of repeated file reads and replaces older copies with a compact reference",
    optPruneTitle: "Old Tool-Result Head+Tail Pruning",
    optPruneDesc: "Protects recent turns completely while compacting older giant logs/outputs",
    optSlimTitle: "MCP Tool Schema Slimming",
    optSlimDesc: "Strips verbose schema examples and trims oversized descriptions repeated every request",
    optTrimTitle: "Whitespace & Blank-Line Compaction",
    optTrimDesc: "Compacts redundant blank lines outside fenced code blocks",
    optSmartThinkTitle: "Smart Thinking Budget Auto-Scaling",
    optSmartThinkDesc: "Automatically lowers thinking effort for tiny non-tool prompts",
    lblKeepTurns: "Protected Recent Turns",
    lblOldToolChars: "Max Old Tool Output (chars)",
    lblMaxContextTokens: "Sliding Compaction Budget (0 = off)",
    lblMaxToolDesc: "Max Tool Description (chars)",
    btnSaveOptimizer: "Save Context Optimizer",
    sectionAppsTitle: "Detected Apps & Local-Key 1-Click Sync",
    sectionAppsSub: "Every app receives only your isolated local bridge key (ab-local-...) while AuraBridge manages failover internally",
    appClaudeCodeTitle: "Claude Code CLI",
    appClaudeCodeDesc: "Terminal coding agent",
    appGeminiCliTitle: "Google Gemini CLI",
    appGeminiCliDesc: "Native Gemini CLI (/v1beta/models)",
    appDshTitle: "DeepSeek Harness",
    appDshDesc: "Desktop harness (dsh / pi-ai)",
    appClaudeDesktopTitle: "Claude Desktop",
    appClaudeDesktopDesc: "Anthropic Desktop App (Claude-3p)",
    lblConfigPath: "Config File",
    lblKeyIsolation: "Key Isolation",
    lblCapabilities: "Enabled Capabilities",
    lblProtocol: "Protocol",
    lblGateway: "Local Gateway",
    lblDirectMode: "Direct Mode",
    directGatewayOk: "Connected directly to bridge",
    btnApplyCode: "Sync Claude Code (Local Key)",
    btnApplyGemini: "Sync Gemini CLI (Local Key)",
    btnApplyDsh: "Sync DeepSeek Harness",
    btnApplyDesktop: "Apply to Claude Desktop",
    universalConnectTitle: "Quick Connect for Any Other App (Cursor • Cline • Roo • OpenAI / Gemini / Anthropic SDK)",
    universalConnectSub: "Point any client to these local URLs with your Local Bridge Key to get automatic failover & token savings",
    btnCopyLocalKey: "Copy Local Key",
    sectionAgentsTitle: "Per-Agent & Client Analytics",
    sectionAgentsSub: "Token usage, cache hit ratio, average latency, and model mix broken down per agent",
    agentsEmptyTitle: "No agent activity recorded yet",
    agentsEmptySub: "Send requests from Claude Code, Gemini CLI, DeepSeek Harness, or Cursor to inspect per-agent metrics here.",
    agentComparisonTitle: "Agent Comparison Table",
    colAgent: "Agent / Client",
    colReqs: "Requests",
    colErrs: "Errors",
    colInTokens: "Input",
    colOutTokens: "Output",
    colCacheHit: "Cache Saved",
    colAvgLatency: "Avg Latency",
    colLastSeen: "Last Seen",
    sectionRecentLogs: "Live Request Telemetry",
    sectionRecentLogsSub: "Inspect provider, protocol, model, and saved tokens per request live",
    filterAllClients: "All Agents",
    filterAllModels: "All Models",
    logsEmptyTitle: "No requests match the current filter",
    logsEmptySub: "Use Claude Code, Gemini CLI, DeepSeek Harness, or run a Live Model Probe to see live logs here.",
    colTime: "Time",
    colClient: "Agent",
    colProvider: "Provider / Protocol",
    colModel: "Model",
    colStatus: "Status",
    colTokens: "In / Out / Cache / Saved",
    colLatency: "Latency",
    sectionShieldTitle: "Rate-Limit Shield & Protocol Matrix",
    sectionShieldSub: "Configure pre-commit SSE retries and inspect universal protocol support",
    shieldTuningTitle: "Pre-Commit SSE Shield Parameters",
    lblMaxRetries: "Max Upstream Retries",
    lblHeadroom: "Thinking Token Headroom",
    lblRetryDelay: "Base Retry Delay (ms)",
    lblConcurrency: "Max Concurrent Heavy Requests",
    btnSaveShield: "Save Shield Tuning",
    capMatrixTitle: "Universal Protocol & Capability Matrix",
    matGeminiNative: "Google Gemini Native (v1beta + ThoughtSignature)",
    matMultiFailover: "Multi-Provider Seamless Failover",
    matLocalKey: "Isolated Local Bridge Auth Keys",
    matVision: "Images, PDF & Audio (Gemini Native)",
    matThinking: "ThinkingConfig + Reasoning Effort (low -> xhigh)",
    matContextOpt: "Context Compression & Token Optimization",
    matSupported: "Fully Supported",
    probeModalTitle: "Live Model Health Probe",
    probeModalSub: "Direct protocol-aware test against each configured model",
    statusConnected: "Connected & Ready",
    statusPending: "Sync Recommended",
    statusNotFound: "Not Installed",
    toastDesktopApplied: "Claude Desktop synced with isolated Local Bridge Key.",
    toastCodeApplied: "Claude Code CLI synced with isolated Local Bridge Key.",
    toastGeminiApplied: "Google Gemini CLI synced with isolated Local Bridge Key.",
    toastDshApplied: "DeepSeek Harness synced with isolated Local Bridge Key.",
    toastShieldSaved: "Shield parameters saved.",
    toastCleared: "Logs and telemetry counters reset.",
    toastRestarted: "Bridge configuration reloaded.",
    btnCheckUpdate: "Updates",
    btnInstallUpdate: "Update & Install Now",
    updatesCardTitle: "Version & GitHub Auto-Updater",
    lblCurrentVersion: "Installed Version",
    lblLatestVersion: "Latest GitHub Release",
    lblGithubRepo: "Open-Source Repository",
    btnCheckUpdatesFull: "Check for Updates",
    updateUpToDate: "You are already on the latest version.",
    updateChecking: "Checking GitHub Releases...",
    updateInstalling: "Downloading and installing update...",
  },
};

let currentLang = localStorage.getItem("crb_lang") === "en" ? "en" : "ar";
let currentTheme = localStorage.getItem("crb_theme") === "dark" ? "dark" : "light";
let activeTabId = "tab-usage";
let formHydrated = false;
let localKeyVisible = false;
let bridgeState = {
  status: "offline",
  uptimeSeconds: 0,
  models: { opus: "gemini-4-neon", sonnet: "gemini-4-carbon", haiku: "deepseek-v4.1-flash" },
  metrics: {},
  logs: [],
  providers: [],
};
let appStatusState = {};
let providersList = [];
let providerPresets = [];
let localAuthState = { requireLocalAuth: true, primaryKey: "", extraKeys: [], bridgeUrl: "http://127.0.0.1:18787" };
let platformAccountState = {};
let platformAvailableModels = [];
let platformTokensList = [];

function t(key) {
  return TRANSLATIONS[currentLang]?.[key] || key;
}

function escapeHtml(str) {
  return String(str ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function renderIcons() {
  document.querySelectorAll("[data-icon]").forEach((el) => {
    const key = el.getAttribute("data-icon");
    if (ICONS[key]) el.innerHTML = ICONS[key];
  });
}

async function copyText(text, label) {
  try {
    await navigator.clipboard.writeText(text);
    showToast(label || (currentLang === "ar" ? "تم النسخ إلى الحافظة" : "Copied to clipboard"));
  } catch {
    showToast(text);
  }
}

function applyTheme(theme) {
  currentTheme = theme === "dark" ? "dark" : "light";
  localStorage.setItem("crb_theme", currentTheme);
  document.documentElement.setAttribute("data-theme", currentTheme);
  const nextIcon = currentTheme === "dark" ? "sun" : "moon";
  const labelKey = currentTheme === "dark" ? "themeLight" : "themeDark";
  const iconEl = document.getElementById("theme-icon");
  const iconMob = document.getElementById("theme-icon-mobile");
  const lblEl = document.getElementById("theme-label");
  if (iconEl && ICONS[nextIcon]) iconEl.innerHTML = ICONS[nextIcon];
  if (iconMob && ICONS[nextIcon]) iconMob.innerHTML = ICONS[nextIcon];
  if (lblEl) lblEl.textContent = t(labelKey);
}

function applyLanguage(lang) {
  currentLang = lang === "en" ? "en" : "ar";
  localStorage.setItem("crb_lang", currentLang);
  document.documentElement.setAttribute("lang", currentLang);
  document.documentElement.setAttribute("dir", currentLang === "ar" ? "rtl" : "ltr");
  document.querySelectorAll("[data-t]").forEach((el) => {
    const k = el.getAttribute("data-t");
    if (TRANSLATIONS[currentLang][k]) el.textContent = TRANSLATIONS[currentLang][k];
  });
  const activeNav = document.querySelector(`.rail-btn[data-tab="${activeTabId}"]`);
  const pageTitle = document.getElementById("active-page-title");
  if (activeNav && pageTitle) {
    const k = activeNav.querySelector("[data-t]")?.getAttribute("data-t");
    if (k) pageTitle.textContent = t(k);
  }
  applyTheme(currentTheme);
  updateUsageMetrics();
  updateAppStatusUI();
  renderProvidersChain();
  renderLocalAuthUI();
}

function switchTab(tabId) {
  activeTabId = tabId;
  document.querySelectorAll("[data-tab]").forEach((b) => {
    b.classList.toggle("active", b.getAttribute("data-tab") === tabId);
  });
  document.querySelectorAll(".tab-pane").forEach((p) => {
    p.classList.toggle("active", p.id === tabId);
  });
  const activeNav = document.querySelector(`.rail-btn[data-tab="${tabId}"]`);
  const pageTitle = document.getElementById("active-page-title");
  if (activeNav && pageTitle) {
    const k = activeNav.querySelector("[data-t]")?.getAttribute("data-t");
    if (k) pageTitle.textContent = t(k);
  }
  if (tabId === "tab-providers") fetchProviders();
  if (tabId === "tab-optimizer") {
    fetchLocalAuth();
    fetchContextOptimizer();
  }
  if (tabId === "tab-account") fetchPlatformConfig();
}

function showToast(message, isError = false) {
  const container = document.getElementById("toast-container");
  if (!container) return;
  const toast = document.createElement("div");
  toast.className = "toast";
  const color = isError ? "var(--status-danger)" : "var(--status-online)";
  const icon = isError ? ICONS.alert : ICONS.check;
  toast.innerHTML = `<span style="color:${color};display:inline-flex;">${icon}</span><span></span>`;
  toast.querySelector("span:last-child").textContent = message;
  container.appendChild(toast);
  setTimeout(() => toast.remove(), 4500);
}

function hydrateConfigForms(data) {
  if (formHydrated || !data) return;
  formHydrated = true;
  const setVal = (id, v) => {
    const el = document.getElementById(id);
    if (el && v !== undefined && v !== null) el.value = String(v);
  };
  setVal("prov-reasoning", data.defaultReasoningEffort || "medium");
  setVal("prov-summary", data.reasoningSummary || "auto");
  setVal("shield-retries", data.maxUpstreamRetries ?? 6);
  setVal("shield-headroom", data.minReasoningTokenHeadroom ?? 4096);
  setVal("shield-delay", data.retryBaseDelayMs ?? 6000);
  setVal("shield-concurrency", data.maxConcurrentHeavyRequests ?? 2);
}

async function fetchStatus() {
  try {
    const res = await fetch(`${API_BASE}/health`);
    if (!res.ok) throw new Error("HTTP " + res.status);
    const data = await res.json();
    bridgeState = data;
    if (Array.isArray(data.providers)) {
      providersList = data.providers;
      if (activeTabId === "tab-providers") renderProvidersChain();
    }
    if (data.platformAccount) {
      platformAccountState = data.platformAccount;
      renderOverviewBalance(data.platformAccount);
    }
    hydrateConfigForms(data);
    renderOnline();
    updateUsageMetrics();
  } catch {
    renderOffline();
  }
}

async function fetchAppStatus() {
  try {
    const res = await fetch(`${API_BASE}/api/app-status`);
    if (res.ok) {
      appStatusState = await res.json();
      updateAppStatusUI();
    }
  } catch {}
}

// ============================================================================
// MULTI-PROVIDER POOL & FAILOVER UI
// ============================================================================
async function fetchProviders() {
  try {
    const res = await fetch(`${API_BASE}/api/providers`);
    if (!res.ok) return;
    const data = await res.json();
    providersList = Array.isArray(data.providers) ? data.providers : [];
    if (Array.isArray(data.presets)) {
      providerPresets = data.presets;
      renderProviderPresets();
    }
    renderProvidersChain();
  } catch {}
}

function renderProviderPresets() {
  const bar = document.getElementById("provider-presets-bar");
  if (!bar) return;
  bar.innerHTML = providerPresets
    .map(
      (p) =>
        `<button type="button" class="preset-btn" data-preset-id="${escapeHtml(p.presetId)}">${escapeHtml(p.name)}</button>`,
    )
    .join("");
}

function fillProviderFormFromObj(p, isNew = false) {
  document.getElementById("pe-id").value = isNew ? "" : p.id || "";
  document.getElementById("pe-name").value = p.name || "";
  document.getElementById("pe-kind").value = p.kind || "custom";
  document.getElementById("pe-protocol").value = p.protocol || "auto";
  document.getElementById("pe-url").value = p.baseUrl || "";
  document.getElementById("pe-priority").value = isNew
    ? String(providersList.length + 1)
    : String(p.priority || 1);
  document.getElementById("pe-opus").value = p.models?.opus || "";
  document.getElementById("pe-sonnet").value = p.models?.sonnet || "";
  document.getElementById("pe-haiku").value = p.models?.haiku || "";
  document.getElementById("pe-cooldown").value = String(p.cooldownSecs || 60);
  const keyInput = document.getElementById("pe-key");
  if (keyInput) {
    keyInput.value = "";
    keyInput.placeholder = p.apiKeyMasked || "AIza... / sk-...";
  }
}

function renderProvidersChain() {
  const listEl = document.getElementById("providers-chain-list");
  if (!listEl) return;
  if (!providersList.length) {
    listEl.innerHTML = `<div class="empty-state">${currentLang === "ar" ? "لا يوجد مزودون مضافون بعد." : "No providers configured yet."}</div>`;
    return;
  }

  listEl.innerHTML = providersList
    .map((p, idx) => {
      const h = p.health || {};
      let statusBadge = `<span class="chip chip-ok">${currentLang === "ar" ? "سليم وجاهز" : "Healthy"}</span>`;
      if (!p.enabled) {
        statusBadge = `<span class="chip">${currentLang === "ar" ? "معطّل" : "Disabled"}</span>`;
      } else if (h.inCooldown) {
        statusBadge = `<span class="chip chip-warn">${currentLang === "ar" ? `تهدئة ${h.cooldownRemainingSecs}ث` : `Cooldown ${h.cooldownRemainingSecs}s`}</span>`;
      } else if (!p.hasApiKey) {
        statusBadge = `<span class="chip chip-warn">${currentLang === "ar" ? "ينقصه مفتاح API" : "Needs API Key"}</span>`;
      }

      const keyLabel = p.apiKeyMasked
        ? `<span class="mono">${escapeHtml(p.apiKeyMasked)}</span>`
        : `<span style="color:var(--status-warning);">${currentLang === "ar" ? "غير مضبوط" : "Not set"}</span>`;

      return `<article class="provider-row-card ${p.enabled ? "" : "disabled"}" data-prov-id="${escapeHtml(p.id)}">
        <div class="provider-row-head">
          <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;">
            <span class="provider-priority-badge mono">#${escapeHtml(p.priority)}</span>
            <div>
              <strong style="font-size:0.96rem;">${escapeHtml(p.name)}</strong>
              <div class="brand-subtitle mono">${escapeHtml(p.baseUrl)}</div>
            </div>
            <span class="chip mono">${escapeHtml(p.protocol)}</span>
            ${statusBadge}
          </div>
          <div class="provider-actions">
            ${idx > 0 ? `<button type="button" class="btn btn-sm" data-p-action="up" data-p-id="${escapeHtml(p.id)}" title="Raise priority">↑</button>` : ""}
            ${idx < providersList.length - 1 ? `<button type="button" class="btn btn-sm" data-p-action="down" data-p-id="${escapeHtml(p.id)}" title="Lower priority">↓</button>` : ""}
            <button type="button" class="btn btn-sm" data-p-action="probe" data-p-id="${escapeHtml(p.id)}">${currentLang === "ar" ? "فحص" : "Probe"}</button>
            <button type="button" class="btn btn-sm" data-p-action="edit" data-p-id="${escapeHtml(p.id)}">${currentLang === "ar" ? "تعديل" : "Edit"}</button>
            <button type="button" class="btn btn-sm" data-p-action="toggle" data-p-id="${escapeHtml(p.id)}">${p.enabled ? (currentLang === "ar" ? "إيقاف" : "Disable") : (currentLang === "ar" ? "تفعيل" : "Enable")}</button>
            ${providersList.length > 1 ? `<button type="button" class="btn btn-sm btn-danger" data-p-action="delete" data-p-id="${escapeHtml(p.id)}">${ICONS.trash}</button>` : ""}
          </div>
        </div>
        <div class="info-box" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:8px;">
          <div class="info-row"><span class="info-key">Opus</span><span class="info-val mono">${escapeHtml(p.models?.opus || "—")}</span></div>
          <div class="info-row"><span class="info-key">Sonnet</span><span class="info-val mono">${escapeHtml(p.models?.sonnet || "—")}</span></div>
          <div class="info-row"><span class="info-key">Haiku</span><span class="info-val mono">${escapeHtml(p.models?.haiku || "—")}</span></div>
          <div class="info-row"><span class="info-key">Key</span><span class="info-val">${keyLabel}</span></div>
          <div class="info-row"><span class="info-key">${currentLang === "ar" ? "الطلبات / التبديلات" : "Reqs / Failovers"}</span><span class="info-val mono">${Number(h.totalRequests || 0)} / ${Number(h.totalFailoversFrom || 0)}</span></div>
        </div>
        ${h.lastError ? `<div style="font-size:0.76rem;color:var(--status-danger);word-break:break-word;">${escapeHtml(h.lastError)}</div>` : ""}
      </article>`;
    })
    .join("");
}

async function saveProviderEntry() {
  const btn = document.getElementById("btn-save-provider-entry");
  if (!btn) return;
  const name = document.getElementById("pe-name")?.value?.trim();
  const baseUrl = document.getElementById("pe-url")?.value?.trim();
  if (!name || !baseUrl) {
    showToast(currentLang === "ar" ? "أدخل اسم المزود وعنوان Base URL." : "Provider Name and Base URL are required.", true);
    return;
  }
  btn.disabled = true;
  try {
    const opus = document.getElementById("pe-opus")?.value?.trim() || "gemini-4-neon";
    const sonnet = document.getElementById("pe-sonnet")?.value?.trim() || opus;
    const haiku = document.getElementById("pe-haiku")?.value?.trim() || sonnet;
    const payload = {
      id: document.getElementById("pe-id")?.value?.trim() || "",
      name,
      kind: document.getElementById("pe-kind")?.value || "custom",
      protocol: document.getElementById("pe-protocol")?.value || "auto",
      baseUrl,
      apiKey: document.getElementById("pe-key")?.value?.trim() || "",
      enabled: true,
      priority: Number(document.getElementById("pe-priority")?.value || 1),
      models: { opus, sonnet, haiku, default: opus },
      cooldownSecs: Number(document.getElementById("pe-cooldown")?.value || 60),
    };
    const res = await fetch(`${API_BASE}/api/providers`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (!res.ok || !data.success) throw new Error(data.error || "Failed to save provider");
    providersList = data.providers || [];
    renderProvidersChain();
    document.getElementById("pe-key").value = "";
    showToast(currentLang === "ar" ? "تم حفظ المزود في سلسلة التبديل التلقائي." : "Provider saved to failover pool.");
    fetchStatus();
  } catch (err) {
    showToast(err.message || "Error", true);
  } finally {
    btn.disabled = false;
  }
}

async function handleProviderRowAction(action, id) {
  const p = providersList.find((x) => x.id === id);
  if (!p) return;
  if (action === "edit") {
    fillProviderFormFromObj(p, false);
    document.getElementById("provider-editor-box")?.scrollIntoView({ behavior: "smooth" });
    return;
  }
  if (action === "probe") {
    await runLiveProbe(id);
    return;
  }
  if (action === "delete") {
    const res = await fetch(`${API_BASE}/api/providers/delete`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id }),
    });
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Delete failed", true);
      return;
    }
    providersList = data.providers || [];
    renderProvidersChain();
    showToast(currentLang === "ar" ? "تم حذف المزود." : "Provider deleted.");
    return;
  }
  if (action === "toggle" || action === "up" || action === "down") {
    let nextPriority = Number(p.priority || 1);
    if (action === "up") nextPriority = Math.max(1, nextPriority - 1);
    if (action === "down") nextPriority = nextPriority + 1;
    const payload = {
      id: p.id,
      name: p.name,
      kind: p.kind,
      protocol: p.protocol,
      baseUrl: p.baseUrl,
      apiKey: "",
      enabled: action === "toggle" ? !p.enabled : p.enabled,
      priority: nextPriority,
      models: p.models,
      cooldownSecs: p.cooldownSecs || 60,
    };
    const res = await fetch(`${API_BASE}/api/providers`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (res.ok && data.success) {
      providersList = data.providers || [];
      renderProvidersChain();
      fetchStatus();
    }
  }
}

// ============================================================================
// LOCAL BRIDGE KEY VAULT & CONTEXT OPTIMIZER UI
// ============================================================================
async function fetchLocalAuth() {
  try {
    const res = await fetch(`${API_BASE}/api/local-auth`);
    if (!res.ok) return;
    localAuthState = await res.json();
    renderLocalAuthUI();
  } catch {}
}

function renderLocalAuthUI() {
  const reqChk = document.getElementById("local-auth-required");
  if (reqChk) reqChk.checked = !!localAuthState.requireLocalAuth;

  const keyEl = document.getElementById("local-primary-key-val");
  const toggleBtn = document.getElementById("btn-toggle-local-key");
  if (keyEl) {
    keyEl.textContent = localKeyVisible
      ? localAuthState.primaryKey || "—"
      : localAuthState.primaryKeyMasked || "ab-local-••••••";
  }
  if (toggleBtn) toggleBtn.textContent = localKeyVisible ? t("btnHide") : t("btnShow");

  const snippet = document.getElementById("universal-endpoints-snippet");
  if (snippet && localAuthState.bridgeUrl) {
    const kShow = localAuthState.primaryKeyMasked || "ab-local-...";
    snippet.textContent =
      `OpenAI / Cursor / Cline Base URL : ${localAuthState.bridgeUrl}/v1\n` +
      `Anthropic / Claude SDK Base URL  : ${localAuthState.bridgeUrl}\n` +
      `Google Gemini SDK / CLI Base URL : ${localAuthState.bridgeUrl}\n` +
      `Local Bridge API Key             : ${kShow}  (click Copy Local Key)`;
  }

  const list = document.getElementById("extra-local-keys-list");
  if (!list) return;
  const extras = Array.isArray(localAuthState.extraKeys) ? localAuthState.extraKeys : [];
  if (!extras.length) {
    list.innerHTML = `<div style="font-size:0.78rem;color:var(--text-muted);">${currentLang === "ar" ? "لا توجد مفاتيح إضافية بعد — يمكنك استخدام المفتاح الرئيسي أعلاه أو إنشاء مفتاح خاص لكل تطبيق." : "No extra keys yet — use the primary key above or create per-app keys."}</div>`;
    return;
  }
  list.innerHTML = extras
    .map(
      (k) => `<div class="info-box" style="padding:10px 12px;">
        <div class="info-row">
          <div>
            <strong>${escapeHtml(k.name)}</strong>
            <div class="brand-subtitle mono">${escapeHtml(k.key.slice(0, 14))}••••••${escapeHtml(k.key.slice(-4))} • ${Number(k.requestCount || 0)} reqs</div>
          </div>
          <div style="display:flex;gap:6px;">
            <button type="button" class="btn btn-sm" data-lkey-copy="${escapeHtml(k.key)}">${ICONS.copy}</button>
            <button type="button" class="btn btn-sm btn-danger" data-lkey-del="${escapeHtml(k.id)}">${ICONS.trash}</button>
          </div>
        </div>
      </div>`,
    )
    .join("");
}

async function fetchContextOptimizer() {
  try {
    const res = await fetch(`${API_BASE}/api/context-optimizer`);
    if (!res.ok) return;
    const data = await res.json();
    hydrateContextOptForm(data.config, data.tokensSavedTotal || 0);
  } catch {}
}

function hydrateContextOptForm(cfg, savedTotal) {
  if (!cfg) return;
  const badge = document.getElementById("ctx-saved-badge");
  if (badge) {
    badge.textContent =
      currentLang === "ar"
        ? `إجمالي التوكنات الموفّرة حتى الآن: ${Number(savedTotal || 0).toLocaleString()}`
        : `Total tokens saved so far: ${Number(savedTotal || 0).toLocaleString()}`;
  }
  document.querySelectorAll("#ctx-preset-buttons [data-preset]").forEach((b) => {
    b.classList.toggle("active", b.getAttribute("data-preset") === cfg.preset);
  });
  const setChk = (id, v) => {
    const el = document.getElementById(id);
    if (el) el.checked = !!v;
  };
  const setVal = (id, v) => {
    const el = document.getElementById(id);
    if (el && v !== undefined) el.value = String(v);
  };
  setChk("opt-dedup", cfg.deduplicateToolOutputs);
  setChk("opt-prune", cfg.pruneOldToolResults);
  setChk("opt-slim", cfg.slimToolSchemas);
  setChk("opt-trim", cfg.trimWhitespace);
  setChk("opt-smart-think", cfg.smartThinkingBudget);
  setVal("opt-keep-turns", cfg.keepRecentTurns);
  setVal("opt-old-chars", cfg.maxOldToolResultChars);
  setVal("opt-max-ctx", cfg.maxContextTokens);
  setVal("opt-desc-chars", cfg.maxToolDescChars);
}

// ============================================================================
// AGENTROUTER / NEW-API PLATFORM ACCOUNT MANAGEMENT UI
// ============================================================================
function renderOverviewBalance(plat) {
  const card = document.getElementById("overview-balance-card");
  if (!card) return;
  if (!plat || !plat.configured) {
    card.style.display = "none";
    return;
  }
  card.style.display = "flex";
  const fmtUsd = (v) => (typeof v === "number" ? `$${v.toFixed(2)}` : "—");
  document.getElementById("ov-balance-usd").textContent = fmtUsd(plat.lastBalanceUsd);
  document.getElementById("ov-used-usd").textContent = fmtUsd(plat.lastUsedUsd);
  document.getElementById("ov-plat-reqs").textContent =
    plat.lastRequestCount !== null && plat.lastRequestCount !== undefined
      ? Number(plat.lastRequestCount).toLocaleString()
      : "—";
  document.getElementById("ov-plat-group").textContent = plat.lastGroup || "—";
  document.getElementById("overview-platform-meta").textContent = `${plat.baseUrl || ""}${plat.lastUsername ? ` • ${plat.lastUsername}` : ""}${plat.lastCheckinDate ? ` • Check-in: ${plat.lastCheckinDate}` : ""}`;
}

function renderPlatformAccountState(acc) {
  if (!acc) return;
  platformAccountState = acc;
  renderOverviewBalance(acc);

  const urlEl = document.getElementById("plat-base-url");
  if (urlEl && acc.baseUrl) urlEl.value = acc.baseUrl;
  const uidEl = document.getElementById("plat-user-id");
  if (uidEl && acc.userId) uidEl.value = acc.userId;
  const tokEl = document.getElementById("plat-sys-token");
  if (tokEl && acc.tokenMasked) tokEl.placeholder = acc.tokenMasked;
  const chkAuto = document.getElementById("plat-auto-checkin");
  if (chkAuto) chkAuto.checked = acc.autoDailyCheckin !== false;
  const chkModels = document.getElementById("plat-auto-models");
  if (chkModels) chkModels.checked = acc.autoSyncModels !== false;
  const link = document.getElementById("link-platform-console");
  if (link && acc.baseUrl) link.href = `${acc.baseUrl.replace(/\/$/, "")}/console/personal`;

  const fmtUsd = (v) => (typeof v === "number" ? `$${v.toFixed(2)}` : "—");
  document.getElementById("plat-balance-usd").textContent = fmtUsd(acc.lastBalanceUsd);
  document.getElementById("plat-used-usd").textContent = fmtUsd(acc.lastUsedUsd);
  document.getElementById("plat-reqs-count").textContent =
    acc.lastRequestCount !== null && acc.lastRequestCount !== undefined
      ? Number(acc.lastRequestCount).toLocaleString()
      : "—";
  document.getElementById("plat-user-label").textContent = acc.lastUsername
    ? `${acc.lastUsername} (ID: ${acc.userId || "—"})`
    : acc.configured
      ? currentLang === "ar" ? "مربوط — اضغط تحديث البيانات" : "Linked — click Refresh"
      : currentLang === "ar" ? "غير مربوط بعد" : "Not connected yet";
  document.getElementById("plat-group-sub").textContent = `${currentLang === "ar" ? "المجموعة" : "Group"}: ${acc.lastGroup || "—"}`;
  document.getElementById("plat-synced-sub").textContent = acc.lastSyncedAt
    ? `${currentLang === "ar" ? "آخر مزامنة" : "Synced"}: ${acc.lastSyncedAt.slice(0, 19).replace("T", " ")}`
    : "—";
  document.getElementById("plat-checkin-status").textContent = acc.lastCheckinStatus || "—";
  document.getElementById("plat-checkin-msg").textContent =
    acc.lastCheckinMessage ||
    (acc.lastCheckinDate ? `Last check-in: ${acc.lastCheckinDate}` : "—");

  if (Array.isArray(acc.lastModels) && acc.lastModels.length && !platformAvailableModels.length) {
    platformAvailableModels = acc.lastModels;
    renderPlatformModels(platformAvailableModels, null);
  }
}

async function fetchPlatformConfig() {
  try {
    const res = await fetch(`${API_BASE}/api/platform/config`);
    if (!res.ok) return;
    const data = await res.json();
    renderPlatformAccountState(data.account);
  } catch {}
}

async function refreshPlatformSummary() {
  try {
    const res = await fetch(`${API_BASE}/api/platform/summary`);
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Failed to fetch platform summary", true);
      return false;
    }
    await fetchPlatformConfig();
    showToast(
      currentLang === "ar"
        ? `الرصيد الحالي: $${Number(data.summary.balanceUsd).toFixed(2)}`
        : `Current balance: $${Number(data.summary.balanceUsd).toFixed(2)}`,
    );
    return true;
  } catch (err) {
    showToast(err.message || "Error", true);
    return false;
  }
}

function classifyModelPill(m) {
  const l = m.toLowerCase();
  if (l.includes("gemini")) return "gemini";
  if (l.includes("deepseek")) return "deepseek";
  if (l.includes("claude")) return "claude";
  if (l.includes("gpt") || l.startsWith("o1") || l.startsWith("o3")) return "openai";
  return "";
}

function renderPlatformModels(models, suggested) {
  const wrap = document.getElementById("plat-models-list");
  const countEl = document.getElementById("plat-models-count");
  if (countEl) {
    countEl.textContent =
      currentLang === "ar"
        ? `${models.length} نموذج متاح — انقر على أي نموذج لنسخه`
        : `${models.length} models available — click any model to copy`;
  }
  if (wrap) {
    if (!models.length) {
      wrap.innerHTML = `<div class="empty-state" style="width:100%;padding:18px;">${t("platModelsEmpty")}</div>`;
    } else {
      wrap.innerHTML = models
        .map(
          (m) =>
            `<button type="button" class="model-pill mono ${classifyModelPill(m)}" data-copy-model="${escapeHtml(m)}">${escapeHtml(m)}</button>`,
        )
        .join("");
    }
  }
  const sugBox = document.getElementById("plat-suggested-box");
  if (sugBox && suggested) {
    sugBox.style.display = "flex";
    document.getElementById("sug-opus").textContent = suggested.opus || "—";
    document.getElementById("sug-sonnet").textContent = suggested.sonnet || "—";
    document.getElementById("sug-haiku").textContent = suggested.haiku || "—";
  }
  renderTokenModelCheckboxes();
}

function renderTokenModelCheckboxes(selected = []) {
  const box = document.getElementById("ptok-models-checkboxes");
  if (!box) return;
  if (!platformAvailableModels.length) {
    box.innerHTML = `<span style="font-size:0.76rem;color:var(--text-muted);">${currentLang === "ar" ? "حدّث قائمة النماذج أولاً أو اكتبها يدوياً أدناه" : "Refresh available models first or type manually below"}</span>`;
    return;
  }
  box.innerHTML = platformAvailableModels
    .map((m) => {
      const checked = selected.includes(m) ? "checked" : "";
      return `<label class="checkbox-chip mono"><input type="checkbox" value="${escapeHtml(m)}" ${checked}><span>${escapeHtml(m)}</span></label>`;
    })
    .join("");
}

async function fetchPlatformModels() {
  try {
    const res = await fetch(`${API_BASE}/api/platform/models`);
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Failed to fetch models", true);
      return;
    }
    platformAvailableModels = data.models || [];
    renderPlatformModels(platformAvailableModels, data.suggestedTiers);
    showToast(
      currentLang === "ar"
        ? `تم جلب ${platformAvailableModels.length} نموذج متاح من حسابك.`
        : `Fetched ${platformAvailableModels.length} available models.`,
    );
  } catch (err) {
    showToast(err.message || "Error", true);
  }
}

async function fetchPlatformTokens() {
  try {
    const res = await fetch(`${API_BASE}/api/platform/tokens`);
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Failed to load platform keys", true);
      return;
    }
    platformTokensList = data.tokens || [];
    renderPlatformTokensTable();
  } catch (err) {
    showToast(err.message || "Error", true);
  }
}

function renderPlatformTokensTable() {
  const tbody = document.getElementById("plat-tokens-tbody");
  if (!tbody) return;
  if (!platformTokensList.length) {
    tbody.innerHTML = `<tr><td colspan="5" style="text-align:center;color:var(--text-muted);">${currentLang === "ar" ? "لا توجد مفاتيح على الحساب." : "No keys found on account."}</td></tr>`;
    return;
  }
  tbody.innerHTML = platformTokensList
    .map((tok) => {
      const quotaStr = tok.unlimitedQuota
        ? `∞ / $${Number(tok.usedQuotaUsd || 0).toFixed(2)}`
        : `$${Number(tok.remainQuotaUsd || 0).toFixed(2)} / $${Number(tok.usedQuotaUsd || 0).toFixed(2)}`;
      const modelsStr = tok.modelLimitsEnabled
        ? (tok.modelLimits || []).map((m) => `<span class="chip mono" style="font-size:0.7rem;">${escapeHtml(m)}</span>`).join(" ")
        : `<span class="chip chip-ok" style="font-size:0.7rem;">${currentLang === "ar" ? "كل النماذج" : "All Models"}</span>`;
      return `<tr>
        <td><strong>${escapeHtml(tok.name)}</strong><div class="brand-subtitle mono">${escapeHtml(tok.group || "default")}</div></td>
        <td class="mono">${escapeHtml(tok.keyMasked || "—")}</td>
        <td class="mono">${quotaStr}</td>
        <td style="white-space:normal;max-width:260px;">${modelsStr}</td>
        <td>
          <div style="display:flex;gap:6px;flex-wrap:wrap;">
            <button type="button" class="btn btn-sm btn-primary" data-ptok-action="bind" data-ptok-id="${tok.id}">${currentLang === "ar" ? "ربط بالجسر" : "Use in Bridge"}</button>
            <button type="button" class="btn btn-sm" data-ptok-action="edit" data-ptok-id="${tok.id}">${currentLang === "ar" ? "ضبط النماذج" : "Edit Models"}</button>
            <button type="button" class="btn btn-sm" data-ptok-action="copy" data-ptok-id="${tok.id}">${ICONS.copy}</button>
            <button type="button" class="btn btn-sm btn-danger" data-ptok-action="delete" data-ptok-id="${tok.id}">${ICONS.trash}</button>
          </div>
        </td>
      </tr>`;
    })
    .join("");
}

async function fetchPlatformLogs() {
  try {
    const res = await fetch(`${API_BASE}/api/platform/logs`);
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Failed to load platform logs", true);
      return;
    }
    const tbody = document.getElementById("plat-logs-tbody");
    const rows = data.logs || [];
    if (!tbody) return;
    if (!rows.length) {
      tbody.innerHTML = `<tr><td colspan="6" style="text-align:center;color:var(--text-muted);">${currentLang === "ar" ? "لا توجد سجلات بعد." : "No usage logs yet."}</td></tr>`;
      return;
    }
    tbody.innerHTML = rows
      .map(
        (r) => `<tr>
          <td class="mono">${escapeHtml(r.modelName || "—")}</td>
          <td>${escapeHtml(r.tokenName || "—")}</td>
          <td class="mono">${Number(r.promptTokens || 0).toLocaleString()}</td>
          <td class="mono">${Number(r.completionTokens || 0).toLocaleString()}</td>
          <td class="mono" style="color:var(--status-online);">$${Number(r.costUsd || 0).toFixed(4)}</td>
          <td class="mono">${Number(r.useTime || 0)}s</td>
        </tr>`,
      )
      .join("");
  } catch (err) {
    showToast(err.message || "Error", true);
  }
}

async function triggerDailyCheckin() {
  try {
    showToast(currentLang === "ar" ? "جاري فحص الرصيد وتسجيل الدخول اليومي..." : "Running daily check-in...");
    const res = await fetch(`${API_BASE}/api/platform/checkin`, { method: "POST" });
    const data = await res.json();
    const c = data.checkin || {};
    await fetchPlatformConfig();
    if (c.ok) {
      const creditNote = c.creditedUsd ? ` (+$${Number(c.creditedUsd).toFixed(2)})` : "";
      showToast(`${c.message || "Check-in OK"}${creditNote}`);
    } else {
      showToast(c.message || "Check-in needs browser verification", true);
      if ((c.status === "browser_required" || c.status === "browser_recommended") && c.dashboardUrl) {
        const link = document.getElementById("link-platform-console");
        if (link) link.href = c.dashboardUrl;
      }
    }
  } catch (err) {
    showToast(err.message || "Error", true);
  }
}

// ============================================================================
// STATUS, APPS, AGENTS, LOGS, UPDATES, PROBE
// ============================================================================
async function checkForUpdates(manual = false) {
  if (manual) showToast(t("updateChecking"));
  try {
    const res = await fetch(`${API_BASE}/api/update/check`);
    if (!res.ok) throw new Error("HTTP " + res.status);
    const data = await res.json();
    latestUpdateInfo = data;
    const curVer = document.getElementById("shield-current-ver");
    const latVer = document.getElementById("shield-latest-ver");
    if (curVer && data.currentVersion) curVer.textContent = `v${data.currentVersion}`;
    if (latVer) latVer.textContent = data.latestVersion ? `v${data.latestVersion}` : "—";

    const banner = document.getElementById("update-banner");
    const bannerTxt = document.getElementById("update-banner-text");
    const installCardBtn = document.getElementById("btn-install-update-card");
    if (data.updateAvailable) {
      if (banner) banner.style.display = "flex";
      if (bannerTxt) {
        bannerTxt.textContent =
          currentLang === "ar"
            ? `يتوفر إصدار جديد v${data.latestVersion} على GitHub (الحالي v${data.currentVersion})`
            : `New release v${data.latestVersion} available on GitHub (current v${data.currentVersion})`;
      }
      if (installCardBtn) installCardBtn.style.display = "inline-flex";
    } else {
      if (banner) banner.style.display = "none";
      if (installCardBtn) installCardBtn.style.display = "none";
      if (manual) showToast(t("updateUpToDate"));
    }
  } catch (err) {
    if (manual) showToast(err.message || "Update check failed", true);
  }
}

async function installAppUpdate() {
  const tauriInvoke = window.__TAURI__?.core?.invoke || window.__TAURI_INTERNALS__?.invoke;
  if (tauriInvoke) {
    showToast(t("updateInstalling"));
    try {
      const msg = await tauriInvoke("install_github_update");
      showToast(msg || "Update installed. Restarting...");
      return;
    } catch (err) {
      if (latestUpdateInfo?.releaseUrl) {
        window.open(latestUpdateInfo.assetUrl || latestUpdateInfo.releaseUrl, "_blank", "noopener");
      }
      showToast(typeof err === "string" ? err : err?.message || "Updater fallback", true);
      return;
    }
  }
  const url =
    latestUpdateInfo?.assetUrl ||
    latestUpdateInfo?.releaseUrl ||
    "https://github.com/Mstrq4/aura-bridge/releases/latest";
  window.open(url, "_blank", "noopener");
}

function renderOnline() {
  document.getElementById("offline-banner")?.style.setProperty("display", "none");
  ["status-indicator", "status-indicator-rail"].forEach((id) => {
    const el = document.getElementById(id);
    if (el) {
      el.className = "status-pill";
      el.innerHTML = `<span class="status-dot"></span><span>${t("online")}</span>`;
    }
  });
  const orb = document.getElementById("hero-orb-btn");
  orb?.classList.remove("offline");
  const orbTxt = document.getElementById("orb-badge-text");
  if (orbTxt && !orb?.classList.contains("probing")) orbTxt.textContent = t("orbReady");

  const meta = document.getElementById("topbar-submeta");
  if (meta) {
    meta.textContent = `${bridgeState.listen || "http://127.0.0.1:18787"} • PID ${bridgeState.pid || "—"}`;
  }
  const verPill = document.getElementById("app-version-pill");
  if (verPill && bridgeState.version) verPill.textContent = `v${bridgeState.version}`;
  const curVer = document.getElementById("shield-current-ver");
  if (curVer && bridgeState.version) curVer.textContent = `v${bridgeState.version}`;
}

function renderOffline() {
  document.getElementById("offline-banner")?.style.setProperty("display", "flex");
  ["status-indicator", "status-indicator-rail"].forEach((id) => {
    const el = document.getElementById(id);
    if (el) {
      el.className = "status-pill offline";
      el.innerHTML = `<span class="status-dot"></span><span>${t("offline")}</span>`;
    }
  });
  document.getElementById("hero-orb-btn")?.classList.add("offline");
  const orbTxt = document.getElementById("orb-badge-text");
  if (orbTxt) orbTxt.textContent = t("orbOffline");
}

function setBadge(el, ok, pending, notInstalled) {
  if (!el) return;
  if (notInstalled) {
    el.className = "chip";
    el.textContent = t("statusNotFound");
  } else if (ok) {
    el.className = "chip chip-ok";
    el.textContent = t("statusConnected");
  } else if (pending) {
    el.className = "chip chip-warn";
    el.textContent = t("statusPending");
  }
}

function setLocalKeyBadge(id, usesLocal) {
  const el = document.getElementById(id);
  if (!el) return;
  if (usesLocal) {
    el.className = "chip chip-ok";
    el.textContent = currentLang === "ar" ? "مفتاح محلي آمن" : "Isolated Local Key";
  } else {
    el.className = "chip chip-warn";
    el.textContent = currentLang === "ar" ? "يحتاج مزامنة للمحلي" : "Sync to Local Key";
  }
}

function updateAppStatusUI() {
  const cc = appStatusState.claudeCode;
  setBadge(document.getElementById("badge-claude-code"), cc?.applied && cc?.capabilitiesReady, cc?.installed, cc && !cc.installed);
  setLocalKeyBadge("badge-cc-local", cc?.usesLocalKey);

  const gm = appStatusState.geminiCli;
  setBadge(document.getElementById("badge-gemini-cli"), gm?.applied, gm?.installed, gm && !gm.installed);
  setLocalKeyBadge("badge-gemini-local", gm?.usesLocalKey);

  const dsh = appStatusState.deepseekHarness;
  setBadge(document.getElementById("badge-dsh"), dsh?.applied && dsh?.multimodalReady, dsh?.installed, dsh && !dsh.installed);
  setLocalKeyBadge("badge-dsh-local", dsh?.usesLocalKey);

  const cd = appStatusState.claudeDesktop;
  setBadge(document.getElementById("badge-claude-desktop"), cd?.applied, cd?.installed, cd && !cd.installed);
  setLocalKeyBadge("badge-cd-local", cd?.usesLocalKey);
}

function renderAgentsPage(clientStats) {
  const entries = Object.entries(clientStats || {}).sort((a, b) => (b[1]?.tokens || 0) - (a[1]?.tokens || 0));
  const emptyEl = document.getElementById("agents-empty");
  const gridEl = document.getElementById("agents-grid");
  const tableCard = document.getElementById("agents-table-card");
  const tbody = document.getElementById("agents-tbody");

  if (entries.length === 0) {
    if (emptyEl) emptyEl.style.display = "flex";
    if (gridEl) gridEl.style.display = "none";
    if (tableCard) tableCard.style.display = "none";
    return;
  }

  if (emptyEl) emptyEl.style.display = "none";
  if (gridEl) gridEl.style.display = "grid";
  if (tableCard) tableCard.style.display = "flex";

  const totalAllTokens = Math.max(1, entries.reduce((acc, [, s]) => acc + Number(s.tokens || 0), 0));

  if (gridEl) {
    gridEl.innerHTML = entries
      .map(([name, s]) => {
        const reqs = Number(s.requests || 0);
        const errs = Number(s.errors || 0);
        const inTok = Number(s.inTokens || 0);
        const outTok = Number(s.outTokens || 0);
        const cacheTok = Number(s.cachedTokens || 0);
        const tok = Number(s.tokens || 0);
        const avgLat = reqs > 0 ? Math.round(Number(s.totalLatencyMs || 0) / reqs) : 0;
        const sharePct = Math.round((tok / totalAllTokens) * 100);
        const cacheDenom = inTok + outTok + cacheTok;
        const cachePct = cacheDenom > 0 ? ((cacheTok / cacheDenom) * 100).toFixed(1) : "0.0";
        const modelTags = Object.entries(s.models || {})
          .map(([mId, ms]) => `<span class="chip mono">${escapeHtml(mId)}: ${ms.requests}</span>`)
          .join("");

        return `<article class="card">
          <div class="card-header">
            <div>
              <strong style="font-size:0.96rem;font-weight:800;">${escapeHtml(name)}</strong>
              <div class="brand-subtitle">${reqs} ${currentLang === "ar" ? "طلب" : "reqs"} • ${avgLat} ms</div>
            </div>
            <span class="chip ${errs > 0 ? "chip-warn" : "chip-ok"}">${sharePct}%</span>
          </div>
          <div class="progress-track">
            <div class="progress-fill fill-sonnet" style="width:${sharePct}%;"></div>
          </div>
          <div class="info-box">
            <div class="info-row">
              <span class="info-key">${currentLang === "ar" ? "المدخلات / المخرجات" : "Input / Output"}</span>
              <span class="info-val mono">${inTok.toLocaleString()} / ${outTok.toLocaleString()}</span>
            </div>
            <div class="info-row">
              <span class="info-key">${currentLang === "ar" ? "توفير الكاش" : "Cache Saved"}</span>
              <span class="info-val mono" style="color:var(--status-online);">${cacheTok.toLocaleString()} (${cachePct}%)</span>
            </div>
            <div class="info-row">
              <span class="info-key">${currentLang === "ar" ? "آخر نشاط" : "Last Seen"}</span>
              <span class="info-val mono">${escapeHtml((s.lastSeen || "—").slice(0, 19).replace("T", " "))}</span>
            </div>
          </div>
          <div class="hub-chips">${modelTags}</div>
        </article>`;
      })
      .join("");
  }

  if (tbody) {
    tbody.innerHTML = entries
      .map(([name, s]) => {
        const reqs = Number(s.requests || 0);
        const avgLat = reqs > 0 ? Math.round(Number(s.totalLatencyMs || 0) / reqs) : 0;
        return `<tr>
          <td><strong>${escapeHtml(name)}</strong></td>
          <td class="mono">${reqs.toLocaleString()}</td>
          <td class="mono">${Number(s.errors || 0).toLocaleString()}</td>
          <td class="mono">${Number(s.inTokens || 0).toLocaleString()}</td>
          <td class="mono">${Number(s.outTokens || 0).toLocaleString()}</td>
          <td class="mono" style="color:var(--status-online);">${Number(s.cachedTokens || 0).toLocaleString()}</td>
          <td class="mono">${avgLat} ms</td>
          <td class="mono">${escapeHtml((s.lastSeen || "—").slice(0, 19).replace("T", " "))}</td>
        </tr>`;
      })
      .join("");
  }
}

function updateLogFilters(logs) {
  const clientSel = document.getElementById("filter-client");
  const modelSel = document.getElementById("filter-model");
  if (!clientSel || !modelSel) return;

  const prevClient = clientSel.value || "all";
  const prevModel = modelSel.value || "all";
  const clients = Array.from(new Set(logs.map((l) => l.client).filter(Boolean)));
  const models = Array.from(new Set(logs.map((l) => l.model).filter(Boolean)));

  clientSel.innerHTML =
    `<option value="all">${escapeHtml(t("filterAllClients"))}</option>` +
    clients.map((c) => `<option value="${escapeHtml(c)}">${escapeHtml(c)}</option>`).join("");
  modelSel.innerHTML =
    `<option value="all">${escapeHtml(t("filterAllModels"))}</option>` +
    models.map((m) => `<option value="${escapeHtml(m)}">${escapeHtml(m)}</option>`).join("");

  clientSel.value = clients.includes(prevClient) ? prevClient : "all";
  modelSel.value = models.includes(prevModel) ? prevModel : "all";
}

function renderLogsTable() {
  const logs = Array.isArray(bridgeState.logs) ? bridgeState.logs : [];
  updateLogFilters(logs);
  const fClient = document.getElementById("filter-client")?.value || "all";
  const fModel = document.getElementById("filter-model")?.value || "all";

  const filtered = logs.filter((row) => {
    if (fClient !== "all" && row.client !== fClient) return false;
    if (fModel !== "all" && row.model !== fModel) return false;
    return true;
  });

  const emptyEl = document.getElementById("logs-empty");
  const wrapEl = document.getElementById("logs-table-wrap");
  const tbody = document.getElementById("logs-tbody");

  if (filtered.length === 0) {
    if (emptyEl) emptyEl.style.display = "flex";
    if (wrapEl) wrapEl.style.display = "none";
  } else {
    if (emptyEl) emptyEl.style.display = "none";
    if (wrapEl) wrapEl.style.display = "block";
    if (tbody) {
      tbody.innerHTML = filtered
        .slice(0, 60)
        .map((row) => {
          const ok = Number(row.status) >= 200 && Number(row.status) < 300;
          const statusCls = ok ? "chip chip-ok" : "chip chip-err";
          const timeDisplay = row.time || (row.timestamp || "").slice(11, 19);
          const provDisplay = row.provider
            ? `${escapeHtml(row.provider)} <span class="chip mono" style="font-size:0.68rem;">${escapeHtml(row.protocol || "")}</span>`
            : `<span class="mono">${escapeHtml(row.protocol || "—")}</span>`;
          return `<tr>
            <td class="mono">${escapeHtml(timeDisplay)}</td>
            <td>${escapeHtml(row.client || "Client")}</td>
            <td>${provDisplay}</td>
            <td class="mono">${escapeHtml(row.model || "")}</td>
            <td><span class="${statusCls}">${escapeHtml(String(row.status || 200))}</span></td>
            <td class="mono">${Number(row.inTokens || 0).toLocaleString()} / ${Number(row.outTokens || 0).toLocaleString()} / ${Number(row.cachedTokens || 0).toLocaleString()} / <span style="color:var(--status-online);">-${Number(row.savedTokens || 0).toLocaleString()}</span></td>
            <td class="mono">${Number(row.latency || 0)} ms</td>
          </tr>`;
        })
        .join("");
    }
  }
}

function updateUsageMetrics() {
  const m = bridgeState.metrics || {};
  const totalIn = Number(m.inputTokensTotal || 0);
  const totalOut = Number(m.outputTokensTotal || 0);
  const totalCached = Number(m.cachedTokensTotal || 0);
  const totalSaved = Number(m.tokensSavedTotal || 0);
  const totalFailovers = Number(m.failoversTotal || 0);
  const totalTokens = totalIn + totalOut;

  const setTxt = (id, val) => {
    const el = document.getElementById(id);
    if (el) el.textContent = String(val);
  };

  setTxt("stat-total-req", Number(m.requestsTotal || 0).toLocaleString());
  setTxt(
    "stat-failovers-sub",
    currentLang === "ar"
      ? `تبديل تلقائي: ${totalFailovers} • مزودون: ${bridgeState.providersCount || 1}`
      : `Auto-Failovers: ${totalFailovers} • Providers: ${bridgeState.providersCount || 1}`,
  );
  setTxt("stat-total-tokens", totalTokens.toLocaleString());
  setTxt("stat-inout-sub", `${totalIn.toLocaleString()} in / ${totalOut.toLocaleString()} out`);
  setTxt("stat-cached-tokens", (totalCached + totalSaved).toLocaleString());
  setTxt(
    "stat-cache-percent",
    currentLang === "ar"
      ? `كاش: ${totalCached.toLocaleString()} • محسّن السياق: ${totalSaved.toLocaleString()}`
      : `Cache: ${totalCached.toLocaleString()} • Optimizer: ${totalSaved.toLocaleString()}`,
  );
  setTxt("stat-shield-saves", (Number(m.rateLimitShieldHits || 0) + totalFailovers).toLocaleString());
  setTxt("stat-errors-sub", currentLang === "ar" ? `إعادة المحاولة: ${m.retriesTotal || 0}` : `Retries: ${m.retriesTotal || 0}`);
  setTxt("chip-active-provider", `${currentLang === "ar" ? "المزود" : "Provider"}: ${bridgeState.activeProvider || "—"}`);
  setTxt(
    "chip-local-auth",
    bridgeState.requireLocalAuth
      ? currentLang === "ar" ? "مفتاح محلي محمي" : "Local Auth Protected"
      : currentLang === "ar" ? "وصول محلي مفتوح" : "Open Localhost",
  );
  setTxt("chip-effort", `Effort: ${bridgeState.defaultReasoningEffort || "medium"}`);
  setTxt("chip-uptime", `Uptime: ${bridgeState.uptimeSeconds || 0}s`);

  const opusId = bridgeState.models?.opus || "gemini-4-neon";
  const sonnetId = bridgeState.models?.sonnet || "gemini-4-carbon";
  const haikuId = bridgeState.models?.haiku || "deepseek-v4.1-flash";
  setTxt("model-name-opus", opusId);
  setTxt("model-name-sonnet", sonnetId);
  setTxt("model-name-haiku", haikuId);

  const stats = m.modelStats || {};
  const opusStat = stats[opusId] || { requests: 0, tokens: 0 };
  const sonnetStat = stats[sonnetId] || { requests: 0, tokens: 0 };
  const haikuStat = stats[haikuId] || { requests: 0, tokens: 0 };
  const sumModelTok = opusStat.tokens + sonnetStat.tokens + haikuStat.tokens;

  const pct = (tok) => (sumModelTok > 0 ? Math.round((tok / sumModelTok) * 100) : 0);
  const opusPct = pct(opusStat.tokens);
  const sonnetPct = pct(sonnetStat.tokens);
  const haikuPct = pct(haikuStat.tokens);

  const reqLabel = currentLang === "ar" ? "طلب" : "reqs";
  setTxt("model-opus-reqs", `${opusStat.requests} ${reqLabel}`);
  setTxt("model-sonnet-reqs", `${sonnetStat.requests} ${reqLabel}`);
  setTxt("model-haiku-reqs", `${haikuStat.requests} ${reqLabel}`);
  setTxt("model-opus-tokens", opusStat.tokens.toLocaleString());
  setTxt("model-sonnet-tokens", sonnetStat.tokens.toLocaleString());
  setTxt("model-haiku-tokens", haikuStat.tokens.toLocaleString());
  setTxt("model-opus-pct", `${opusPct}%`);
  setTxt("model-sonnet-pct", `${sonnetPct}%`);
  setTxt("model-haiku-pct", `${haikuPct}%`);

  document.getElementById("model-opus-bar")?.style.setProperty("width", `${opusPct}%`);
  document.getElementById("model-sonnet-bar")?.style.setProperty("width", `${sonnetPct}%`);
  document.getElementById("model-haiku-bar")?.style.setProperty("width", `${haikuPct}%`);

  renderAgentsPage(m.clientStats);
  renderLogsTable();
}

let lastProbedProviderId = null;

async function runLiveProbe(providerId = null) {
  lastProbedProviderId = typeof providerId === "string" ? providerId : null;
  const modal = document.getElementById("probe-modal");
  const body = document.getElementById("probe-modal-body");
  const orb = document.getElementById("hero-orb-btn");
  const orbTxt = document.getElementById("orb-badge-text");
  modal?.classList.add("open");
  orb?.classList.add("probing");
  if (orbTxt) orbTxt.textContent = t("orbProbing");
  if (body) {
    body.innerHTML = [1, 2, 3]
      .map(() => `<div class="aurora-skeleton" style="height:64px;width:100%;"></div>`)
      .join("");
  }
  try {
    const res = lastProbedProviderId
      ? await fetch(`${API_BASE}/api/providers/probe`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ id: lastProbedProviderId }),
        })
      : await fetch(`${API_BASE}/api/probe-models`, { method: "POST" });
    const data = await res.json();
    const list = Array.isArray(data.results) ? data.results : [];
    if (body) {
      body.innerHTML = list
        .map((r) => {
          const cls = r.ok ? "chip chip-ok" : r.status === 402 ? "chip chip-warn" : "chip chip-err";
          const label = r.ok ? `200 OK (${r.latencyMs}ms)` : `HTTP ${r.status || "ERR"} (${r.latencyMs}ms)`;
          return `<div class="info-box">
            <div class="info-row">
              <div>
                <strong class="mono">${escapeHtml(r.model)}</strong>
                <div class="brand-subtitle mono">${escapeHtml(r.provider || "")} • ${escapeHtml(r.protocol || "")}</div>
              </div>
              <span class="${cls}">${escapeHtml(label)}</span>
            </div>
            ${r.error ? `<div style="font-size:0.78rem;color:var(--status-danger);word-break:break-word;">${escapeHtml(r.error)}</div>` : ""}
          </div>`;
        })
        .join("");
    }
  } catch (err) {
    if (body) {
      body.innerHTML = `<div class="error-banner">${escapeHtml(err.message || "Probe failed")}</div>`;
    }
  } finally {
    orb?.classList.remove("probing");
    if (orbTxt) orbTxt.textContent = t("orbReady");
  }
}

async function postApply(url, btnId, toastKey) {
  const btn = document.getElementById(btnId);
  if (btn) btn.disabled = true;
  try {
    const res = await fetch(`${API_BASE}${url}`, { method: "POST" });
    const data = await res.json();
    if (!res.ok || !data.success) throw new Error(data.error || "Request failed");
    showToast(t(toastKey));
    fetchAppStatus();
  } catch (err) {
    showToast(err.message || "Error", true);
  } finally {
    if (btn) btn.disabled = false;
  }
}

async function clearTelemetry() {
  try {
    const res = await fetch(`${API_BASE}/api/logs/clear`, { method: "POST" });
    if (res.ok) {
      showToast(t("toastCleared"));
      fetchStatus();
    }
  } catch (err) {
    showToast(err.message || "Error", true);
  }
}

// ============================================================================
// EVENT LISTENERS
// ============================================================================
function setupEventListeners() {
  document.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.getAttribute("data-tab")));
  });
  document.querySelectorAll("[data-nav-jump]").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.getAttribute("data-nav-jump")));
  });

  const toggleLang = () => applyLanguage(currentLang === "ar" ? "en" : "ar");
  const toggleTheme = () => applyTheme(currentTheme === "dark" ? "light" : "dark");
  document.getElementById("btn-lang")?.addEventListener("click", toggleLang);
  document.getElementById("btn-lang-mobile")?.addEventListener("click", toggleLang);
  document.getElementById("btn-theme")?.addEventListener("click", toggleTheme);
  document.getElementById("btn-theme-mobile")?.addEventListener("click", toggleTheme);

  // Connected Apps
  document.getElementById("btn-apply-desktop")?.addEventListener("click", () =>
    postApply("/api/apply/claude-desktop", "btn-apply-desktop", "toastDesktopApplied"),
  );
  document.getElementById("btn-apply-code")?.addEventListener("click", () =>
    postApply("/api/apply/claude-code", "btn-apply-code", "toastCodeApplied"),
  );
  document.getElementById("btn-apply-gemini")?.addEventListener("click", () =>
    postApply("/api/apply/gemini-cli", "btn-apply-gemini", "toastGeminiApplied"),
  );
  document.getElementById("btn-apply-dsh")?.addEventListener("click", () =>
    postApply("/api/apply/deepseek-harness", "btn-apply-dsh", "toastDshApplied"),
  );
  const syncAllApps = async () => {
    try {
      const res = await fetch(`${API_BASE}/api/apply/all`, { method: "POST" });
      if (res.ok) {
        showToast(currentLang === "ar" ? "تمت مزامنة جميع التطبيقات المكتشفة بالمفتاح المحلي." : "All detected apps synced with Local Bridge Key.");
        fetchAppStatus();
      }
    } catch (err) {
      showToast(err.message || "Error", true);
    }
  };
  document.getElementById("btn-apply-all-apps")?.addEventListener("click", syncAllApps);
  document.getElementById("btn-sync-all-apps-local")?.addEventListener("click", syncAllApps);

  // Logs & Telemetry
  document.getElementById("filter-client")?.addEventListener("change", renderLogsTable);
  document.getElementById("filter-model")?.addEventListener("change", renderLogsTable);
  document.getElementById("btn-clear-logs")?.addEventListener("click", clearTelemetry);
  document.getElementById("btn-clear-telemetry")?.addEventListener("click", clearTelemetry);

  // Providers & Presets
  document.getElementById("provider-presets-bar")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-preset-id]");
    if (!btn) return;
    const pid = btn.getAttribute("data-preset-id");
    const preset = providerPresets.find((x) => x.presetId === pid);
    if (preset) fillProviderFormFromObj(preset, true);
  });
  document.getElementById("providers-chain-list")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-p-action]");
    if (!btn) return;
    handleProviderRowAction(btn.getAttribute("data-p-action"), btn.getAttribute("data-p-id"));
  });
  document.getElementById("btn-save-provider-entry")?.addEventListener("click", saveProviderEntry);
  document.getElementById("btn-clear-provider-form")?.addEventListener("click", () => {
    fillProviderFormFromObj({ models: { opus: "", sonnet: "", haiku: "" }, protocol: "auto", kind: "custom", cooldownSecs: 60 }, true);
  });
  document.getElementById("btn-new-provider-focus")?.addEventListener("click", () => {
    fillProviderFormFromObj({ models: { opus: "", sonnet: "", haiku: "" }, protocol: "auto", kind: "custom", cooldownSecs: 60 }, true);
    document.getElementById("provider-editor-box")?.scrollIntoView({ behavior: "smooth" });
  });
  document.getElementById("btn-reset-all-circuits")?.addEventListener("click", async () => {
    const res = await fetch(`${API_BASE}/api/providers/reset-health`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({}),
    });
    if (res.ok) {
      const data = await res.json();
      providersList = data.providers || [];
      renderProvidersChain();
      showToast(currentLang === "ar" ? "تمت إعادة تفعيل جميع المزودين." : "All provider circuits reset.");
    }
  });
  document.getElementById("btn-toggle-pe-key")?.addEventListener("click", () => {
    const inp = document.getElementById("pe-key");
    const btn = document.getElementById("btn-toggle-pe-key");
    if (!inp || !btn) return;
    const show = inp.type === "password";
    inp.type = show ? "text" : "password";
    btn.textContent = show ? t("btnHide") : t("btnShow");
  });
  document.getElementById("btn-save-reasoning")?.addEventListener("click", async () => {
    const res = await fetch(`${API_BASE}/api/provider`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        defaultReasoningEffort: document.getElementById("prov-reasoning")?.value,
        reasoningSummary: document.getElementById("prov-summary")?.value,
      }),
    });
    if (res.ok) {
      showToast(currentLang === "ar" ? "تم حفظ إعدادات التفكير." : "Reasoning settings saved.");
      fetchStatus();
    }
  });

  // Local Bridge Key Vault
  document.getElementById("local-auth-required")?.addEventListener("change", async (e) => {
    const res = await fetch(`${API_BASE}/api/local-auth/settings`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ requireLocalAuth: !!e.target.checked }),
    });
    if (res.ok) {
      localAuthState = await res.json();
      renderLocalAuthUI();
      fetchStatus();
    }
  });
  document.getElementById("btn-toggle-local-key")?.addEventListener("click", () => {
    localKeyVisible = !localKeyVisible;
    renderLocalAuthUI();
  });
  const copyPrimaryLocalKey = () => {
    if (localAuthState.primaryKey) copyText(localAuthState.primaryKey);
  };
  document.getElementById("btn-copy-local-key")?.addEventListener("click", copyPrimaryLocalKey);
  document.getElementById("btn-copy-snippet-key")?.addEventListener("click", copyPrimaryLocalKey);
  document.getElementById("btn-rotate-local-key")?.addEventListener("click", async () => {
    const res = await fetch(`${API_BASE}/api/local-auth/rotate`, { method: "POST" });
    const data = await res.json();
    if (res.ok && data.success) {
      await fetchLocalAuth();
      showToast(currentLang === "ar" ? "تم إنشاء مفتاح محلي جديد — اضغط «مزامنة جميع التطبيقات» لتحديثها." : "Local key rotated — click Sync All Apps.");
      fetchAppStatus();
    }
  });
  document.getElementById("btn-create-local-key")?.addEventListener("click", async () => {
    const inp = document.getElementById("new-local-key-name");
    const name = inp?.value?.trim() || "Local Client";
    const res = await fetch(`${API_BASE}/api/local-auth/keys`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ name }),
    });
    if (res.ok) {
      if (inp) inp.value = "";
      await fetchLocalAuth();
      showToast(currentLang === "ar" ? "تم إنشاء مفتاح محلي إضافي." : "Extra local key created.");
    }
  });
  document.getElementById("extra-local-keys-list")?.addEventListener("click", async (e) => {
    const copyBtn = e.target.closest("[data-lkey-copy]");
    if (copyBtn) {
      copyText(copyBtn.getAttribute("data-lkey-copy"));
      return;
    }
    const delBtn = e.target.closest("[data-lkey-del]");
    if (delBtn) {
      const id = delBtn.getAttribute("data-lkey-del");
      await fetch(`${API_BASE}/api/local-auth/keys/delete`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ id }),
      });
      await fetchLocalAuth();
      showToast(currentLang === "ar" ? "تم إلغاء المفتاح المحلي." : "Local key revoked.");
    }
  });

  // Context Optimizer
  document.getElementById("ctx-preset-buttons")?.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-preset]");
    if (!btn) return;
    const preset = btn.getAttribute("data-preset");
    const res = await fetch(`${API_BASE}/api/context-optimizer`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ applyPreset: preset }),
    });
    if (res.ok) {
      const data = await res.json();
      hydrateContextOptForm(data.config, bridgeState.metrics?.tokensSavedTotal || 0);
      showToast(currentLang === "ar" ? `تم تفعيل وضع ضبط السياق: ${preset}` : `Context optimizer preset applied: ${preset}`);
    }
  });
  document.getElementById("btn-save-optimizer")?.addEventListener("click", async () => {
    const payload = {
      enabled: true,
      preset: "custom",
      deduplicateToolOutputs: !!document.getElementById("opt-dedup")?.checked,
      pruneOldToolResults: !!document.getElementById("opt-prune")?.checked,
      slimToolSchemas: !!document.getElementById("opt-slim")?.checked,
      trimWhitespace: !!document.getElementById("opt-trim")?.checked,
      smartThinkingBudget: !!document.getElementById("opt-smart-think")?.checked,
      keepRecentTurns: Number(document.getElementById("opt-keep-turns")?.value || 6),
      maxOldToolResultChars: Number(document.getElementById("opt-old-chars")?.value || 1400),
      maxContextTokens: Number(document.getElementById("opt-max-ctx")?.value || 140000),
      maxToolDescChars: Number(document.getElementById("opt-desc-chars")?.value || 600),
    };
    const res = await fetch(`${API_BASE}/api/context-optimizer`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (res.ok) {
      const data = await res.json();
      hydrateContextOptForm(data.config, bridgeState.metrics?.tokensSavedTotal || 0);
      showToast(currentLang === "ar" ? "تم حفظ إعدادات ضبط السياق وتقليل التوكن." : "Context optimizer settings saved.");
    }
  });

  // Platform Account Management (AgentRouter / New-API)
  document.getElementById("btn-toggle-sys-token")?.addEventListener("click", () => {
    const inp = document.getElementById("plat-sys-token");
    const btn = document.getElementById("btn-toggle-sys-token");
    if (!inp || !btn) return;
    const show = inp.type === "password";
    inp.type = show ? "text" : "password";
    btn.textContent = show ? t("btnHide") : t("btnShow");
  });
  document.getElementById("btn-save-platform")?.addEventListener("click", async () => {
    const payload = {
      baseUrl: document.getElementById("plat-base-url")?.value?.trim(),
      userId: document.getElementById("plat-user-id")?.value?.trim(),
      autoDailyCheckin: !!document.getElementById("plat-auto-checkin")?.checked,
      autoSyncModels: !!document.getElementById("plat-auto-models")?.checked,
    };
    const tok = document.getElementById("plat-sys-token")?.value?.trim();
    if (tok) payload.systemAccessToken = tok;
    const res = await fetch(`${API_BASE}/api/platform/config`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (res.ok) {
      document.getElementById("plat-sys-token").value = "";
      const data = await res.json();
      renderPlatformAccountState(data.account);
      showToast(currentLang === "ar" ? "تم حفظ بيانات الحساب — جاري جلب الرصيد والنماذج..." : "Credentials saved — fetching balance & models...");
      const ok = await refreshPlatformSummary();
      if (ok) {
        await fetchPlatformModels();
        await fetchPlatformTokens();
      }
    }
  });
  document.getElementById("btn-platform-refresh-all")?.addEventListener("click", async () => {
    await refreshPlatformSummary();
    await fetchPlatformModels();
    await fetchPlatformTokens();
  });
  document.getElementById("btn-platform-checkin")?.addEventListener("click", triggerDailyCheckin);
  document.getElementById("btn-overview-checkin")?.addEventListener("click", triggerDailyCheckin);
  document.getElementById("btn-fetch-plat-models")?.addEventListener("click", fetchPlatformModels);
  document.getElementById("btn-auto-map-models")?.addEventListener("click", async () => {
    const res = await fetch(`${API_BASE}/api/platform/models/auto-map`, { method: "POST" });
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Auto-map failed", true);
      return;
    }
    showToast(
      currentLang === "ar"
        ? `تم التوزيع: Opus=${data.models.opus} | Sonnet=${data.models.sonnet} | Haiku=${data.models.haiku}`
        : `Mapped: Opus=${data.models.opus} | Sonnet=${data.models.sonnet} | Haiku=${data.models.haiku}`,
    );
    fetchStatus();
    fetchProviders();
  });
  document.getElementById("plat-models-list")?.addEventListener("click", (e) => {
    const pill = e.target.closest("[data-copy-model]");
    if (pill) copyText(pill.getAttribute("data-copy-model"));
  });

  // Platform Token CRUD
  document.getElementById("btn-refresh-plat-tokens")?.addEventListener("click", fetchPlatformTokens);
  document.getElementById("btn-fetch-plat-logs")?.addEventListener("click", fetchPlatformLogs);
  document.getElementById("ptok-limit-enabled")?.addEventListener("change", (e) => {
    document.getElementById("ptok-models-picker-wrap").style.display = e.target.checked ? "flex" : "none";
  });
  document.getElementById("btn-toggle-new-token-form")?.addEventListener("click", () => {
    const form = document.getElementById("plat-token-form");
    document.getElementById("ptok-edit-id").value = "";
    document.getElementById("ptok-name").value = "AuraBridge-Key";
    document.getElementById("ptok-group").value = platformAccountState.lastGroup || "";
    document.getElementById("ptok-quota").value = "100";
    document.getElementById("ptok-unlimited").checked = true;
    document.getElementById("ptok-limit-enabled").checked = false;
    document.getElementById("ptok-models-picker-wrap").style.display = "none";
    document.getElementById("ptok-models-custom").value = "";
    renderTokenModelCheckboxes([]);
    form.style.display = "flex";
  });
  document.getElementById("btn-cancel-token-form")?.addEventListener("click", () => {
    document.getElementById("plat-token-form").style.display = "none";
  });
  document.getElementById("btn-submit-plat-token")?.addEventListener("click", async () => {
    const editIdRaw = document.getElementById("ptok-edit-id")?.value?.trim();
    const checkedModels = Array.from(
      document.querySelectorAll("#ptok-models-checkboxes input[type=checkbox]:checked"),
    ).map((i) => i.value);
    const customModels = (document.getElementById("ptok-models-custom")?.value || "")
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const mergedModels = Array.from(new Set([...checkedModels, ...customModels]));
    const payload = {
      id: editIdRaw ? Number(editIdRaw) : null,
      name: document.getElementById("ptok-name")?.value?.trim() || "AuraBridge-Key",
      status: 1,
      remainQuotaUsd: Number(document.getElementById("ptok-quota")?.value || 100),
      unlimitedQuota: !!document.getElementById("ptok-unlimited")?.checked,
      modelLimitsEnabled: !!document.getElementById("ptok-limit-enabled")?.checked,
      modelLimits: mergedModels,
      group: document.getElementById("ptok-group")?.value?.trim() || "",
      expiredTime: -1,
    };
    const endpoint = editIdRaw ? "/api/platform/tokens/update" : "/api/platform/tokens/create";
    const res = await fetch(`${API_BASE}${endpoint}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (!res.ok || !data.success) {
      showToast(data.error || "Token save failed", true);
      return;
    }
    document.getElementById("plat-token-form").style.display = "none";
    showToast(currentLang === "ar" ? "تم حفظ المفتاح على المنصة بنجاح." : "Platform key saved.");
    await fetchPlatformTokens();
  });
  document.getElementById("plat-tokens-tbody")?.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-ptok-action]");
    if (!btn) return;
    const action = btn.getAttribute("data-ptok-action");
    const id = Number(btn.getAttribute("data-ptok-id"));
    const tok = platformTokensList.find((x) => x.id === id);
    if (!tok) return;

    if (action === "copy") {
      copyText(tok.key);
    } else if (action === "bind") {
      const res = await fetch(`${API_BASE}/api/platform/tokens/bind`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ key: tok.key }),
      });
      const data = await res.json();
      if (res.ok && data.success) {
        showToast(currentLang === "ar" ? "تم ربط المفتاح بمزود الجسر داخلياً (معزول عن التطبيقات)." : "Key bound to upstream provider internally.");
        fetchProviders();
        fetchStatus();
      }
    } else if (action === "edit") {
      document.getElementById("ptok-edit-id").value = String(tok.id);
      document.getElementById("ptok-name").value = tok.name || "";
      document.getElementById("ptok-group").value = tok.group || "";
      document.getElementById("ptok-quota").value = String(tok.remainQuotaUsd || 100);
      document.getElementById("ptok-unlimited").checked = !!tok.unlimitedQuota;
      document.getElementById("ptok-limit-enabled").checked = !!tok.modelLimitsEnabled;
      document.getElementById("ptok-models-picker-wrap").style.display = tok.modelLimitsEnabled ? "flex" : "none";
      renderTokenModelCheckboxes(tok.modelLimits || []);
      const unpicked = (tok.modelLimits || []).filter((m) => !platformAvailableModels.includes(m));
      document.getElementById("ptok-models-custom").value = unpicked.join(",");
      document.getElementById("plat-token-form").style.display = "flex";
    } else if (action === "delete") {
      const res = await fetch(`${API_BASE}/api/platform/tokens/delete`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ id: tok.id }),
      });
      if (res.ok) {
        showToast(currentLang === "ar" ? "تم حذف المفتاح من المنصة." : "Platform key deleted.");
        await fetchPlatformTokens();
      }
    }
  });

  // Shield & Restart & Updates & Probe
  document.getElementById("btn-save-shield")?.addEventListener("click", async () => {
    const btn = document.getElementById("btn-save-shield");
    btn.disabled = true;
    try {
      const res = await fetch(`${API_BASE}/api/shield`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          maxUpstreamRetries: document.getElementById("shield-retries")?.value,
          minReasoningTokenHeadroom: document.getElementById("shield-headroom")?.value,
          retryBaseDelayMs: document.getElementById("shield-delay")?.value,
          maxConcurrentHeavyRequests: document.getElementById("shield-concurrency")?.value,
        }),
      });
      if (!res.ok) throw new Error("Failed to save shield settings");
      showToast(t("toastShieldSaved"));
      formHydrated = false;
      await fetchStatus();
    } catch (err) {
      showToast(err.message || "Error", true);
    } finally {
      btn.disabled = false;
    }
  });

  document.getElementById("btn-restart")?.addEventListener("click", async () => {
    try {
      await fetch(`${API_BASE}/api/restart`, { method: "POST" });
      showToast(t("toastRestarted"));
      setTimeout(() => {
        fetchStatus();
        fetchAppStatus();
        fetchProviders();
        fetchLocalAuth();
      }, 600);
    } catch (err) {
      showToast(err.message || "Error", true);
    }
  });

  document.getElementById("btn-check-update")?.addEventListener("click", () => checkForUpdates(true));
  document.getElementById("btn-check-update-card")?.addEventListener("click", () => checkForUpdates(true));
  document.getElementById("btn-install-update")?.addEventListener("click", installAppUpdate);
  document.getElementById("btn-install-update-card")?.addEventListener("click", installAppUpdate);

  ["hero-orb-btn", "btn-hero-probe", "btn-open-probe", "btn-probe-inline"].forEach((id) => {
    document.getElementById(id)?.addEventListener("click", () => runLiveProbe(null));
  });
  document.getElementById("btn-rerun-probe")?.addEventListener("click", () => runLiveProbe(lastProbedProviderId));

  document.getElementById("btn-hero-refresh")?.addEventListener("click", () => {
    fetchStatus();
    fetchAppStatus();
  });
  document.getElementById("btn-retry-health")?.addEventListener("click", () => {
    fetchStatus();
    fetchAppStatus();
  });

  const modal = document.getElementById("probe-modal");
  document.getElementById("btn-close-probe")?.addEventListener("click", () => modal?.classList.remove("open"));
  modal?.addEventListener("click", (e) => {
    if (e.target === modal) modal.classList.remove("open");
  });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") modal?.classList.remove("open");
  });
}

let auraWindowHidden = document.hidden;
window.__setAuraHidden = (hidden) => {
  auraWindowHidden = !!hidden;
  document.body?.classList.toggle("aura-hidden", auraWindowHidden);
  if (!auraWindowHidden) {
    fetchStatus();
    fetchAppStatus();
  }
};
document.addEventListener("visibilitychange", () => {
  window.__setAuraHidden(document.hidden);
});

async function initApp() {
  renderIcons();
  setupEventListeners();
  applyLanguage(currentLang);
  if (document.hidden) {
    auraWindowHidden = true;
    document.body.classList.add("aura-hidden");
  }
  try {
    const curWin = window.__TAURI__?.window?.getCurrentWindow?.();
    if (curWin && typeof curWin.isVisible === "function") {
      const visible = await curWin.isVisible();
      if (!visible) {
        auraWindowHidden = true;
        document.body.classList.add("aura-hidden");
      }
    }
  } catch {}
  const tauriInvoke = window.__TAURI__?.core?.invoke || window.__TAURI_INTERNALS__?.invoke;
  if (tauriInvoke) {
    try {
      const bridgeUrl = await tauriInvoke("get_bridge_url");
      if (bridgeUrl) API_BASE = bridgeUrl;
    } catch {}
  }
  if (!auraWindowHidden && !document.hidden) {
    fetchStatus();
    fetchAppStatus();
    fetchProviders();
    fetchLocalAuth();
    fetchContextOptimizer();
    fetchPlatformConfig();
  }
  setTimeout(() => checkForUpdates(false), 2500);
  setInterval(() => {
    if (auraWindowHidden || document.hidden) return;
    fetchStatus();
    fetchAppStatus();
  }, 4000);
}

window.addEventListener("DOMContentLoaded", initApp);
