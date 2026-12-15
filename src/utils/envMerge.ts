// Menambahkan key dari .env.example ke env Default Kova tanpa menimpa nilai yang ada.

export interface EnvMergeResult { env: Record<string, string>; added: number }

export function addMissingEnv(current: Record<string, string> | undefined, add: [string, string][]): EnvMergeResult {
  const env = { ...(current ?? {}) }
  let added = 0
  for (const [key, value] of add) {
    if (key in env) continue
    env[key] = value
    added++
  }
  return { env, added }
}
