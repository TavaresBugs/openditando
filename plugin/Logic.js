.pragma library

// Pure domain helpers shared by Service.qml, BarWidget.qml, and the standalone window.
// Keep this free of Qt/Quickshell APIs so it runs identically on Linux, Mac, and Windows.

var CJK_RE = /[\u3040-\u309F\u30A0-\u30FF\u3100-\u312F\u31F0-\u31FF\u3400-\u4DBF\u4E00-\u9FFF\uF900-\uFAFF\uFF66-\uFF9F]/g
var HAS_WORD_CHAR_RE = /[0-9A-Za-z\u00C0-\u024F\u0370-\u03FF\u0400-\u052F\u0530-\u058F\u0590-\u05FF\u0600-\u06FF\u0900-\u0DFF\u0E00-\u0EFF\u1000-\u109F\u10A0-\u10FF\u1200-\u137F\u1780-\u17FF\u1800-\u18AF\u1E00-\u1EFF\uAC00-\uD7AF]/

function formatNumber(value, decimals, groupSep, decSep) {
  var n = Number(value)
  if (!isFinite(n)) n = 0
  var sign = n < 0 ? "-" : ""
  var abs = Math.abs(n)
  var fixed = decimals !== undefined ? abs.toFixed(decimals) : String(Math.round(abs))
  var parts = fixed.split(".")
  var grouped = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, groupSep || ".")
  if (parts.length > 1) return sign + grouped + (decSep || ",") + parts[1]
  return sign + grouped
}

function formatMB(bytes, formatNum) {
  return formatNum(Math.max(0, Number(bytes) || 0) / 1000000, 1)
}

function formatDuration(seconds, t, formatNum) {
  var total = Math.max(0, Math.round(Number(seconds) || 0))
  if (total < 60) return t("secondsShort").arg(formatNum(total))
  if (total < 3600) {
    var mins = Math.floor(total / 60)
    var secs = total % 60
    if (secs === 0) return t("minutesShort").arg(formatNum(mins))
    return t("minutesSecondsShort").arg(formatNum(mins)).arg(formatNum(secs))
  }
  var hrs = Math.floor(total / 3600)
  var remMins = Math.floor((total % 3600) / 60)
  if (remMins === 0) return t("hoursShort").arg(formatNum(hrs))
  return t("hoursMinutesShort").arg(formatNum(hrs)).arg(formatNum(remMins))
}

function countWords(text) {
  if (!text) return 0
  var s = String(text)
  var cjk = s.match(CJK_RE)
  var count = cjk ? cjk.length : 0
  var rest = s.replace(CJK_RE, " ")
  var parts = rest.split(/[\s\u3000\u00A0\/\\|]+/)
  for (var i = 0; i < parts.length; i++) {
    if (parts[i] && HAS_WORD_CHAR_RE.test(parts[i])) count++
  }
  return count
}

function pad2(n) {
  return n < 10 ? "0" + n : "" + n
}

function localDayKey(ms) {
  var d = new Date(ms)
  if (isNaN(d.getTime())) return ""
  return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate())
}

function parseDayKey(key) {
  var m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(key || ""))
  if (!m) return null
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), 12, 0, 0, 0)
}

function addDays(date, delta) {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + delta, 12, 0, 0, 0)
}

function formatTime(ms) {
  var d = new Date(ms)
  if (isNaN(d.getTime())) return ""
  return pad2(d.getHours()) + ":" + pad2(d.getMinutes())
}

function normalizeHistory(raw) {
  if (!Array.isArray(raw)) return []
  var out = []
  for (var i = 0; i < raw.length; i++) {
    var entry = raw[i]
    if (!entry || typeof entry.text !== "string" || typeof entry.at !== "number") continue
    var item = { text: entry.text, at: entry.at }
    if (typeof entry.seconds === "number" && isFinite(entry.seconds) && entry.seconds >= 0) {
      item.seconds = entry.seconds
    }
    out.push(item)
  }
  return out
}

function normalizeDays(raw) {
  var out = {}
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return out
  var keys = Object.keys(raw)
  for (var i = 0; i < keys.length; i++) {
    var k = keys[i]
    if (!/^\d{4}-\d{2}-\d{2}$/.test(k)) continue
    var v = raw[k]
    if (!v || typeof v !== "object") continue
    out[k] = {
      count: Math.max(0, Math.round(Number(v.count) || 0)),
      words: Math.max(0, Math.round(Number(v.words) || 0)),
      seconds: Math.max(0, Math.round((Number(v.seconds) || 0) * 10) / 10),
      timed: Math.max(0, Math.round(Number(v.timed) || 0))
    }
  }
  return out
}

