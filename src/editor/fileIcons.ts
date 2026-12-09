// Ikon jenis file di Explorer (KE1 K1): chip warna kecil dengan singkatan,
// seperti `php`, `{}`, `$`. Bukan gambar, jadi tetap tajam di semua skala.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export interface FileIcon { label: string; color: string }

const PURPLE = '#a3a8f0'
const AMBER = '#e8c98a'
const GREY = '#a2a6b2'
const DIM = '#6f7482'
const BLUE = '#8ad0f0'
const GREEN = '#7fd6a4'
const PEACH = '#f0b9a2'
const RED = '#f19a9a'
const YELLOW = '#e8d27a'

/** Nama file utuh (huruf kecil) yang punya ikon sendiri. */
const NAMES: Record<string, FileIcon> = {
  '.env': { label: '$', color: GREY },
  '.gitignore': { label: 'git', color: RED },
  '.gitattributes': { label: 'git', color: RED },
  '.editorconfig': { label: 'cfg', color: GREY },
  'dockerfile': { label: 'dk', color: BLUE },
  'makefile': { label: 'mk', color: GREY },
  'composer.lock': { label: 'lk', color: DIM },
  'package-lock.json': { label: 'lk', color: DIM },
  'yarn.lock': { label: 'lk', color: DIM },
  'pnpm-lock.yaml': { label: 'lk', color: DIM },
  'bun.lock': { label: 'lk', color: DIM },
  'bun.lockb': { label: 'lk', color: DIM },
  'cargo.lock': { label: 'lk', color: DIM },
}

/** Ekstensi (huruf kecil, tanpa titik) → ikon. */
const EXTS: Record<string, FileIcon> = {
  php: { label: 'php', color: PURPLE },
  json: { label: '{}', color: AMBER },
  jsonc: { label: '{}', color: AMBER },
  js: { label: 'js', color: YELLOW },
  mjs: { label: 'js', color: YELLOW },
  cjs: { label: 'js', color: YELLOW },
  jsx: { label: 'jsx', color: YELLOW },
  ts: { label: 'ts', color: BLUE },
  mts: { label: 'ts', color: BLUE },
  tsx: { label: 'tsx', color: BLUE },
  vue: { label: 'V', color: GREEN },
  svelte: { label: 'S', color: PEACH },
  css: { label: '#', color: BLUE },
  scss: { label: '#', color: RED },
  less: { label: '#', color: BLUE },
  html: { label: '<>', color: PEACH },
  htm: { label: '<>', color: PEACH },
  xml: { label: '<>', color: PEACH },
  svg: { label: 'svg', color: AMBER },
  md: { label: 'md', color: GREY },
  txt: { label: 'txt', color: DIM },
  log: { label: 'log', color: DIM },
  yml: { label: 'yml', color: RED },
  yaml: { label: 'yml', color: RED },
  toml: { label: 'tml', color: GREY },
  ini: { label: 'ini', color: GREY },
  sql: { label: 'sql', color: AMBER },
  sh: { label: '$', color: GREEN },
  bash: { label: '$', color: GREEN },
  ps1: { label: 'ps', color: BLUE },
  bat: { label: 'bat', color: GREY },
  py: { label: 'py', color: BLUE },
  rb: { label: 'rb', color: RED },
  go: { label: 'go', color: BLUE },
  rs: { label: 'rs', color: PEACH },
  java: { label: 'jv', color: PEACH },
  kt: { label: 'kt', color: PURPLE },
  cs: { label: 'c#', color: GREEN },
  c: { label: 'c', color: BLUE },
  h: { label: 'h', color: BLUE },
  cpp: { label: 'c++', color: BLUE },
  png: { label: 'img', color: PURPLE },
  jpg: { label: 'img', color: PURPLE },
  jpeg: { label: 'img', color: PURPLE },
  gif: { label: 'img', color: PURPLE },
  webp: { label: 'img', color: PURPLE },
  ico: { label: 'img', color: PURPLE },
  lock: { label: 'lk', color: DIM },
}

const DEFAULT: FileIcon = { label: '·', color: DIM }

export function fileIcon(name: string): FileIcon {
  const n = name.toLowerCase()
  if (NAMES[n]) return NAMES[n]
  // `.env.example`, `.env.testing` memakai ikon `.env`.
  if (n.startsWith('.env.')) return NAMES['.env']
  if (n.endsWith('.blade.php')) return { label: 'bl', color: RED }
  const dot = n.lastIndexOf('.')
  if (dot <= 0) return DEFAULT
  return EXTS[n.slice(dot + 1)] ?? DEFAULT
}
