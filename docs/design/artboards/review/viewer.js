const $ = (id) => document.getElementById(id)
const hints = {
  'KD-C7': 'Pilih sumber dan blok baris dengan seret atau Shift + klik. Lanjutkan dengan Choose type.',
  'KD-C8': 'Coba Override, Change source, lalu Save and connect.',
  'KD-C9': 'Edit connection langsung membuka pemetaan. Connect membuka contoh pencarian tabel.',
  'KD-D5': 'Cari INV-004, ganti mode, lalu gunakan F3 atau Shift + F3. Replace hanya mengubah contoh lokal.',
  'KD-D6': 'Cari INV-0042, Credit atau mail dengan Enter. Coba Stop atau buka hasil invoices.',
}
const limits = {
  'KD-C7':
    'Tiga sumber contoh dan pemilihan blok tersedia. Daftar file project dan penyamaran oleh backend masih perlu diuji di aplikasi.',
  'KD-C8':
    'SSL dan SSH hanya pratinjau. Password memakai contoh tetap. Test connection mensimulasikan respons tanpa menghubungi server.',
  'KD-C9':
    'Nama, key dan mode production mengikuti pilihan di simulasi. Pengelompokan, migrasi dan penyimpanan permanen belum disimulasikan.',
  'KD-D5':
    'Pencarian teks dan penggantian berjalan pada kolom number dan status di sembilan baris contoh. Sintaks lanjutan dan transaksi SQL hanya ditampilkan di desain.',
  'KD-D6':
    'Pencarian dan Stop memakai empat grup contoh. Hasil invoices terhubung ke D5. Opsi pemindaian server dan konfirmasi production hanya dijelaskan di brief.',
}
const bh = Object.keys(hints)
for (const [i,id] of coreUX.ids.entries()) {
  const [title,hint] = coreUX.catalog[i]
  boards[id] = [title, ...(boards[id] ? boards[id].slice(1) : [1060, 640])]
  hints[id] = hint
  limits[id] = (i < 7 ? 'Alur v3.39.3. ' : 'Usulan v3.39.4, belum tersedia di v3.39.3. ') +
    'Semua operasi memakai data contoh. Retry menyimulasikan kondisi yang sudah diperbaiki.'
}
const groups = {
  'Kova · v3.39.3': coreUX.ids.slice(0,7),
  'Pratinjau · v3.39.4': coreUX.ids.slice(7),
  'BH · v3.39': bh,
  Database: /^KD-/,
  Project: /^N-F/,
  Editor: /^WS-/,
  'Template & akses': /^N-G/,
  'Status aplikasi': /^N-/,
  'Alur & storyboard': /^(SB|FM)-/,
  'Sistem desain': /^C-/,
  'Kova UX · v3.39.5': /^K-UX/,
  'Alur Kova (halaman 2)': /^(F[A-H]\d|F[I-L]-|A4-)/,
  'Layar & sitemap': /^(S-|Main$)/,
}
const ids = []
for (const [name, rule] of Object.entries(groups)) {
  const keys = Array.isArray(rule)
    ? rule
    : Object.keys(boards)
        .filter((k) => rule.test(k) && !ids.includes(k))
        .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))
  groups[name] = keys
  ids.push(...keys)
}
const narrow = matchMedia('(max-width: 800px)')
const compact = () => narrow.matches
function fold(hidden) {
  document.body.classList.toggle('fold', hidden)
  $('menu').setAttribute('aria-expanded', String(!hidden))
}
fold(compact())
narrow.addEventListener('change', () => fold(compact()))
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && compact() && !document.body.classList.contains('fold')) {
    fold(true)
    $('menu').focus()
  }
})
let current, live, frame, scale, noticeTimer
function toast(message) {
  $('notice').textContent = message
  $('notice').hidden = false
  clearTimeout(noticeTimer)
  noticeTimer = setTimeout(() => ($('notice').hidden = true), 2800)
}
function go(id, simulate = live) {
  if (!Object.hasOwn(boards, id)) return
  const target = '#' + id + (simulate && hints[id] ? '/demo' : '')
  if (location.hash === target) render()
  else location.hash = target
}
function list() {
  const query = $('search').value.toLowerCase().trim()
  $('list').replaceChildren()
  for (const [name, keys] of Object.entries(groups)) {
    const found = keys.filter((k) => (name + ' ' + k + ' ' + boards[k][0]).toLowerCase().includes(query))
    if (!found.length) continue
    const title = document.createElement('h3')
    title.textContent = name
    $('list').append(title)
    for (const key of found) {
      const btn = document.createElement('button')
      const code = document.createElement('code')
      code.textContent = key
      btn.append(code, boards[key][0])
      btn.classList.toggle('active', key === current)
      btn.onclick = () => {
        if (compact()) fold(true)
        go(key)
      }
      $('list').append(btn)
    }
  }
  if (!$('list').children.length) $('list').textContent = 'Tidak ada hasil'
}
function fit(value) {
  if (!frame) return
  const [, width, height] = boards[current]
  const available = $('stage').clientWidth - (compact() ? 12 : 40)
  scale = value || Math.max(compact() ? 0.68 : 0, Math.min(1.2, available / width))
  $('zoom').textContent = Math.round(scale * 100) + '%'
  $('sheet').style.width = width * scale + 'px'
  $('sheet').style.height = height * scale + 'px'
  frame.style.transform = 'scale(' + scale + ')'
}
// Baca ekspor yang sama dengan artboard mandiri. Versi offline menyertakan isinya.
const cachedStyles = new Map()
async function readFile(path) {
  const response = await fetch(path)
  if (!response.ok) throw new Error(path)
  return response.text()
}
async function loadScreen(id) {
  if (window.offlineBoards) {
    const { markup, sheets } = window.offlineBoards[id]
    return { markup, styles: sheets.map((file) => window.offlineStyles[file]) }
  }
  if (location.protocol === 'file:') throw new Error('Offline bundle required')
  const source = await readFile(id + '.html')
  const parsed = new DOMParser().parseFromString(source, 'text/html')
  const sheets = [...parsed.head.querySelectorAll('link[rel="stylesheet"]')]
  const styles = await Promise.all(
    sheets.map(async (link) => {
      const file = link.getAttribute('href')
      if (!/^[\w-]+\.css$/.test(file)) throw new Error(file)
      if (!cachedStyles.has(file)) cachedStyles.set(file, await readFile(file))
      return cachedStyles.get(file)
    }),
  )
  return { styles, markup: parsed.body.innerHTML }
}
let revision = 0
async function render() {
  const token = ++revision
  const [key, tab] = location.hash.slice(1).split('/')
  current = Object.hasOwn(boards, key) ? key : 'K-UX01'
  const core = coreUX.ids.includes(current)
  live = !!hints[current] && (tab === 'demo' || !key)
  const index = ids.indexOf(current)
  $('id').textContent = current
  $('pos').textContent = index + 1 + ' / ' + ids.length
  $('prev').disabled = index === 0
  $('next').disabled = index === ids.length - 1
  $('mode').textContent = live ? 'Simulasi lokal · data contoh' : 'Artboard asli · statis'
  $('original').setAttribute('aria-pressed', String(!live))
  $('demo').setAttribute('aria-pressed', String(live))
  $('original').classList.toggle('active', !live)
  $('demo').hidden = !hints[current]
  $('demo').classList.toggle('active', live)
  const base = 'https://github.com/devhardiyanto/servel/blob/' + (core ? 'codex/core-ux-artboards' : 'main') + '/docs/'
  $('source').href = base + 'design/artboards/' + current + '.html'
  $('guide').hidden = !hints[current]
  $('guide').textContent = live ? hints[current] : core ? 'Tampilan statis. Pilih Simulasi untuk mencoba skenario.' : 'Desain asli untuk v3.39. Bandingkan dengan mode Simulasi.'
  const brief = document.createElement('a')
  brief.href = core ? 'https://github.com/devhardiyanto/servel/pull/115' : base + 'tasks/v3.39-BH-kova-database-connections-search.md'
  brief.target = '_blank'
  brief.textContent = core ? 'PR v3.39.3' : 'Brief BH'
  if (core && +current.slice(-2) >= 8) {
    const ref = current === 'K-UX12' ? 'N-C4' : 'N-A6'
    brief.href = '#' + ref
    brief.target = '_self'
    brief.textContent = 'Referensi ' + ref
  }
  $('guide').append(brief)
  if (live) {
    const detail = document.createElement('details')
    const summary = document.createElement('summary')
    summary.textContent = 'Cakupan simulasi'
    summary.style.cursor = 'pointer'
    detail.append(summary, limits[current])
    $('guide').append(detail)
  }
  if (frame) frame.dispatchEvent(new Event('dispose'))
  frame = null
  $('sheet').replaceChildren()
  $('sheet').style.height = '0'
  $('error').hidden = true
  list()
  $('list').querySelector('.active')?.scrollIntoView({ block: 'nearest' })
  $('stage').setAttribute('aria-busy', 'true')
  let screen
  try {
    screen = await loadScreen(current)
  } catch {
    if (token !== revision) return
    $('error').textContent =
      location.protocol === 'file:'
        ? 'Jalankan node docs/design/build-review.mjs dari root repo, lalu buka docs/design/dist/index.html.'
        : 'Gagal memuat ' + current + '. Periksa file HTML dan CSS, lalu muat ulang halaman.'
    $('error').hidden = false
    return
  } finally {
    if (token === revision) $('stage').setAttribute('aria-busy', 'false')
  }
  if (token !== revision) return
  frame = document.createElement('div')
  frame.style.width = boards[current][1] + 'px'
  frame.style.height = boards[current][2] + 'px'
  frame.setAttribute('aria-label', boards[current][0])
  frame.lang = 'en'
  const root = frame.attachShadow({ mode: 'open' })
  const css = document.createElement('style')
  css.textContent = screen.styles.map((text) => text.replaceAll(':root{', ':host{')).join('\n')
  const content = document.createElement('div')
  content.innerHTML = screen.markup
  content.querySelectorAll('script,link').forEach((node) => node.remove())
  content.inert = !live
  root.append(css, content)
  $('sheet').replaceChildren(frame)
  if (live) (core ? coreUX.mount : simulateBoard)(content, current)
  $('stage').scrollTo(0, 0)
  fit()
}
$('search').oninput = list
$('menu').onclick = () => fold(!document.body.classList.contains('fold'))
$('zoom').onclick = () => fit()
$('plus').onclick = () => fit(Math.min(2, scale + 0.15))
$('minus').onclick = () => fit(Math.max(0.08, scale - 0.15))
$('prev').onclick = () => go(ids[ids.indexOf(current) - 1])
$('next').onclick = () => go(ids[ids.indexOf(current) + 1])
$('original').onclick = () => go(current, false)
$('demo').onclick = () => go(current, true)
document.addEventListener('click', (e) => {
  if (compact() && !e.target.closest('aside,#menu')) fold(true)
})
window.onhashchange = render
new ResizeObserver(() => fit()).observe($('stage'))