// "timed" are the words whose time is known: older dictations have none, and must not count as speed.
function daysFromHistory(history) {
  var days = {}
  if (!Array.isArray(history)) return days
  for (var i = 0; i < history.length; i++) {
    var entry = history[i]
    if (!entry || typeof entry.text !== "string" || typeof entry.at !== "number") continue
    var key = localDayKey(entry.at)
    if (!key) continue
    if (!days[key]) days[key] = { count: 0, words: 0, seconds: 0, timed: 0 }
    days[key].count += 1
    days[key].words += countWords(entry.text)
    if (typeof entry.seconds === "number" && isFinite(entry.seconds) && entry.seconds > 0) {
      days[key].seconds = Math.round((days[key].seconds + entry.seconds) * 10) / 10
      days[key].timed += countWords(entry.text)
    }
  }
  return days
}

function recordDay(days, entry) {
  var next = normalizeDays(days)
  if (!entry || typeof entry.text !== "string" || typeof entry.at !== "number") return next
  var key = localDayKey(entry.at)
  if (!key) return next
  var cur = next[key] || { count: 0, words: 0, seconds: 0, timed: 0 }
  var secs = (typeof entry.seconds === "number" && isFinite(entry.seconds) && entry.seconds > 0) ? entry.seconds : 0
  next[key] = {
    count: cur.count + 1,
    words: cur.words + countWords(entry.text),
    seconds: Math.round((cur.seconds + secs) * 10) / 10,
    timed: cur.timed + (secs > 0 ? countWords(entry.text) : 0)
  }
  return next
}

// The last twelve months, as the map shows: on the first of January it must not go back to zero.
function yearStats(days, nowMs) {
  var since = new Date(nowMs)
  since.setFullYear(since.getFullYear() - 1)
  var first = localDayKey(since.getTime())
  var count = 0
  var words = 0
  var seconds = 0
  var timed = 0
  if (days && typeof days === "object") {
    var keys = Object.keys(days)
    for (var i = 0; i < keys.length; i++) {
      if (keys[i] <= first) continue
      var d = days[keys[i]]
      if (!d) continue
      count += Number(d.count) || 0
      words += Number(d.words) || 0
      seconds += Number(d.seconds) || 0
      timed += Number(d.timed) || 0
    }
  }
  var wpm = seconds >= 1 ? Math.round((timed / seconds) * 60) : 0
  return { count: count, words: words, seconds: Math.round(seconds * 10) / 10, wpm: wpm }
}

var RETENTION_OPTIONS = ["forever", "1y", "3m", "1m", "1w"]

function validRetention(value) {
  return RETENTION_OPTIONS.indexOf(value) >= 0 ? value : "forever"
}

function retentionCutoffMs(retention, nowMs) {
  var r = validRetention(retention)
  if (r === "forever") return 0
  var day = 86400000
  if (r === "1w") return nowMs - 7 * day
  if (r === "1m") return nowMs - 30 * day
  if (r === "3m") return nowMs - 90 * day
  if (r === "1y") return nowMs - 365 * day
  return 0
}

function countExpiredHistory(history, retention, nowMs) {
  var cutoff = retentionCutoffMs(retention, nowMs)
  if (cutoff <= 0 || !Array.isArray(history)) return 0
  var expired = 0
  for (var i = 0; i < history.length; i++) {
    if (history[i] && typeof history[i].at === "number" && history[i].at < cutoff) expired++
  }
  return expired
}

function pruneHistory(history, retention, nowMs) {
  if (!Array.isArray(history)) return []
  var cutoff = retentionCutoffMs(retention, nowMs)
  if (cutoff <= 0) return history.slice()
  return history.filter(function(entry) {
    return entry && typeof entry.at === "number" && entry.at >= cutoff
  })
}

function splitList(str) {
  return String(str || "").split(",").map(function(s) { return s.trim() }).filter(Boolean)
}

function formatDateLabel(dayKey, nowMs, t) {
  var d = parseDayKey(dayKey)
  if (!d) return dayKey
  var now = new Date(nowMs)
  var months = splitList(t("monthsLower"))
  var month = months[d.getMonth()] || String(d.getMonth() + 1)
  if (d.getFullYear() === now.getFullYear()) {
    return t("dateShort").arg(String(d.getDate())).arg(month)
  }
  return t("dateYear").arg(String(d.getDate())).arg(month).arg(String(d.getFullYear()))
}

