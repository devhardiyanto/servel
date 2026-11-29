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
  preview: (name: string, uv: boolean) => string[]
}

export const TEMPLATES: TemplateInfo[] = [
  {
    id: 'laravel',
    label: 'Laravel',
    tool: 'php',
    toolLabel: 'PHP',
    description: 'A new Laravel app from the official laravel/laravel package.',
    note: 'Needs Composer on PATH.',
    preview: (n) => [`composer create-project laravel/laravel ${n} --no-interaction --prefer-dist`],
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
