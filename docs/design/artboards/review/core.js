const coreUX = (() => {
  const catalog = [
    ['Save & start', 'Pilih hasil start, lalu simpan. Periksa jumlah project saat mengulang.', 'Start fails|Save fails|Success'],
    ['Onboarding · Retry', 'Selesaikan setup. Coba Retry setelah penyimpanan gagal.', 'Write denied|Success'],
    ['Open localhost', 'Bandingkan port yang tidak menjawab dengan port alternatif di log.', 'Wrong port|Not responding|Ready'],
    ['Service · Change port', 'Ganti port Redis. Coba ulang restart tanpa menulis ulang konfigurasi.', 'Stop fails|Port busy|Start fails|Save fails|Success'],
    ['Project group · Search', 'Cari shop dan lihat jumlah target tersembunyi sebelum Start all atau Stop all.', 'Stopped|Running|Mixed'],
    ['Onboarding · Copy', 'Coba Copy dengan izin diberikan dan ditolak. Clipboard asli tidak berubah.', 'Allowed|Denied'],
    ['View log · Service', 'Pilih View log untuk berpindah langsung ke sumber terkait.', 'Redis|MySQL|Project'],
    ['Open project · Recovery', 'Buka project. Telusuri tahap yang gagal dan coba port alternatif.', 'Port conflict|Server fails|Success'],
    ['Auto-restart · Limit', 'Lihat error terakhir lalu coba Start again untuk project atau service.', 'Project|Service'],
    ['New project · Background', 'Pilih Hide, buka lagi detailnya atau batalkan sebelum selesai.', 'Success|Install fails'],
    ['Tray & Projects', 'Bandingkan Open dari Tray dan Projects dengan kondisi server yang sama.', 'Service fails|Not responding|Ready'],
    ['Laravel · Large logs', 'Pilih tanggal, periksa batas baca, atau coba pemulihan log.', 'Large file|Empty|Unreadable|Link denied'],
  ]
  const ids = catalog.map((_, i) => 'K-UX' + String(i + 1).padStart(2, '0'))
  const esc = s => String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('"','&quot;')
  const btn = (id, label, primary = false, disabled = false) =>
    `<button data-do="${id}" class="${primary ? 'primary' : ''}" ${disabled ? 'disabled' : ''}>${label}</button>`
  const row = (name, value, tone = '') => `<div class="line"><span>${name}</span><strong class="${tone}">${value}</strong></div>`
  const note = (title, detail, tone = 'bad') => `<div class="notice ${tone}" role="status"><b>${title}</b><div>${detail}</div></div>`
  const actions = (...buttons) => '<footer>' + buttons.join('') + '</footer>'
  const terminal = text => '<pre>' + esc(text) + '</pre>'
  const names = ['acme-shop','acme-api','billing-worker']
  function initial(n, scenario = 0) {
    return { n, scenario, query: 'shop', port: '6380', step: 1, from: 'Tray', writes: 0,
      running: names.map((_, i) => scenario === 1 || (scenario === 2 && i === 0)) }
  }
  function scene(s) {
    const { n, scenario: k, phase: p } = s
    const retry = btn('retry','Retry',true)
    const log = btn('log','View log')
    const success = (title, detail) => note(title,detail,'ok')
    const project = row('acme-shop', 'Laravel · localhost:8000')
    const saved = row('Projects saved', s.saved ? '1' : '0')
    if (p === 'waiting') return note('Checking…','Waiting for the operation to finish.','info')
    if (p === 'log') {
      const source = s.source || 'acme-shop'
      return '<h2>Logs</h2><div class="tabs">' + ['acme-shop','Redis','MySQL'].map(x =>
        btn(x,x,x===source)).join('') + '</div>' + terminal('09:41:08   ' + source + '   Starting…\n09:41:10   ' +
          source + '   ' + (source === s.origin ? s.message : 'Ready')) + actions(btn('back','Back'))
    }
    if (n === 1) return '<h2>Add project</h2>' + project + row('Folder','/home/dev/acme-shop') + saved +
      (p === 'save' ? note('Could not save project','Write permission denied. The server was not started.') :
       p === 'fail' ? note('Saved acme-shop, but start failed.','Port 8000 is already in use.') :
       p === 'ok' ? success('acme-shop is running','The server answered on port 8000.') : '') +
      actions(p === 'fail' ? log + retry : p === 'ok' ? log : p ? retry : btn('run','Save &amp; start',true))
    if (n === 2 && p === 'restart') return '<h2>Projects</h2>' + row('acme-shop','Stopped')
    if (n === 2) return '<h2>First project</h2>' + project + saved +
      (p === 'fail' ? note('Could not save setup','Write permission denied. Your project is already saved.') + actions(retry)
      : p ? success('Setup saved','Projects will open the next time you start Kova.') + actions(btn('restart','Reopen Kova',true))
      : actions(btn('run','Add',true)))
    if (n === 3) return '<h2>Project overview</h2>' + project +
      (p === 'ok' || p === 'alt' ? success('Browser opened','http://localhost:' + (p === 'alt' ? '8001' : '8000')) :
        k === 2 || p === 'ready' ? row('Development server','Running','ok') + actions(btn('run','Open localhost:8000',true)) :
        note('Nothing answers on :8000', k ? 'Still checking. The browser stays closed.' : 'The server printed a different port.','warn') +
        terminal(k ? 'Waiting for localhost:8000…' : 'Server running on http://localhost:8001') +
        actions(btn('ready','Simulate server ready'), k ? '' : btn('alt','Open :8001',true)))
    if (n === 4) {
      const invalid = !/^\d+$/.test(s.port) || +s.port < 1024 || +s.port > 65535
      const same = s.stored === s.port
      return '<h2>Change Redis port</h2>' + row('Last saved port', s.stored || '6379') +
        row('Configuration writes',s.writes) + (p === 'ok' ? success('Redis is running','Update REDIS_PORT=' + s.stored + ' in your project.') :
        '<label>Port on this PC<input id="port" inputmode="numeric" value="' + esc(s.port) + '"></label>' +
        (invalid ? note('Invalid port','Choose a port from 1024 to 65535.') : p === 'fail' ?
        note(k === 3 ? 'Could not save the port' : 'Port setting saved. Could not restart Redis.',
          ['Stop failed.','Port is in use.','Start failed.','Write permission denied.'][k]) : '') +
        actions(btn(p === 'fail' ? 'retry' : 'run',same ? 'Retry restart' : 'Change port and start',true,invalid)))
    }
    if (n === 5) {
      const visible = name => name.includes(s.query.trim().toLowerCase())
      const group = start => {
        const targets = names.filter((_,i) => s.running[i] !== start)
        const scope = s.query.trim() ? ' ' + targets.length + ' in group (' + targets.filter(x=>!visible(x)).length + ' hidden)' : ''
        return btn(start ? 'start' : 'stop',(start ? 'Start' : 'Stop') + ' all' + scope,start,!targets.length)
      }
      return '<h2>Projects</h2><label>Search projects<input id="query" value="' + esc(s.query) + '"></label>' +
        (names.some(visible) ? '<h3>Workspace · 3 projects</h3>' + names.map((x,i) => visible(x) ?
          row(x,s.running[i] ? 'Running' : 'Stopped',s.running[i] ? 'ok' : '') : '').join('') +
          actions(group(false),group(true)) : '<p>No projects found.</p>') + actions(btn('clear','Clear search'))
    }
    if (n === 6) return '<h2>Install mise manually</h2><p>Run this command in a terminal, then check again.</p>' +
      terminal('curl https://mise.run | sh') + (p ? k ? note('Could not copy the command.','Select the text and copy it manually.') :
      success('Copied curl https://mise.run | sh','Clipboard permission granted in this example.') : '') + actions(btn('run','Copy',true))
    if (n === 7) return '<h2>Logs</h2>' + row('Current source','All sources') + row('Text filter','timeout') +
      note((['Redis','MySQL','acme-shop'][k]) + ' stopped unexpectedly','Automatic restart failed.','warn') + actions(log)
    if (n === 8 || n === 11) {
      const conflict = !k && !s.fixed
      const port = s.fixed ? 3307 : 3306
      const bad = p === 'fail'
      return (n === 11 ? '<div class="tabs">' + ['Tray','Projects'].map(x=>btn(x,x,s.from===x)).join('') + '</div>' : '') +
        '<h2>' + (n === 11 && s.from === 'Tray' ? 'Kova tray' : 'Projects') + '</h2>' + project +
        (p === 'ok' ? success('Browser opened','MySQL · ' + port + ' · http://localhost:8000') :
          !bad ? actions(btn('run','Open',true)) :
          note("acme-shop wasn’t opened",conflict ? 'MySQL could not start. Port 3306 is in use.' :
          k === 1 && n === 11 ? 'The server did not respond on port 8000.' : 'The development server exited with code 1.') +
          row('1  MySQL · ' + port,conflict ? 'Failed' : 'Running',conflict ? 'bad' : 'ok') +
          row('2  Development server',conflict ? 'Skipped' : 'Failed') + row('3  Browser','Not opened') +
          actions(log,conflict ? btn('fix','Use 3307',true) : retry))
    }
    if (n === 9) return '<h2>Automatic restart</h2>' + row(k ? 'Redis' : 'acme-shop',p ? 'Running' : 'Stopped') +
      (p ? success('Started manually','The automatic restart counter has reset.') :
      note('Automatic restart stopped','3 attempts failed. Last error: port ' + (k ? '6379' : '8000') + ' is busy.') +
      actions(log,btn('retry','Start again',true)))
    if (n === 10) {
      const steps = ['Create folder','Install dependencies','npm install','Build assets','Add to Projects']
      const status = p === 'done' ? 'Project ready' : p === 'fail' ? 'Installation failed' : p === 'cancel' ? 'Creation cancelled' :
        'Step ' + s.step + ' of 5 · ' + steps[s.step-1]
      return s.hidden ? '<h2>Projects</h2>' + row('acme-api','Running','ok') + note('acme-shop',status,'info') +
        actions(btn('show','View details',true)) : '<h2>New project · acme-shop</h2>' +
        row('Laravel',status) + '<progress max="5" value="' + s.step + '"></progress>' +
        terminal(steps.slice(0,s.step).join('\n')) +
        (p === 'done' ? success('Added to Projects','acme-shop is ready to start.') :
         p === 'fail' ? note('npm install failed','The registry did not respond.') + actions(retry) :
         p === 'cancel' ? note('Creation cancelled','The folder was kept.','warn') :
         actions(btn('cancel','Cancel'),btn('hide','Hide',true)))
    }
    const older = s.day === 'older'
    return '<h2>Laravel log</h2><div class="tabs">' + btn('today','Today',!older) + btn('older','Older days',older) + '</div>' +
      row('storage/logs',older ? 'laravel-2026-12-13.log' : 'laravel-2026-12-14.log') +
      (older || !k || p === 'ok' ? row('Lines read',older ? '122 of 122' : 'Latest 5,000 · 18 MB file') +
        terminal('09:41:08   INFO     Request received\n09:41:09   ERROR    Database connection lost') +
        (p === 'editor' ? success('Kova Editor','Opened the complete log file.') : actions(btn('editor','Open in Kova Editor',true))) :
        k === 1 ? note('No log entries yet',p ? 'Folder opened · storage/logs' : 'Waiting for the first entry.','info') + actions(btn('folder','Open storage/logs')) :
        k === 2 ? note('Unable to read log','Permission denied.') + actions(retry) :
        note('Link rejected',p ? 'Path copied in this example.' : 'The file is outside the project.') + actions(btn('copy','Copy path')))
  }
  function page(s) {
    const [title,,choices] = catalog[s.n-1]
    const version = s.n < 8 ? 'v3.39.3' : 'Preview · v3.39.4'
    const section = ['Projects','Setup','Projects','Services','Projects','Setup','Logs','Projects','Services','Projects','Tray','Logs'][s.n-1]
    return `<main class="core">
      <header><svg width="28" height="30" viewBox="0 0 28 30" fill="none" stroke-width="4" stroke-linecap="round"><path d="M5 4V26M6 17L22 4" stroke="currentColor"/><path d="M13 12L23 26" stroke="var(--accent)"/></svg>
        <b>Kova</b><span>/</span>${section}<small>${version}</small></header>
      <div class="bar"><label>Scenario <select aria-label="Scenario">${choices.split('|').map((x,i)=>
        '<option value="'+i+'" '+(i===s.scenario?'selected':'')+'>'+x+'</option>').join('')}</select></label>${btn('reset','Reset')}</div>
      <section><aside><small>${ids[s.n-1]}</small><h1>${title}</h1>
        <p>${['Save the project once. Check what happens if the server cannot start.',
        'Finish setup only after your preferences are saved.',
        'Wait for a response before opening the browser.',
        'Save the port, then restart Redis. Each operation has its own result.',
        'Group actions include eligible projects hidden by the search.',
        'Copy the install command or select it manually.',
        'Jump from a notification to the right source, even with an active filter.',
        'Find the failed step and resolve it before opening the browser.',
        'Check the last error after automatic retries stop.',
        'Hide the window to keep working. Creation continues in the background.',
        'Open the same project from either entry point.',
        'Review recent entries and switch between daily log files.'][s.n-1]}</p>
        <div class="steps">${Array.from({length:12},(_,i)=>'<i class="'+(s.n===i+1?'here':'')+'"></i>').join('')}</div></aside>
        <article aria-live="polite">${scene(s)}</article></section>
      <div class="status"><span>Local simulation</span><span>Sample data only</span></div></main>`
  }
  function mount(el,id) {
    const n = ids.indexOf(id)+1
    let s = initial(n)
    let timer
    const draw = () => {
      clearTimeout(timer)
      el.innerHTML = page(s)
      if (n === 10 && !s.phase) timer = setTimeout(() => {
        if (s.scenario && s.step === 3 && !s.fixed) s.phase = 'fail'
        else if (s.step === 5) s.phase = 'done'
        else s.step++
        draw()
      },2200)
    }
    el.getRootNode().host.addEventListener('dispose',()=>clearTimeout(timer))
    el.onchange = e => {
      if (e.target.tagName !== 'SELECT') return
      s = initial(n,+e.target.value)
      draw()
      el.querySelector('select').focus()
    }
    el.oninput = e => {
      const { id, value, selectionStart } = e.target
      if (!['query','port'].includes(id)) return
      s[id] = value
      draw()
      const input = el.querySelector('#'+id)
      input.focus()
      input.setSelectionRange(selectionStart,selectionStart)
    }
    el.onclick = e => {
      const a = e.target.dataset.do
      const k = s.scenario
      if (!a) return
      if (a === 'reset') s = initial(n,k)
      else if (a === 'clear') s.query = ''
      else if (a === 'start' || a === 'stop') s.running.fill(a === 'start')
      else if (a === 'show' || a === 'hide') s.hidden = a === 'hide'
      else if (a === 'Tray' || a === 'Projects') { s.from = a; s.phase = '' }
      else if (a === 'older' || a === 'today') { s.day = a; s.phase = '' }
      else if (a === 'log') {
        s.prev = s.phase
        s.origin = s.source = n === 7 ? ['Redis','MySQL','acme-shop'][k] : n === 9 && k ? 'Redis' :
          (n === 8 || n === 11) && !k ? 'MySQL' : 'acme-shop'
        s.message = s.phase === 'ok' ? 'Ready' : n === 7 ? 'Automatic restart failed' :
          n === 11 && k ? 'Connection timed out' : n === 8 && k ? 'Exit code 1' : 'Port already in use'
        s.phase = 'log'
      } else if (['Redis','MySQL','acme-shop'].includes(a)) s.source = a
      else if (a === 'back') s.phase = s.prev
      else if (a === 'retry' && n === 10) { s.fixed = true; s.phase = '' }
      else if (['run','retry','fix'].includes(a) && n !== 6) {
        s.phase = 'waiting'
        draw()
        timer = setTimeout(() => {
          s.phase = 'ok'
          if (a === 'run') {
            if (n === 1) s.phase = ['fail','save','ok'][k]
            if (n === 2 && !k || n === 4 && k < 4 || [8,11].includes(n) && k < 2) s.phase = 'fail'
          }
          if (n === 1 || n === 2) s.saved = s.phase !== 'save'
          if (n === 4 && !(k === 3 && a === 'run') && s.stored !== s.port) { s.writes++; s.stored = s.port }
          if (a === 'fix') s.fixed = true
          draw()
        },550)
        return
      } else s.phase = a
      draw()
    }
    draw()
  }
  function snapshot(n) {
    const state = initial(n)
    if ([1,2,4,8,11].includes(n)) state.phase = 'fail'
    if (n === 1 || n === 2) state.saved = true
    if (n === 4) { state.stored = state.port; state.writes = 1 }
    if (n === 6) state.phase = 'run'
    if (n === 10) state.step = 3
    return page(state)
  }
  return { catalog, ids, mount, snapshot }
})()