function formatDayHeader(dayKey, nowMs, t) {
  var todayKey = localDayKey(nowMs)
  if (dayKey === todayKey) return t("today")
  var yesterdayDate = addDays(parseDayKey(todayKey), -1)
  if (dayKey === localDayKey(yesterdayDate.getTime())) return t("yesterday")
  return formatDateLabel(dayKey, nowMs, t)
}

function formatCount(count, oneKey, manyKey, t, formatNum, zeroKey) {
  if (count === 0 && zeroKey) return t(zeroKey)
  return t(count === 1 ? oneKey : manyKey).arg(formatNum(count))
}

function formatWpm(wpm, t, formatNum) {
  var n = Math.round(Number(wpm) || 0)
  if (n <= 0) return t("wpmEmpty")
  return t(n === 1 ? "wpmOne" : "wpm").arg(formatNum(n))
}

function formatDayTooltip(cell, nowMs, t, formatNum) {
  if (!cell || cell.future) return ""
  var dateStr = formatDateLabel(cell.key, nowMs, t)
  if (cell.count <= 0) return dateStr + " · " + t("noDictationsDay")
  var dictStr = formatCount(cell.count, "dictationCountOne", "dictationCountMany", t, formatNum)
  var wordsStr = formatCount(cell.words, "wordCountOne", "wordCountMany", t, formatNum)
  return dateStr + " · " + dictStr + " · " + wordsStr
}

// Builds a 53-week (Mon..Sun) grid ending on the current local week.
function buildYearHeatmap(days, nowMs, t) {
  var todayKey = localDayKey(nowMs)
  var today = parseDayKey(todayKey)
  if (!today) return { weeks: 0, cells: [], months: [], maxMetric: 0 }

  var todayDow = (today.getDay() + 6) % 7
  var thisMonday = addDays(today, -todayDow)
  var weeks = 53
  var startMonday = addDays(thisMonday, -(weeks - 1) * 7)

  var cells = []
  var maxMetric = 0
  var map = days || {}

  for (var col = 0; col < weeks; col++) {
    for (var row = 0; row < 7; row++) {
      var dt = addDays(startMonday, col * 7 + row)
      var key = localDayKey(dt.getTime())
      var future = dt.getTime() > today.getTime()
      var info = !future && map[key] ? map[key] : null
      var c = info ? (Number(info.count) || 0) : 0
      var w = info ? (Number(info.words) || 0) : 0
      var s = info ? (Number(info.seconds) || 0) : 0
      var metric = w > 0 ? w : c
      if (metric > maxMetric) maxMetric = metric
      cells.push({
        col: col, row: row, key: key, day: dt.getDate(), month: dt.getMonth(),
        future: future, count: c, words: w, seconds: s, metric: metric, level: 0
      })
    }
  }

  for (var i = 0; i < cells.length; i++) {
    var cell = cells[i]
    if (cell.future || cell.metric <= 0 || maxMetric <= 0) {
      cell.level = 0
    } else {
      var ratio = cell.metric / maxMetric
      if (ratio <= 0.25) cell.level = 1
      else if (ratio <= 0.5) cell.level = 2
      else if (ratio <= 0.75) cell.level = 3
      else cell.level = 4
    }
  }

  var monthNames = splitList(t("months"))
  var months = []
  var lastCol = -10
  var lastMonth = -1
  for (var col2 = 0; col2 < weeks; col2++) {
    var monthAtCol = -1
    for (var r = 0; r < 7; r++) {
      var cItem = cells[col2 * 7 + r]
      if (!cItem.future && cItem.day === 1) {
        monthAtCol = cItem.month
        break
      }
    }
    if (col2 === 0 && monthAtCol < 0) monthAtCol = cells[0].month
    if (monthAtCol >= 0 && monthAtCol !== lastMonth) {
      if (col2 - lastCol < 3 && months.length > 0 && months[months.length - 1].col === 0) months.pop()
      if (col2 - lastCol >= 3 || months.length === 0) {
        months.push({ col: col2, label: monthNames[monthAtCol] || "" })
        lastCol = col2
        lastMonth = monthAtCol
      }
    }
  }

  return { weeks: weeks, cells: cells, months: months, maxMetric: maxMetric }
}

