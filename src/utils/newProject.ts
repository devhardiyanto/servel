// Template New project. Perintahnya dijalankan Rust (src-tauri/src/scaffold.rs);
// `preview` di sini hanya untuk ditampilkan dan harus sama dengan `plan` di sana.

export type TemplateId = 'laravel' | 'vue' | 'nuxt' | 'go' | 'python'

export interface TemplateInfo {
  id: TemplateId
  label: string
  tool: 'php' | 'node' | 'go' | 'python'
  toolLabel: string
  description: string
  note?: string
  preview: (name: string, uv: boolean, kit?: StarterKitId) => string[]
}

/** Starter kit Laravel resmi (canvas NA1). */
export type StarterKitId = 'none' | 'react' | 'vue' | 'livewire'

export const STARTER_KITS: { id: StarterKitId; label: string; detail: string; pkg: string }[] = [
  { id: 'none', label: 'None', detail: 'Plain Laravel, Blade views', pkg: 'laravel/laravel' },
  { id: 'react', label: 'React', detail: 'Inertia, TypeScript, auth pages', pkg: 'laravel/react-starter-kit' },
  { id: 'vue', label: 'Vue', detail: 'Inertia, TypeScript, auth pages', pkg: 'laravel/vue-starter-kit' },
  { id: 'livewire', label: 'Livewire', detail: 'Livewire, Blade, auth pages', pkg: 'laravel/livewire-starter-kit' },
]

export function laravelPreview(n: string, kit: StarterKitId = 'none'): string[] {
  const pkg = STARTER_KITS.find((k) => k.id === kit)?.pkg ?? 'laravel/laravel'
  const out = [`composer create-project ${pkg} ${n} --no-interaction --prefer-dist`]
  if (kit !== 'none') out.push('npm install', 'npm run build')
  return out
}

export const TEMPLATES: TemplateInfo[] = [
  {
    id: 'laravel',
    label: 'Laravel',
    tool: 'php',
    toolLabel: 'PHP',
    description: 'A new Laravel app from the official laravel/laravel package or one of the official starter kits.',
    note: 'Needs Composer on PATH.',
    preview: (n, _uv, kit) => laravelPreview(n, kit),
  },
  {
    id: 'vue',
    label: 'Vue',
    tool: 'node',
    toolLabel: 'Node',
    description: 'Vue with TypeScript on Vite (create-vite, vue-ts template).',
    preview: (n) => [`npm create --yes vite@latest ${n} -- --template vue-ts --no-interactive`, 'npm install'],
  },
  {
    id: 'nuxt',
    label: 'Nuxt',
    tool: 'node',
    toolLabel: 'Node',
    description: 'A Nuxt app from nuxi init, with npm.',
    preview: (n) => [`npx --yes nuxi@latest init ${n} --packageManager npm --gitInit false`],
  },
  {
    id: 'go',
    label: 'Go',
    tool: 'go',
    toolLabel: 'Go',
    description: 'A Go module with a small HTTP server that listens on PORT.',
    preview: (n) => [`go mod init ${n.toLowerCase()}`, 'write main.go'],
  },
  {
    id: 'python',
    label: 'Python',
    tool: 'python',
    toolLabel: 'Python',
    description: 'A Python app with a small http.server that listens on PORT.',
    note: 'Uses uv when it is installed, otherwise a .venv.',
    preview: (n, uv) =>
      uv ? [`uv init ${n} --app --no-workspace`, 'write main.py'] : ['create the folder', 'python -m venv .venv', 'write main.py'],
  },
]

export function templateInfo(id: TemplateId): TemplateInfo {
  return TEMPLATES.find((t) => t.id === id) ?? TEMPLATES[0]
}
