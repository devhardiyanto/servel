const connection = {
  start: 13,
  end: 18,
  source: '.env file',
  name: 'acme-shop · logs',
  type: 'MySQL',
  production: false,
  local: {},
  keys: {
    Host: 'DB_LOG_HOST',
    Port: 'DB_LOG_PORT',
    Database: 'DB_LOG_DATABASE',
    User: 'DB_LOG_USERNAME',
    Password: 'DB_LOG_PASSWORD',
  },
  values: {
    DB_LOG_HOST: '127.0.0.1',
    DB_LOG_PORT: '3307',
    DB_LOG_DATABASE: 'acme_logs',
    DB_LOG_USERNAME: 'logger',
    DB_LOG_PASSWORD: 'hidden',
  },
}
let invoiceSearch = ''
let draft
let removed = false
let editExisting = false
function simulateBoard(doc, id) {
  const one = (s) => doc.querySelector(s)
  const all = (s) => Array.from(doc.querySelectorAll(s))
  const set = (s, text) => (one(s).textContent = text)
  const jump = (key) => go('KD-' + key, true)
  const style = document.createElement('style')
  style.textContent =
    '[hidden]{display:none!important}.kd3-env{user-select:none;overflow:auto}.kd3-ln,.kd3-add,button:not(:disabled){cursor:pointer}.kd3-side{overflow:auto}.kd3-ln:focus-visible{outline:1px solid #76cefa;outline-offset:-1px}button:focus-visible{outline:2px solid #76cefa}.kd3-info dd{overflow-wrap:anywhere}'
  doc.prepend(style)
  function select(buttons, chosen) {
    buttons.forEach((b) => {
      b.classList.toggle('on', b === chosen)
      b.setAttribute('aria-checked', String(b === chosen))
    })
  }
  function keys(names) {
    one('.kd3-keys').replaceChildren(
      ...names.filter(Boolean).map((name) => {
        const chip = document.createElement('span')
        chip.className = 'kd3-key'
        chip.textContent = name
        return chip
      }),
    )
  }
  all('.kd3-add').forEach((b) => (b.onclick = () => jump('C7')))
  const editing = id === 'KD-C7' || id === 'KD-C8'
  if (!editing) { draft = null; editExisting = false }
  if (editing && !draft) draft = structuredClone(connection)
  const c = editing ? draft : connection
  const cancel = () => {
    draft = null
    jump('C9')
  }
  if (editing)
    doc.onkeydown = (e) => {
      if (e.key === 'Escape') cancel()
    }
  if (id === 'KD-C7') {
    const lines = all('.kd3-ln')
    const sources = all('.kd3-src button')
    let anchor = c.start
    let cursor = c.end
    function block(n, extend) {
      if (!extend) anchor = n
      cursor = n
      c.start = Math.min(anchor, n)
      c.end = Math.max(anchor, n)
      c.values = {}
      lines.forEach((line, i) => {
        const used = i + 1 >= c.start && i + 1 <= c.end
        line.classList.toggle('sel', used)
        line.setAttribute('aria-selected', String(used))
        line.tabIndex = i + 1 === cursor ? 0 : -1
        const key = line.querySelector('.k')?.textContent
        if (used && key)
          c.values[key] = key.includes('PASSWORD') ? 'hidden' : line.querySelector('.v').textContent
      })
      keys(Object.keys(c.values))
      set('.kd3-side p', c.end - c.start + 1 + ' lines, ' + c.start + ' to ' + c.end)
      one('.kd-df .pri').disabled = !Object.keys(c.values).length
    }
    function source(b) {
      c.source = b.textContent
      select(sources, b)
      set(
        '.kd3-src > span',
        c.source === '.env file'
          ? '/home/dev/acme-shop/.env · 25 lines'
          : 'Kova · ' + c.source + ' · 25 lines',
      )
      lines[13].querySelector('.v').textContent = c.source === 'staging' ? 'db.example.test' : '127.0.0.1'
      block(cursor, true)
    }
    sources.forEach((b) => (b.onclick = () => source(b)))
    source(sources.find((b) => b.textContent === c.source))
    const box = one('.kd3-env')
    box.setAttribute('role', 'listbox')
    box.setAttribute('aria-multiselectable', 'true')
    lines.forEach((line, i) => {
      line.setAttribute('role', 'option')
      line.onmousedown = (e) => {
        block(i + 1, e.shiftKey)
        line.focus()
      }
      line.onmouseenter = (e) => {
        if (e.buttons === 1) block(i + 1, true)
      }
      line.onkeydown = (e) => {
        if (['ArrowDown', 'ArrowUp'].includes(e.key)) {
          e.preventDefault()
          block(Math.max(1, Math.min(lines.length, cursor + (e.key === 'ArrowDown' ? 1 : -1))), e.shiftKey)
          lines[cursor - 1].focus()
        }
      }
    })

    one('.kd-df .quiet').onclick = cancel
    one('.kd-dh button').onclick = cancel

    one('.kd-df .pri').onclick = () => {
      const names = Object.keys(c.values)
      c.type = names.some((k) => k.startsWith('REDIS_')) ? 'Redis' : 'MySQL'
      c.name =
        'acme-shop · ' +
        (c.type === 'Redis' ? 'cache' : names.some((k) => k.startsWith('DB_LOG_')) ? 'logs' : 'main')
      for (const field in c.keys)
        c.keys[field] =
          names.find((k) => k.endsWith('_' + (field === 'User' ? 'USERNAME' : field.toUpperCase()))) || ''
      c.production = c.values[c.keys.Host] === 'db.example.test'
      jump('C8')
    }
  } else if (id === 'KD-C8') {
    const tabs = all('.env-tabs button')
    const panels = all('.env-settings')
    tabs.forEach((button, index) => {
      button.onclick = () => {
        panels.forEach((panel, i) => { panel.hidden = i !== index })
        tabs.forEach((tab, i) => tab.setAttribute('aria-pressed', String(i === index)))
      }
    })
    if (editExisting) {
      set('#d7', 'Edit ' + c.name)
      set('.kd-df .add', 'Save changes')
    }
    const types = all('.kd3-type')
    const result = one('.kd-res')
    result.hidden = true
    const choose = (b) => {
      select(types, b)
      c.type = b.lastChild.textContent
      result.hidden = true
    }
    types.forEach((b) => (b.onclick = () => choose(b)))
    choose(types.find((b) => b.lastChild.textContent === c.type) || types[0])
    set('.kd3-types + span', 'Check the field mapping before adding this connection.')
    all('.kd3-map tr select').forEach((input) => {
      const row = input.closest('tr')
      const field = row.cells[0].textContent
      input.replaceChildren(new Option('None', ''), ...Object.keys(c.values).map((k) => new Option(k, k)))
      input.value = c.keys[field]
      input.onchange = () => {
        c.keys[field] = input.value
        row.cells[2].textContent = c.values[input.value] || 'None'
        result.hidden = true
      }
      const local = row.querySelector('.local')
      function render() {
        const active = field in c.local
        input.disabled = active
        local.classList.toggle('on', active)
        local.setAttribute('aria-checked', String(active))
        if (!active) return input.onchange()
        const value = document.createElement('input')
        value.className = 'k-input'
        value.setAttribute('aria-label', 'Local ' + field)
        value.value = c.local[field]
        value.oninput = () => { c.local[field] = value.value; result.hidden = true }
        if (field === 'Password') {
          value.value = 'Example only'
          value.readOnly = true
        }
        row.cells[2].replaceChildren(value)
      }
      local.onclick = () => {
        if (field in c.local) delete c.local[field]
        else c.local[field] = field === 'Password' ? 'hidden' : c.values[input.value] || ''
        result.hidden = true
        render()
      }
      render()
    })
    const toggle = one('.k-tog:not(.local)')
    function sync() {
      toggle.setAttribute('aria-checked', String(c.production))
      toggle.classList.toggle('on', c.production)
      const help = toggle.parentElement.querySelector('.k-help')
      if (help)
        help.textContent = c.production ? 'Production safeguards enabled.' : 'Production safeguards off.'
    }
    toggle.onclick = () => {
      c.production = !c.production
      sync()
    }
    sync()
    const colors = all('.kd-sws button')
    colors.forEach(
      (b) =>
        (b.onclick = () => {
          select(colors, b)
          c.color = b.style.background
        }),
    )
    one('#c8n').value = c.name
    one('.kd-df .k-btn').onclick = () => {
      result.hidden = false
      result.textContent =
        c.keys.Host || c.type === 'SQLite' ? 'Simulation · ' + c.type + ' ready' : 'Choose a host key.'
    }
    one('.kd-df .quiet').onclick = () => jump('C7')
    one('.kd-df .cancel').onclick = cancel
    one('.kd-dh button').onclick = cancel
    one('.kd-df .add').onclick = () => save(false)
    one('.kd-df .pri').onclick = () => save(true)
    function save(connect) {
      if (!one('#c8n').value.trim()) return one('#c8n').focus()
      if (!c.keys.Host && c.type !== 'SQLite') return toast('Pilih key Host terlebih dahulu.')
      c.name = one('#c8n').value.trim()
      Object.assign(connection, structuredClone(c))
      removed = false
      jump(connect ? 'D5' : 'C9')
    }
  } else if (id === 'KD-C9') {
    set('.kd3-info b', c.name)
    if (c.color) one('.kd3-info .kd-sw').style.background = c.color
    set(
      '.kd3-info .k-faint',
      c.type + ' · ' + [c.local.Host ?? c.values[c.keys.Host], c.local.Port ?? c.values[c.keys.Port]].filter(Boolean).join(':'),
    )
    const fields = all('.kd3-info dd')
    fields[1].textContent = c.source + ', lines ' + c.start + ' to ' + c.end
    fields[4].textContent = c.production ? 'On' : 'Off'
    keys(Object.values(c.keys))
    for (const el of all('.kd-tab,.kd-n.sel,.kd-st .it')) {
      for (const node of el.childNodes)
        if (node.nodeType === 3) node.textContent = node.textContent.replace('acme-shop · logs', c.name)
    }
    const [connect, edit, copy, remove] = all('.kd3-info button')
    connect.onclick = () => jump('D5')
    edit.onclick = () => { editExisting = true; jump('C8') }
    copy.onclick = () => {
      const row = one('.kd-n.sel').cloneNode(true)
      row.classList.remove('sel')
      row.textContent = c.name + ' · copy'
      one('.kd-tree').append(row)
      copy.disabled = true
    }
    remove.onclick = () => {
      if (!confirm('Remove this example connection?')) return
      removed = true
      showEmpty()
    }
    if (removed) showEmpty()
    function showEmpty() {
      one('.kd-n.sel').remove()
      one('.kd3-info').replaceChildren(
        'No database linked to this project. ',
        Object.assign(document.createElement('button'), {
          className: 'k-btn',
          textContent: 'Add connection from env…',
          onclick: () => jump('C7'),
        }),
      )
    }
  } else if (id === 'KD-D5') {
    const query = one('.kd3-search input')
    const cells = all('.kd-g tbody tr').flatMap((row) => [row.cells[2], row.cells[4]])
    const modes = all('.kd3-tb .k-seg button')
    const replaceBar = one('.kd3-rep').parentElement
    const [replace, replaceAll] = replaceBar.querySelectorAll('button')
    let sensitive = false,
      filter = false,
      index = 1,
      hits = []
    if (invoiceSearch) {
      filter = true
      select(modes, modes[0])
      query.value = invoiceSearch
      invoiceSearch = ''
      index = 0
    }
    function update() {
      hits = []
      const term = query.value.trim()
      const normalize = (value) => (sensitive ? value : value.toLowerCase())
      all('.kd-g tbody tr').forEach((row) => {
        row.hidden = filter && !!term
        row.classList.remove('kd3-hitrow')
      })
      cells.forEach((cell) => {
        const value = cell.textContent
        cell.textContent = value
        const start = normalize(value).indexOf(normalize(term))
        if (!term || start < 0) return
        const mark = document.createElement('mark')
        mark.textContent = value.slice(start, start + term.length)
        cell.replaceChildren(value.slice(0, start), mark, value.slice(start + term.length))
        cell.parentElement.hidden = false
        cell.parentElement.classList.add('kd3-hitrow')
        hits.push(mark)
      })
      index = hits.length ? (index + hits.length) % hits.length : 0
      hits[index]?.classList.add('cur')
      set('.cnt', hits.length ? index + 1 + ' of ' + hits.length : '0 matches')
      replaceAll.textContent = 'Replace all (' + hits.length + ')'
      replace.disabled = replaceAll.disabled = !hits.length
      set('.kd-foot > span:not(.k-sp)', hits.length + ' matches · 9 sample rows')
    }
    const move = (delta) => {
      index += delta
      update()
    }
    one('[aria-label="Previous match"]').onclick = () => move(-1)
    one('[aria-label="Next match"]').onclick = () => move(1)
    one('.kd3-aa').onclick = (e) => {
      sensitive = !sensitive
      e.currentTarget.setAttribute('aria-pressed', String(sensitive))
      update()
    }
    modes.forEach(
      (b, i) =>
        (b.onclick = () => {
          select(modes, b)
          filter = i === 0
          update()
        }),
    )
    query.oninput = () => {
      index = 0
      update()
    }
    doc.onkeydown = (e) => {
      if (e.key === 'F3') {
        e.preventDefault()
        move(e.shiftKey ? -1 : 1)
      }
      if (e.key === 'Escape') {
        query.value = ''
        update()
      }
      if (e.key === 'Enter') update()
      if (e.ctrlKey && e.key === 'f') {
        e.preventDefault()
        query.focus()
      }
    }
    one('.kd3-tb [aria-pressed].k-btn').onclick = () => {
      replaceBar.hidden = !replaceBar.hidden
    }
    const original = new Map(cells.map((cell) => [cell, cell.textContent]))
    const review = document.createElement('button')
    review.className = 'k-btn sm pri'
    review.hidden = true
    replaceBar.lastElementChild.replaceWith(review)
    review.onclick = () => {
      const changes = cells.filter((cell) => original.get(cell) !== cell.textContent)
      const summary = changes.map(
        (cell) =>
          'ID ' +
          cell.parentElement.cells[1].textContent +
          ' · ' +
          original.get(cell) +
          ' → ' +
          cell.textContent,
      )
      if (confirm('Apply to sample data?\n' + summary.join('\n'))) {
        for (const cell of changes) original.set(cell, cell.textContent)
      } else {
        for (const cell of changes) cell.textContent = original.get(cell)
      }
      review.hidden = true
      update()
    }
    function change(matches) {
      for (const mark of matches) mark.textContent = one('.kd3-rep input').value
      const count = cells.filter((cell) => original.get(cell) !== cell.textContent).length
      review.hidden = !count
      review.textContent = 'Review changes (' + count + ')'
      update()
    }
    replace.onclick = () => change([hits[index]])
    replaceAll.onclick = () => change(hits)
    one('.kd-sql').onclick = () => jump('Q1')
    update()
  } else {
    const input = one('.kd3-search input')
    const groups = all('.kd3-rg')
    const run = one('.kd3-fq .k-btn')
    let timer
    let lastSearch = input.value
    const rows = all('.kd3-rr')
    const values = new Map(rows.map((row) => [row, row.querySelector('.v').textContent]))
    doc.getRootNode().host?.addEventListener('dispose', stop, { once: true })
    function stop() {
      clearInterval(timer)
      if (timer) set('.kd3-prog > span', 'Stopped · ' + one('.kd3-prog > span').textContent)
      timer = null
      run.textContent = 'Find'
    }
    function scan() {
      stop()
      lastSearch = input.value.trim()
      if (!lastSearch) return toast('Masukkan kata pencarian.')
      const term = lastSearch.toLowerCase()
      let count = 0,
        step = 0
      run.textContent = 'Stop'
      groups.forEach((g) => (g.hidden = true))
      one('.bar span').style.width = '0%'
      timer = setInterval(() => {
        const group = groups[step]
        if (group) {
          const rows = Array.from(group.querySelectorAll('.kd3-rr'))
          group.hidden = false
          let n = 0
          for (const row of rows) {
            const value = values.get(row)
            const start = value.toLowerCase().indexOf(term)
            row.hidden = start < 0
            if (!row.hidden) {
              const mark = document.createElement('mark')
              mark.textContent = value.slice(start, start + term.length)
              row
                .querySelector('.v')
                .replaceChildren(value.slice(0, start), mark, value.slice(start + term.length))
            }
            if (!row.hidden) n++
          }
          count += n
          group.classList.toggle('mu', !n)
          const label = group.querySelector('.kd3-rh span')
          if (label) label.textContent = n ? n + ' rows' : 'no matches'
          const btn = group.querySelector('.kd3-rh button')
          if (btn) btn.hidden = !n
        }
        step++
        one('.bar span').style.width = (100 * step) / groups.length + '%'
        set('.kd3-prog > span', step + ' of ' + groups.length + ' sample tables · ' + count + ' matches')
        if (step === groups.length) {
          clearInterval(timer)
          timer = null
          run.textContent = 'Find'
        }
      }, 450)
    }
    input.onkeydown = (e) => {
      if (e.key === 'Enter') scan()
    }
    run.onclick = () => (timer ? stop() : scan())
    all('.kd3-rg button').forEach(
      (b) =>
        (b.onclick = () => {
          const group = b.closest('.kd3-rg')
          if (group.querySelector('b').textContent === 'invoices') {
            invoiceSearch = b.closest('.kd3-rr')?.querySelector('.v').textContent || lastSearch
            jump('D5')
          } else
            toast(
              b.closest('.kd3-rr')?.querySelector('.k-help').textContent ||
                group.querySelector('b').textContent,
            )
        }),
    )
    stop()
    set('.kd3-prog > span', '4 sample tables · 5 matches')
    one('.bar span').style.width = '100%'
    set('.kd3-fq .kd3-opt:nth-of-type(2)', 'Tables: 4 samples')
  }
}
render()