function groupHistory(history, query, nowMs, t) {
  var q = String(query || "").trim().toLowerCase()
  var groups = []
  var byDay = {}
  if (!Array.isArray(history)) return groups

  for (var i = 0; i < history.length; i++) {
    var entry = history[i]
    if (!entry || typeof entry.text !== "string") continue
    if (q && entry.text.toLowerCase().indexOf(q) < 0) continue
    var key = localDayKey(entry.at) || "unknown"
    var group = byDay[key]
    if (!group) {
      group = { dayKey: key, label: formatDayHeader(key, nowMs, t), entries: [] }
      byDay[key] = group
      groups.push(group)
    }
    group.entries.push({
      index: i,
      key: entry.at + "_" + i,
      text: entry.text,
      preview: entry.text.replace(/\s+/g, " ").trim(),
      at: entry.at,
      time: formatTime(entry.at),
      seconds: typeof entry.seconds === "number" ? entry.seconds : 0,
      words: countWords(entry.text)
    })
  }
  return groups
}

// Flat row model for ListView virtualization (day headers + entries in one list).
function flattenHistory(history, query, nowMs, t) {
  var q = String(query || "").trim().toLowerCase()
  var rows = []
  var lastDay = ""
  var groupCount = 0
  if (!Array.isArray(history)) return { rows: rows, groupCount: 0 }

  for (var i = 0; i < history.length; i++) {
    var entry = history[i]
    if (!entry || typeof entry.text !== "string") continue
    if (q && entry.text.toLowerCase().indexOf(q) < 0) continue
    var dayKey = localDayKey(entry.at) || "unknown"
    if (dayKey !== lastDay) {
      lastDay = dayKey
      groupCount++
      rows.push({ kind: "day", key: "day_" + dayKey, label: formatDayHeader(dayKey, nowMs, t) })
    }
    rows.push({
      kind: "entry",
      index: i,
      key: entry.at + "_" + i,
      text: entry.text,
      preview: entry.text.replace(/\s+/g, " ").trim(),
      at: entry.at,
      time: formatTime(entry.at),
      seconds: typeof entry.seconds === "number" ? entry.seconds : 0,
      words: countWords(entry.text)
    })
  }
  return { rows: rows, groupCount: groupCount }
}

// --- Shared panel + window domain helpers ---

function speaks(service, code) {
  if (!service || !service.languages) return false
  return Array.from(service.languages).indexOf(code) >= 0
}

function baseOf(code) {
  return String(code || "").split(/[-_]/)[0]
}

function basesOf(pack) {
  if (!pack || !pack.languages) return []
  var bases = pack.languages.map(function(language) { return baseOf(language.code) })
  return bases.filter(function(base, index) { return bases.indexOf(base) === index })
}

function languageName(code, t) {
  return t("language." + code)
}

function packMatches(pack, target) {
  if (!pack || !target) return false
  return (!!pack.file && pack.file === target) || (!!pack.id && pack.id === target)
}

function packName(pack, service, t, formatNum) {
  var bases = basesOf(pack)
  var usable = (service && service.usable) ? service.usable : []
  var spoken = usable.map(baseOf).find(function(base) { return bases.indexOf(base) >= 0 })
  var primary = languageName(spoken || bases[0], t)
  if (bases.length > 1) return t("packAndMore").arg(primary).arg(formatNum(bases.length - 1))
  return primary
}

function suggestedPackInfo(service, t, formatNum) {
  if (!service) return null
  var s = service.suggested
  if (!s || (!s.file && !s.id)) return null
  var packs = service.packs || []
  var matched = null
  for (var i = 0; i < packs.length; i++) {
    if (packMatches(packs[i], s.id) || packMatches(packs[i], s.file)) {
      matched = packs[i]
      break
    }
  }
  var bases = matched ? basesOf(matched) : (s.languages ? s.languages.map(baseOf) : [baseOf(s.language || "en")])
  var primary = baseOf(s.language || bases[0] || "en")
  var extra = Math.max(0, bases.length - 1)
  var title = extra > 0
    ? t("packAndMore").arg(languageName(primary, t)).arg(formatNum(extra))
    : languageName(primary, t)
  var bytes = Number(s.size) || (matched ? Number(matched.bytes) : 0) || Number(s.total_size) || 0
  var totalBytes = Number(s.total_size) || bytes
  var downloaded = matched ? (Number(matched.downloaded) || 0) : (Number(s.downloaded) || 0)
  var state = matched && matched.state ? matched.state : (s.state || "missing")
  var target = s.file || s.id
  return {
    id: s.id || "",
    file: target,
    code: s.language || primary,
    title: title,
    summary: title + " · " + t("megabytes").arg(formatNum(Math.round(bytes / 1000000))),
    bytes: bytes,
    totalBytes: totalBytes,
    downloaded: downloaded,
    state: state
  }
}

