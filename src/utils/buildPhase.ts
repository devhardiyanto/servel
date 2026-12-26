// Mode Dockerfile: skrip run mencetak "$ <engine> build …" lalu "$ <engine> run …".
// Langkah terakhir yang tercetak menentukan fasenya.
interface Line { src: string; text: string }

/** Indeks langkah `$ …` terakhir di baris project ini, atau -1. */
export function lastStepIndex(lines: { text: string }[]): number {
  for (let i = lines.length - 1; i >= 0; i--) if (lines[i].text.startsWith('$ ')) return i
  return -1
}

export function inBuildPhase(name: string, lines: Line[]): boolean {
  for (let i = lines.length - 1; i >= 0; i--) {
    const l = lines[i]
    if (l.src === name && l.text.startsWith('$ ')) return /^\$ \S+ build /.test(l.text)
  }
  return false
}
