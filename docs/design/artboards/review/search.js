let invoiceSearch = ''

function simulateGridSearch({ doc, one, all, set, jump, select }) {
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
}

function simulateTableSearch({ doc, one, all, set, jump }) {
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