function languageItems(service, t) {
  var installed = []
  if (!service) return { installed: installed, extra: [] }
  var packs = service.installed || []
  for (var i = 0; i < packs.length; i++) {
    var langs = packs[i].languages || []
    for (var j = 0; j < langs.length; j++) {
      var code = langs[j].code
      installed.push({ code: code, label: languageName(code, t), on: speaks(service, code) })
    }
  }
  var extra = []
  if (service.model) {
    var here = installed.map(function(item) { return baseOf(item.code) })
    var others = {}
    var allPacks = service.packs || []
    for (var p = 0; p < allPacks.length; p++) {
      var bs = basesOf(allPacks[p])
      for (var b = 0; b < bs.length; b++) {
        if (here.indexOf(bs[b]) < 0) others[bs[b]] = true
      }
    }
    extra = Object.keys(others).map(function(c) {
      return { code: c, label: languageName(c, t), on: speaks(service, c) }
    }).sort(function(a, b) { return (b.on - a.on) || a.label.localeCompare(b.label) })
  }
  return { installed: installed, extra: extra }
}

function packCatalog(service, t, formatNum) {
  if (!service) return { installed: [], available: [] }
  var offers = {}
  var packs = service.packs || []
  for (var i = 0; i < packs.length; i++) {
    var pack = packs[i]
    if (pack.installed) continue
    var langs = pack.languages || []
    for (var j = 0; j < langs.length; j++) {
      var language = langs[j]
      var base = baseOf(language.code)
      if (!offers[base] || langs.length < offers[base].pack.languages.length) {
        offers[base] = { pack: pack, code: language.code }
      }
    }
  }
  var instPacks = service.installed || []
  for (var k = 0; k < instPacks.length; k++) {
    var bs = basesOf(instPacks[k])
    for (var m = 0; m < bs.length; m++) delete offers[bs[m]]
  }
  var installed = instPacks.map(function(pack) {
    return { id: pack.id || "", file: pack.file, label: packName(pack, service, t, formatNum), value: t("downloaded") }
  })
  var available = Object.keys(offers).map(function(base) {
    var p = offers[base].pack
    var arriving = packMatches(p, service.downloading)
    var isPaused = !arriving && packMatches(p, service.paused)
    var state = p.state || "missing"
    var downloaded = arriving
      ? (Number(service.downloadBytes) || 0)
      : (isPaused && Number(service.downloadBytes) > 0 ? Number(service.downloadBytes) : (Number(p.downloaded) || 0))
    var total = arriving && Number(service.downloadTotal) > 0
      ? Number(service.downloadTotal)
      : (isPaused && Number(service.downloadTotal) > 0 ? Number(service.downloadTotal) : (Number(p.bytes) || 0))
    var partial = !arriving && (isPaused || state === "partial" || downloaded > 0)
    var prog = arriving
      ? Math.max(0, Math.min(1, Number(service.progress) || 0))
      : (partial && total > 0 ? Math.max(0, Math.min(1, downloaded / total)) : -1)
    return {
      id: p.id || "",
      file: p.file,
      code: offers[base].code,
      label: languageName(base, t),
      bytes: total,
      downloaded: downloaded,
      rate: arriving ? (Number(service.downloadRate) || 0) : 0,
      state: state,
      downloading: arriving,
      paused: isPaused,
      partial: partial,
      progress: prog,
      value: arriving
        ? formatNum(Math.round(prog * 100)) + "%"
        : t("megabytes").arg(formatNum(Math.round((Number(p.bytes) || 0) / 1000000)))
    }
  }).sort(function(a, b) { return a.label.localeCompare(b.label) })
  return { installed: installed, available: available }
}

function isSingularDuration(seconds) {
  var total = Math.max(0, Math.round(Number(seconds) || 0))
  if (total < 60) return total === 1
  if (total < 3600) return Math.floor(total / 60) === 1
  return Math.floor(total / 3600) === 1
}

function downloadStatusText(bytes, total, rate, paused, t, formatNum) {
  var gotStr = formatMB(bytes, formatNum)
  var totStr = formatMB(total, formatNum)
  var sizeText = t("downloadOf").arg(gotStr).arg(totStr)
  if (paused) return t("pausedLabel") + " · " + sizeText
  if (rate > 0 && total > bytes) {
    var eta = Math.max(1, Math.ceil((total - bytes) / rate))
    var key = isSingularDuration(eta) ? "timeLeftOne" : "timeLeft"
    return sizeText + " · " + t(key).arg(formatDuration(eta, t, formatNum))
  }
  return sizeText
}

function formatFoundModelName(name, t) {
  var s = String(name || "").trim()
  if (!s) return ""
  var m = /^Servidor local \(porta (\d+)\)$/i.exec(s) || /^Local server \(:(\d+)\)$/i.exec(s)
  if (m) {
    if (t) {
      var tmpl = t("localServerPort")
      if (tmpl && tmpl !== "localServerPort") return tmpl.arg(m[1])
    }
    return "Servidor Local (Porta " + m[1] + ")"
  }
  return s
}

function formatFoundModelDetail(detail, t) {
  var s = String(detail || "").trim()
  if (!s) return ""
  var parts = s.split(" · ")
  for (var i = 0; i < parts.length; i++) {
    var p = parts[i].trim()
    if (!p) continue
    if (/^(https?:\/\/|\/|~\/)/i.test(p)) {
      parts[i] = p
    } else if (/^(neste computador|this computer)$/i.test(p)) {
      parts[i] = t ? t("here") : "Neste Computador"
    } else if (/^internet$/i.test(p)) {
      parts[i] = t ? t("internet") : "Internet"
    } else if (/^[a-z\u00C0-\u024F]/.test(p)) {
      parts[i] = p.charAt(0).toUpperCase() + p.slice(1)
    } else {
      parts[i] = p
    }
  }
  return parts.join(" · ")
}

function sanitizeSingleLine(text) {
  return String(text || "").replace(/[\u0000-\u001F\u007F]+/g, " ").replace(/\s+/g, " ").trim()
}

function isHuggingFacePage(text) {
  var target = sanitizeSingleLine(text)
  if (!target) return false
  if (/^https?:\/\/.+\.(gguf|bin)([?#].*)?$/i.test(target)) return false
  return /^https?:\/\/(www\.)?(huggingface\.co|hf\.co)(\/|$)/i.test(target)
}

function classifyModelTarget(text) {
  var target = String(text || "").trim()
  if (!target) return ""
  if (/^https?:\/\/.+\.(gguf|bin)([?#].*)?$/i.test(target)) return "link"
  if (isHuggingFacePage(target)) return "hf-page"
  if (/^https?:/.test(target)) return "server"
  if (/\.(gguf|bin)$/i.test(target)) return "file"
  return "command"
}

function buildAgentModelPrompt(targetText, enginePath, t) {
  var eng = sanitizeSingleLine(enginePath) || "~/.local/bin/ditando"
  var link = sanitizeSingleLine(targetText)
  if (/^https?:\/\//i.test(link)) {
    return t("form.agentPromptLink").arg(link).arg(eng)
  }
  return t("form.agentPromptGeneric").arg(eng)
}

function deriveModelName(targetText) {
  var s = String(targetText || "").trim()
  if (!s) return ""
  var clean = s.split(/[?#]/)[0].replace(/\/+$/, "")
  if (/^https?:\/\//i.test(clean)) {
    if (/\.(gguf|bin)$/i.test(clean)) {
      var seg = clean.split("/").pop() || ""
      return seg.replace(/\.(gguf|bin)$/i, "") || "Modelo"
    }
    var host = clean.replace(/^https?:\/\//i, "").split("/")[0]
    return host || "Servidor"
  }
  if (/\.(gguf|bin)$/i.test(clean)) {
    var base = clean.split("/").pop() || ""
    return base.replace(/\.(gguf|bin)$/i, "") || "Modelo"
  }
  var first = s.split(/\s+/)[0] || ""
  return first.split("/").pop() || "Modelo"
}

function buildModelRecipe(name, targetText, modelName, key) {
  var target = String(targetText || "").trim()
  var finalName = String(name || "").trim() || deriveModelName(target)
  var kind = classifyModelTarget(target)
  if (kind === "link") return { name: finalName, url: target }
  if (kind === "file") return { name: finalName, file: target }
  return {
    name: finalName,
    run: target,
    model: kind === "server" ? (modelName || "") : "",
    key: kind === "server" ? (key || "") : ""
  }
}

function microphoneName(service, microphones, t) {
  var list = microphones || []
  var mic = service ? service.microphone : ""
  for (var i = 0; i < list.length; i++) {
    if (list[i].name === mic) return list[i].description || list[i].name
  }
  return t("systemMicrophone")
}

function shortcutKeysFrom(list) {
  if (!Array.isArray(list)) return []
  var bind = list.find(function(one) { return /ditando\)?$/i.test((one && one.description) || "") })
  if (!bind) return []
  var mods = [[64, "SUPER"], [4, "CTRL"], [8, "ALT"], [1, "SHIFT"]]
    .filter(function(part) { return bind.modmask & part[0] })
    .map(function(part) { return part[1] })
  var key = String(bind.key || "code:" + bind.keycode).toUpperCase()
  return mods.concat([key])
}

var MOD_ORDER = ["SUPER", "CTRL", "ALT", "SHIFT"]
var MOD_MASKS = { SUPER: 64, CTRL: 4, ALT: 8, SHIFT: 1 }
var ALLOWED_KEYS = (function() {
  var map = {
    SPACE: true, TAB: true, RETURN: true, BACKSPACE: true, DELETE: true,
    INSERT: true, HOME: true, END: true, PAGE_UP: true, PAGE_DOWN: true,
    UP: true, DOWN: true, LEFT: true, RIGHT: true,
    MINUS: true, EQUAL: true, COMMA: true, PERIOD: true, SLASH: true,
    SEMICOLON: true, APOSTROPHE: true, BRACKETLEFT: true, BRACKETRIGHT: true,
    BACKSLASH: true, GRAVE: true, PRINT: true, PAUSE: true, MENU: true
  }
  var c = 0
  for (c = 65; c <= 90; c++) map[String.fromCharCode(c)] = true
  for (c = 48; c <= 57; c++) map[String.fromCharCode(c)] = true
  for (c = 1; c <= 12; c++) map["F" + c] = true
  return map
})()

function isFunctionKey(key) {
  return /^F([1-9]|1[0-2])$/.test(key)
}

function isPlainLetter(key) {
  return /^[A-Z]$/.test(key)
}

function validateShortcutKeys(keys) {
  if (!Array.isArray(keys) || keys.length === 0) return { ok: false, reason: "empty" }
  var mods = {}
  var mainKey = ""
  for (var i = 0; i < keys.length; i++) {
    var tok = String(keys[i] || "").trim().toUpperCase()
    if (!tok || !/^[A-Z0-9_]+$/.test(tok)) return { ok: false, reason: "invalid" }
    if (MOD_MASKS[tok]) {
      if (mods[tok]) return { ok: false, reason: "invalid" }
      mods[tok] = true
    } else if (ALLOWED_KEYS[tok]) {
      if (mainKey) return { ok: false, reason: "invalid" }
      mainKey = tok
    } else {
      return { ok: false, reason: "invalid" }
    }
  }
  if (!mainKey) return { ok: false, reason: "need-key" }
  var modList = MOD_ORDER.filter(function(m) { return !!mods[m] })
  if (modList.length === 0 && !isFunctionKey(mainKey)) {
    return { ok: false, reason: "need-mod" }
  }
  if (modList.length === 1 && modList[0] === "SHIFT" && isPlainLetter(mainKey)) {
    return { ok: false, reason: "shift-letter" }
  }
  var canonical = modList.concat([mainKey])
  return { ok: true, keys: canonical, text: canonical.join(" + ") }
}

function safeLuaShortcut(keys) {
  var res = validateShortcutKeys(keys)
  if (!res.ok) return ""
  if (!/^[A-Z0-9_]+( \+ [A-Z0-9_]+)*$/.test(res.text)) return ""
  return res.text
}

function equalShortcutKeys(a, b) {
  var ra = validateShortcutKeys(a)
  var rb = validateShortcutKeys(b)
  if (!ra.ok || !rb.ok) return false
  return ra.text === rb.text
}

function findShortcutConflict(keys, bindsList, t) {
  var res = validateShortcutKeys(keys)
  if (!res.ok || !Array.isArray(bindsList)) return ""
  var mask = 0
  for (var i = 0; i < res.keys.length - 1; i++) mask |= (MOD_MASKS[res.keys[i]] || 0)
  var mainKey = res.keys[res.keys.length - 1]
  for (var j = 0; j < bindsList.length; j++) {
    var b = bindsList[j]
    if (!b || (b.submap && b.submap !== "")) continue
    if (/ditando\)?$/i.test(b.description || "")) continue
    var bKey = String(b.key || "").toUpperCase()
    if (bKey === "PRIOR") bKey = "PAGE_UP"
    else if (bKey === "NEXT") bKey = "PAGE_DOWN"
    if (Number(b.modmask || 0) === mask && bKey === mainKey) {
      return String(b.description || b.arg || b.dispatcher || "").trim() || (t ? t("shortcutOtherCommand") : "Outro comando")
    }
  }
  return ""
}

function qtModifiersToList(modifiers) {
  var out = []
  if (modifiers & 0x10000000) out.push("SUPER") // Qt.MetaModifier
  if (modifiers & 0x04000000) out.push("CTRL")  // Qt.ControlModifier
  if (modifiers & 0x08000000) out.push("ALT")   // Qt.AltModifier
  if (modifiers & 0x02000000) out.push("SHIFT") // Qt.ShiftModifier
  return out
}

function qtKeyToName(qtKey) {
  if (qtKey >= 0x41 && qtKey <= 0x5A) return String.fromCharCode(qtKey) // A-Z
  if (qtKey >= 0x30 && qtKey <= 0x39) return String.fromCharCode(qtKey) // 0-9
  if (qtKey >= 0x01000030 && qtKey <= 0x0100003B) return "F" + (qtKey - 0x01000030 + 1) // F1-F12
  var table = {
    0x20: "SPACE", 0x01000001: "TAB", 0x01000004: "RETURN", 0x01000005: "RETURN",
    0x01000003: "BACKSPACE", 0x01000007: "DELETE", 0x01000006: "INSERT",
    0x01000010: "HOME", 0x01000011: "END", 0x01000016: "PAGE_UP", 0x01000017: "PAGE_DOWN",
    0x01000013: "UP", 0x01000015: "DOWN", 0x01000012: "LEFT", 0x01000014: "RIGHT",
    0x2D: "MINUS", 0x3D: "EQUAL", 0x2C: "COMMA", 0x2E: "PERIOD", 0x2F: "SLASH",
    0x3B: "SEMICOLON", 0x27: "APOSTROPHE", 0x5B: "BRACKETLEFT", 0x5D: "BRACKETRIGHT",
    0x5C: "BACKSLASH", 0x60: "GRAVE", 0x01000009: "PRINT", 0x01000008: "PAUSE", 0x01000055: "MENU"
  }
  return table[qtKey] || ""
}

function activeLanguagesSummary(service, t, formatNum) {
  var data = languageItems(service, t)
  var active = data.installed.filter(function(item) { return item.on })
  if (active.length === 0) return t("tinyAsrLanguagesNone")
  if (active.length === 1) return t("tinyAsrLanguagesOne").arg(active[0].label)
  if (active.length === 2) return t("tinyAsrLanguagesTwo").arg(active[0].label).arg(active[1].label)
  return t("tinyAsrLanguagesMany").arg(active[0].label).arg(active[1].label).arg(formatNum(active.length - 2))
}

var KEY_LABELS = {
  SUPER: "Super", CTRL: "Ctrl", ALT: "Alt", SHIFT: "Shift",
  RETURN: "Enter", TAB: "Tab", BACKSPACE: "Backspace", DELETE: "Delete",
  INSERT: "Insert", HOME: "Home", END: "End", PAGE_UP: "Page Up", PAGE_DOWN: "Page Down",
  UP: "Up", DOWN: "Down", LEFT: "Left", RIGHT: "Right",
  PRINT: "Print", PAUSE: "Pause", MENU: "Menu", ESCAPE: "Esc",
  MINUS: "-", EQUAL: "=", COMMA: ",", PERIOD: ".", SLASH: "/",
  SEMICOLON: ";", APOSTROPHE: "'", BRACKETLEFT: "[", BRACKETRIGHT: "]",
  BACKSLASH: "\\", GRAVE: "`"
}

function formatShortcutKey(key, t) {
  var upper = String(key || "").toUpperCase()
  if (upper === "SPACE") return t("space")
  if (KEY_LABELS[upper]) return KEY_LABELS[upper]
  return upper
}

function formatShortcut(keys, t) {
  if (!Array.isArray(keys) || keys.length === 0) return ""
  return keys.map(function(k) { return formatShortcutKey(k, t) }).join(" + ")
}

function parseHeard(text) {
  return String(text || "").split(",").map(function(s) { return s.trim() }).filter(Boolean)
}

function isServerRun(text) {
  return classifyModelTarget(text) === "server"
}

function age(at, nowMs, t, formatNum) {
  var minutes = Math.floor((nowMs - at) / 60000)
  if (minutes < 1) return t("now")
  if (minutes < 60) return t("minutes").arg(formatNum(minutes))
  if (minutes < 1440) return t("hours").arg(formatNum(Math.floor(minutes / 60)))
  return t("days").arg(formatNum(Math.floor(minutes / 1440)))
}
